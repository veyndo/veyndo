//! Agent authoring and human review of a scoped business on the same host used by Studio.
use super::{Failure, Outcome, Run, Value, hash, json, sandbox};
use crate::failure::Exit;
use std::io::Write;
use std::path::Path;
use veyndo_sdk::RequestOptions;

pub(super) async fn design(
    run: &Run,
    environment: &str,
    brief: &Path,
    provider: &str,
    model: &str,
    destination: &Path,
    extensions: bool,
) -> Outcome<Value> {
    use std::io::Read;
    if destination.exists() || model.trim().is_empty() {
        return Err(Failure::invalid("Select a model and a new source file"));
    }
    let mut prompt = String::new();
    std::fs::File::open(brief)?
        .take(8001)
        .read_to_string(&mut prompt)?;
    if prompt.trim().is_empty() || prompt.len() > 8000 {
        return Err(Failure::invalid("Expected 1..8000 bytes of brief text"));
    }
    sandbox::known(run, environment).await?;
    let draft=run.context.client()?.apps().post_developer_generate(RequestOptions::json(json!({
        "mode":if extensions {"extension"}else{"business"},"prompt":prompt,"environment":environment,"inference":{"provider":provider,"model":model}
    }))).await?;
    if extensions {
        let source = &draft["extensionSource"];
        if draft["environment"] != environment
            || source["format"] != 4
            || source["checks"] != json!([])
            || draft["preview"]["lock"]["source"] != hash(source)
            || draft["preview"]["ready"] != false
        {
            return Err(Failure::invalid("Invalid extension draft"));
        }
        let bytes =
            serde_json::to_vec_pretty(source).map_err(|_| Failure::invalid("Invalid source"))?;
        std::fs::File::create_new(destination)?.write_all(&bytes)?;
        return Ok(
            json!({"sandbox":environment,"source":destination,"gaps":draft["preview"]["gaps"],"installed":false}),
        );
    }
    let source = &draft["businessSource"];
    if draft["environment"] != environment
        || source["format"] != 3
        || draft["designEvidence"]["businessLock"]["source"] != hash(source)
    {
        return Err(Failure::invalid("Missing or mismatched business proposal"));
    }
    let bytes =
        serde_json::to_vec_pretty(source).map_err(|_| Failure::invalid("Invalid source"))?;
    std::fs::File::create_new(destination)?.write_all(&bytes)?;
    Ok(
        json!({"build":draft["id"],"app":draft["app"],"sandbox":environment,"source":destination,"gaps":source["gaps"],"installed":false}),
    )
}

fn review(
    response: &Value,
    source: &Value,
    server: &str,
    parent: &str,
    environment: &str,
) -> Outcome<Value> {
    let target = &response["target"];
    let lock = &response["lock"];
    let business = &response["business"];
    if environment.is_empty()
        || parent == environment
        || target["scope"] != environment
        || source["format"] != 3
        || !business["gaps"].is_array()
        || !response["manifest"]["permissions"].is_array()
        || lock["source"] != hash(source)
        || lock["manifest"] != hash(&response["manifest"])
        || lock["contract"] != hash(&response["contract"])
        || lock["business"] != hash(business)
        || response["reviewDigest"] != hash(&json!({"version":1,"lock":lock,"target":target}))
    {
        return Err(Failure::invalid(
            "Inconsistent source, package or destination",
        ));
    }
    Ok(
        json!({"server":server,"parent":parent,"target":target,"app":response["manifest"]["id"],"business":business,
        "workflows":response["manifest"]["entities"],"lifecycles":response["manifest"]["lifecycles"],"permissions":response["manifest"]["permissions"],
        "agents":response["manifest"]["intelligence"]["tools"],"installed":false,
        "reviewDigest":hash(&json!({"server":server,"parent":parent,"review":response["reviewDigest"]}))}),
    )
}

pub(super) async fn launch(
    run: &Run,
    source: Value,
    environment: &str,
    approve: Option<String>,
) -> Outcome<Value> {
    let parent = run.context.require_shop()?;
    sandbox::known(run, environment).await?;
    let client = run.context.client_for(environment)?;
    let result = client
        .mcp()
        .call_raw("merchant.operations.package", json!({"source":source}))
        .await?;
    let preview = review(&result, &source, &run.context.server, &parent, environment)?;
    let Some(token) = approve else {
        return Ok(preview);
    };
    if token != preview["reviewDigest"]
        || preview["target"]["compatible"] != true
        || source["gaps"] != json!([])
    {
        return Err(Failure::new(
            Exit::Conflict,
            "Resolve gaps, check the target language and currency and review again",
        ));
    }
    Ok(client.mcp().call_raw("merchant.operations.launch",json!({"source":source,"approve":true,"digest":result["reviewDigest"],"permissions":preview["permissions"]})).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_depends_on_shop_server_package_and_settings() {
        let source = json!({"format":3});
        let mut reply = json!({"manifest":{"permissions":[]},"contract":{},"business":{"gaps":[]},"target":{"scope":"stage","settingsRevision":1}});
        reply["lock"] = json!({"source":hash(&source),"business":hash(&reply["business"]),"manifest":hash(&reply["manifest"]),"contract":hash(&reply["contract"])});
        reply["reviewDigest"] = json!(hash(
            &json!({"version":1,"lock":reply["lock"],"target":reply["target"]})
        ));
        let get = |v: &Value, s: &str, p: &str| {
            review(v, &source, s, p, "stage").unwrap()["reviewDigest"].clone()
        };
        let token = get(&reply, "server", "parent");
        assert_ne!(token, get(&reply, "server", "other"));
        assert_ne!(token, get(&reply, "other", "parent"));
        assert!(review(&reply, &source, "server", "stage", "stage").is_err());
        for path in [
            "/business/gaps",
            "/contract",
            "/manifest/permissions",
            "/target/settingsRevision",
        ] {
            let mut changed = reply.clone();
            *changed.pointer_mut(path).unwrap() = json!(["changed"]);
            assert!(review(&changed, &source, "server", "parent", "stage").is_err());
        }
    }
}
