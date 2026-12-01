//! Shopping-surface feed apps (Google Merchant Center, Meta Commerce Manager, OpenAI Agentic Commerce): mapping neutral items to file rows, durable push jobs fenced by the encrypted configuration revision, and surface diagnostics. Provider formats live in the app crates.
use super::*;
use integrations::settings;
use veyndo_provider_google_merchant::{auth as google_auth, provider as google};
use veyndo_provider_meta_catalog::provider as meta;
use veyndo_provider_openai_feed::provider as openai;

pub const APPS: [&str; 3] = ["google_merchant", "meta_catalog", "openai_feed"];

pub async fn action(store: &Store, t: &str, a: &str, name: &str, v: &Value) -> Result<Value> {
    match name {
        "status" if a == "openai_feed" => Ok(
            json!({"revision":0,"settings":{},"credentialConfigured":false,"jobs":[],"delivery":"pull"}),
        ),
        "status" => settings::public(store, t, a).await,
        "configure" => {
            checked(
                a != "openai_feed",
                "This surface pulls the signed feed file; nothing to connect",
            )?;
            if a == "google_merchant" && v["settings"]["enabled"] == true {
                let state = store.get(t, a).await?;
                let key = v["credentials"]["apiKey"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| text(&state["credentials"], "apiKey"));
                google_auth::service_account(&key)?;
            }
            settings::configure(store, t, a, v).await
        }
        "map" => map(a, v),
        "push" => push(store, t, a, v).await,
        "diagnostics" => diagnostics(store, t, a, v).await,
        _ => Err(Error::Invalid("Unknown feed action")),
    }
}

fn map(a: &str, v: &Value) -> Result<Value> {
    match a {
        "google_merchant" => google::map(v),
        "meta_catalog" => meta::map(v),
        "openai_feed" => openai::map(v),
        _ => Err(Error::Invalid("Unknown feed app")),
    }
}

/// The push payload without its request key: items, deletions, language and country.
fn payload(v: &Value) -> Value {
    let mut input = v.clone();
    if let Some(o) = input.as_object_mut() {
        o.remove("requestKey");
    }
    input
}

async fn push(store: &Store, t: &str, a: &str, v: &Value) -> Result<Value> {
    checked(
        a != "openai_feed",
        "OpenAI pulls the signed feed file; there is nothing to push",
    )?;
    let state = store.get(t, a).await?;
    checked(
        state["settings"]["enabled"] == true,
        "Connect and enable this surface first",
    )?;
    let input = payload(v);
    let key = text(&state["credentials"], "apiKey");
    match a {
        "google_merchant" => {
            google_auth::service_account(&key)?;
            google::plan(&state["settings"], &input, "validation")?;
        }
        _ => {
            if let Err(Error::Invalid("No item meets Meta's catalog requirements")) =
                meta::prepare(&state["settings"], &key, &input)
            {
                return Ok(json!({"jobId": text(v, "requestKey"), "state": "skipped"}));
            }
            meta::prepare(&state["settings"], &key, &input)?;
        }
    }
    store
        .enqueue(
            t,
            a,
            &text(v, "requestKey"),
            &json!({"input": input, "revision": state["revision"]}),
        )
        .await
}

/// Runs one push job while the configuration revision it was accepted for is still current.
pub async fn perform(store: &Store, j: &queue::Job) -> Result<Value> {
    let mut tx = store.tx(&j.tenant).await?;
    store.lock(&mut tx, &j.tenant, &j.app).await?;
    let state = store.get_tx(&mut tx, &j.tenant, &j.app).await?;
    checked(
        state["revision"] == j.payload["revision"] && state["settings"]["enabled"] == true,
        "Surface connection changed or disabled; the next publication sends again",
    )?;
    let key = text(&state["credentials"], "apiKey");
    let input = &j.payload["input"];
    let result = if j.app == "google_merchant" {
        google_push(&state["settings"], &key, input).await?
    } else {
        let call = meta::prepare(&state["settings"], &key, input)?;
        let (code, value) = network::integration_request(call)
            .await
            .map_err(|e| match e {
                Error::Http(code, retry) => Error::Http(code, retry),
                _ => Error::Uncertain,
            })?;
        meta::receipt(code, &value).map_err(|_| Error::Uncertain)?
    };
    tx.commit().await?;
    Ok(result)
}

