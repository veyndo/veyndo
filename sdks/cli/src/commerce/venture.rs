//! Expand one reviewed catalogue into bounded native sources and link them to their parent goal.
use super::{Failure, Outcome, Run, Value, hash, json};
use crate::failure::Exit;
use std::{collections::BTreeSet, fs, path::Path};
use veyndo_sdk::RequestOptions;

fn missing() -> Failure {
    Failure::invalid(
        "Incomplete venture, unresolved assumptions, duplicate identity or invalid offer terms",
    )
}
fn text(v: &Value) -> Outcome<&str> {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(missing)
}
fn key(v: &Value) -> Outcome<&str> {
    text(v).and_then(|s| {
        if s.len() <= 32
            && s.starts_with(|c: char| c.is_ascii_lowercase())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            Ok(s)
        } else {
            Err(missing())
        }
    })
}
fn rows(v: &Value, max: usize) -> Outcome<&Vec<Value>> {
    v.as_array()
        .filter(|l| (1..=max).contains(&l.len()))
        .ok_or_else(missing)
}
fn generate(spec: &Value) -> Outcome<(Value, Vec<(String, Value)>)> {
    let objects = rows(&spec["catalogue"], 2000)?;
    let branches = rows(&spec["models"], 12)?;
    let goal = text(&spec["goal"])?;
    if spec["format"] != "veyndo.venture/1" || goal.len() > 2000 {
        return Err(missing());
    }
    let mut ids = BTreeSet::new();
    let mut skus = BTreeSet::new();
    for row in objects {
        if !ids.insert(key(&row["id"])?) || !skus.insert(text(&row["sku"])?.trim().to_uppercase()) {
            return Err(missing());
        }
    }
    let mut apps = BTreeSet::new();
    let mut files = Vec::new();
    let mut plans = Vec::new();
    for branch in branches {
        let template = &branch["source"];
        let app = key(&template["id"])?;
        if !apps.insert(app)
            || template["format"] != 3
            || template["gaps"] != json!([])
            || template["currency"] != text(&spec["currency"])?
            || template["locale"] != text(&spec["locale"])?
            || rows(&template["offers"], 1)?.len() != 1
            || template.get("appendOffers").is_some()
        {
            return Err(missing());
        }
        let mut batches = Vec::new();
        for (index, chunk) in objects.chunks(20).enumerate() {
            let mut source = template.clone();
            let offers = chunk
                .iter()
                .map(|item| offer(item, app, &template["offers"][0]))
                .collect::<Outcome<Vec<_>>>()?;
            source["offers"] = json!(offers);
            if index > 0 {
                source["appendOffers"] = json!(true);
            }
            if source.to_string().len() > 49152 {
                return Err(missing());
            }
            let name = format!("{app}_{index:03}.json");
            batches.push(
                json!({"file":name,"source":hash(&source),"first":index*20,"count":chunk.len()}),
            );
            files.push((name, source));
        }
        plans.push(
            json!({"app":app,"hypothesis":text(&branch["hypothesis"])?,"definition":hash(branch),
            "processes":hash(&template["processes"]),"batches":batches}),
        );
    }
    let graph = json!({"format":"veyndo.venture.graph/1","goal":goal,"input":hash(spec),
        "catalogue":hash(&spec["catalogue"]),"objects":objects.len(),"models":plans,
        "installed":false,"published":false});
    Ok((graph, files))
}

fn offer(item: &Value, app: &str, prototype: &Value) -> Outcome<Value> {
    let mut row = prototype.clone();
    for k in ["name", "description", "id", "sku"] {
        row[k] = json!(text(&item[k])?);
    }
    let terms = &item["terms"][app];
    for (field, min, max) in [
        ("stock", 0, 1_000_000),
        ("priceMinor", 1, 1_000_000_000),
        ("taxBasisPoints", 0, 5000),
        ("deliveryDays", 0, 365),
    ] {
        let n = terms[field]
            .as_u64()
            .filter(|n| (min..=max).contains(n))
            .ok_or_else(missing)?;
        row[field] = json!(n);
    }
    row["guide"] = json!(format!(
        "{} {}",
        text(&prototype["guide"])?,
        text(&item["guide"])?
    ));
    Ok(row)
}

pub(super) fn expand(spec: Value, destination: &Path) -> Outcome<Value> {
    let (graph, files) = generate(&spec)?;
    fs::create_dir(destination).map_err(|_| Failure::invalid("Select a new venture directory"))?;
    for (name, doc) in files {
        fs::write(destination.join(name), doc.to_string())?;
    }
    // A folder without the final index is incomplete and cannot be consumed.
    fs::write(destination.join("graph.json"), graph.to_string())?;
    Ok(graph)
}

/// A single human review covers the ordered set of server previews. Scope remains private.
/// Acknowledged receipts are local progress, never a substitute for server admission.
pub(super) async fn stage(
    run: &Run,
    spec: Value,
    scope: &str,
    app: &str,
    journal: &Path,
    start: usize,
    approve: Option<String>,
) -> Outcome<Value> {
    use std::io::Write;
    let (graph, files) = generate(&spec)?;
    let sources: Vec<_> = files
        .into_iter()
        .filter(|(_, s)| s["id"] == app)
        .skip(start)
        .collect();
    if sources.is_empty() {
        return Err(missing());
    }
    let mut reviews = Vec::new();
    for (name, source) in &sources {
        let review = super::business::launch(run, source.clone(), scope, None).await?;
        if review["app"] != app
            || review["target"]["compatible"] != true
            || review["business"]["gaps"] != json!([])
        {
            return Err(missing());
        }
        reviews.push(json!({"file":name,"source":hash(source),"approval":review["reviewDigest"],
            "permissions":review["permissions"],"target":review["target"],"offers":source["offers"]}));
    }
    let summary = json!({"server":run.context.server,"shop":run.context.require_shop()?,
        "sandbox":scope,"input":graph["input"],"app":app,"start":start,"batches":reviews,
        "workflows":sources[0].1["processes"],"goal":graph["goal"],"private":true});
    let digest = hash(&summary);
    let Some(token) = approve else {
        return Ok(
            json!({"review":summary,"reviewDigest":digest,"published":false,"written":false}),
        );
    };
    if token != digest {
        return Err(Failure::new(
            Exit::Conflict,
            "Catalogue, scope or package changed",
        ));
    }
    let mut log = fs::File::create_new(journal)?;
    writeln!(
        log,
        "{}",
        json!({"review":digest,"input":graph["input"],"sandbox":scope,"app":app,"start":start})
    )?;
    log.sync_data()?;
    let mut count = 0;
    for (index, ((file, source), review)) in sources.into_iter().zip(reviews).enumerate() {
        let ids: Vec<_> = rows(&source["offers"], 20)?
            .iter()
            .map(|o| o["id"].clone())
            .collect();
        writeln!(
            log,
            "{}",
            json!({"pending":start+index,"file":file,"source":review["source"]})
        )?;
        log.sync_data()?;
        let result =
            super::business::launch(run, source, scope, Some(text(&review["approval"])?.into()))
                .await?;
        if result["products"] != json!(ids)
            || result["published"] != false
            || result["scope"] != scope
            || result["app"] != app
        {
            return Err(Failure::new(
                Exit::Conflict,
                "Inspect the pending batch in the sandbox before resuming",
            ));
        }
        count += ids.len();
        writeln!(
            log,
            "{}",
            json!({"confirmed":start+index,"products":ids,"digest":result["digest"]})
        )?;
        log.sync_data()?;
    }
    Ok(
        json!({"reviewDigest":digest,"written":true,"published":false,"products":count,"app":app,"sandbox":scope}),
    )
}

/// Only a reviewed aggregate experiment note may cross into the authenticated shop.
pub(super) async fn remember(run: &Run, note: Value, approve: Option<String>) -> Outcome<Value> {
    let shop = run.context.require_shop()?;
    let title = text(&note["title"])?;
    let contents = text(&note["summary"])?;
    let evidence = text(&note["evidence"])?;
    if note["format"] != "veyndo.venture.note/1"
        || note["synthetic"] != true
        || evidence.len() != 64
        || !evidence.bytes().all(|c| c.is_ascii_hexdigit())
        || contents.len() > 6000
        || title.len() > 105
    {
        return Err(missing());
    }
    let body = json!({"title":format!("[Simulation] {title}"), "kind":"manual",
        "content":format!("[Simulation]\n{contents}\nSHA256 {evidence}")});
    let preview = json!({"server":run.context.server,"shop":shop,"document":body});
    let digest = hash(&preview);
    let Some(token) = approve else {
        return Ok(json!({"review":preview,"reviewDigest":digest,"written":false}));
    };
    if token != digest {
        return Err(Failure::new(Exit::Conflict, "Shop or evidence changed"));
    }
    let client = run.context.client()?;
    let saved = client
        .intelligence()
        .post_knowledge_documents(RequestOptions::json(body.clone()))
        .await?;
    let id = text(&saved["id"])?;
    let result = client
        .intelligence()
        .get_knowledge_documents_by_id(id, RequestOptions::default())
        .await?;
    if result["visibility"] != "private"
        || result["content"] != body["content"]
        || result["title"] != body["title"]
    {
        return Err(Failure::new(
            Exit::Conflict,
            "Saved source differs from review. Inspect shop knowledge before any further write",
        ));
    }
    Ok(
        json!({"id":id,"written":true,"reviewDigest":digest,"evidence":evidence,"visibility":result["visibility"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec() -> Value {
        let source: Value =
            serde_json::from_str(include_str!("../../examples/business/studio_oak.json")).unwrap();
        let mut source = source;
        source["offers"].as_array_mut().unwrap().truncate(1);
        let items: Vec<_> = (0..41)
            .map(|i| {
                json!({"id":format!("s{i}"),"sku":format!("X{i}"),
            "name":"Test","description":"Object","guide":"Guide","terms":{"studio_oak":{
                "priceMinor":12500,"stock":3,"taxBasisPoints":1900,"deliveryDays":2}}})
            })
            .collect();
        json!({"format":"veyndo.venture/1","goal":"Compare","locale":"en-GB","currency":"EUR",
            "models":[{"source":source,"hypothesis":"Test"}],"catalogue":items})
    }
    #[test]
    fn repeatable_shared_workflow_and_bounded_catalogue() {
        let input = spec();
        let (index, files) = generate(&input).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(files[2].1["offers"][0]["id"], "s40");
        assert_eq!(files[1].1["appendOffers"], true);
        assert!(files[0].1.get("appendOffers").is_none());
        assert_eq!(index, generate(&input).unwrap().0);
        for (path, new) in [
            ("/catalogue/2/id", json!("s1")),
            ("/catalogue/1/sku", json!("x0")),
            ("/models/0/source/gaps", json!(["missing"])),
            ("/models/0/source/id", json!("../x")),
            ("/catalogue/0/terms/studio_oak/priceMinor", json!(0)),
        ] {
            let mut altered = input.clone();
            *altered.pointer_mut(path).unwrap() = new;
            assert!(generate(&altered).is_err());
        }
    }
}