/// Inserts and deletes product inputs one by one; a rejected item does not stop the others.
async fn google_push(settings: &Value, key: &str, input: &Value) -> Result<Value> {
    let token = google_auth::access_token(key).await?;
    let steps = google::plan(settings, input, &token)?;
    let (mut inserted, mut deleted, mut rejected) = (0, 0, vec![]);
    for step in steps {
        let (delete, call) = match step {
            google::Step::Insert(c) => (false, c),
            google::Step::Delete(c) => (true, c),
        };
        let target = call
            .body
            .as_ref()
            .and_then(|b| b["offerId"].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| call.url.clone());
        let outcome = if delete {
            network::integration_delete(call).await
        } else {
            network::integration_request(call).await
        };
        match outcome {
            Ok(_) if delete => deleted += 1,
            Ok(_) => inserted += 1,
            Err(Error::Http(404, _)) if delete => deleted += 1,
            Err(Error::Http(code, _)) if (400..500).contains(&code) && code != 429 => {
                rejected.push(json!({"target": target, "status": code}));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(json!({"state":"accepted","inserted":inserted,"deleted":deleted,"rejected":rejected}))
}

fn ids(v: &Value) -> Result<Vec<String>> {
    let ids = v["ids"]
        .as_array()
        .ok_or(Error::Invalid("Item IDs required"))?;
    checked(ids.len() <= 10, "Diagnose at most ten items at a time")?;
    ids.iter()
        .map(|id| {
            id.as_str()
                .filter(|s| !s.is_empty() && s.len() <= 200)
                .map(str::to_owned)
                .ok_or(Error::Invalid("Invalid item ID"))
        })
        .collect()
}

async fn diagnostics(store: &Store, t: &str, a: &str, v: &Value) -> Result<Value> {
    let ids = ids(v)?;
    if a == "openai_feed" {
        return Ok(json!({"issues": [], "clean": []}));
    }
    let state = store.get(t, a).await?;
    checked(
        state["settings"]["enabled"] == true,
        "Connect and enable this surface first",
    )?;
    let key = text(&state["credentials"], "apiKey");
    let mut issues = vec![];
    let mut pending = false;
    if a == "google_merchant" {
        let token = google_auth::access_token(&key).await?;
        let (language, country) = (text(v, "language"), text(v, "country"));
        for id in &ids {
            let url = google::status_url(&state["settings"], &language, &country, id)?;
            let call = Call {
                url,
                body: None,
                headers: vec![("authorization", format!("Bearer {token}"))],
            };
            match network::integration_request(call).await {
                Ok((_, product)) => issues.extend(google::issues(id, &product)),
                Err(Error::Http(404, _)) => issues.push(feed_diagnostic(
                    id,
                    "pending_processing",
                    "info",
                    "Google has not processed this item yet",
                )),
                Err(e) => return Err(e),
            }
        }
    } else {
        let jobs = store.jobs(t, a).await?;
        let mut handles = vec![];
        for job in jobs.as_array().into_iter().flatten() {
            // A batch still in the queue has no handle yet: its items are not diagnosed as clean.
            pending |= ["queued", "running"].contains(&job["state"].as_str().unwrap_or(""));
            for v in job["result"]["validation"].as_array().into_iter().flatten() {
                issues.push(v.clone());
            }
            for h in job["result"]["handles"].as_array().into_iter().flatten() {
                if let Some(h) = h.as_str()
                    && handles.len() < 5
                {
                    handles.push(h.to_owned());
                }
            }
        }
        for handle in handles {
            let call = Call {
                url: meta::status_url(&state["settings"], &handle)?,
                body: None,
                headers: vec![("authorization", format!("Bearer {key}"))],
            };
            let (_, answer) = network::integration_request(call).await?;
            pending |= meta::processing(&answer);
            issues.extend(meta::status_issues(&answer));
        }
    }
    issues.retain(|i| ids.iter().any(|id| i["id"] == *id));
    let clean = ids
        .iter()
        .filter(|id| !issues.iter().any(|i| i["id"] == **id))
        .cloned()
        .collect::<Vec<_>>();
    Ok(json!({"issues": issues, "clean": if pending { vec![] } else { clean }, "pending": pending}))
}

fn feed_diagnostic(id: &str, code: &str, severity: &str, message: &str) -> Value {
    veyndo_connector_runtime::feed::diagnostic(id, code, severity, "", message)
}
