//! Local files and three-way merge for packages compiled by the shared Rust kernel.
use super::{Failure, Outcome, Value, json, read};
use crate::Run;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
pub(super) async fn compile(
    run: &Run,
    source: &Value,
) -> Outcome<(Value, Value, Value, Option<Value>)> {
    let response = run
        .context
        .client()?
        .mcp()
        .call_raw("merchant.operations.package", json!({"source":source}))
        .await?;
    let (manifest, contract, lock) = (
        &response["manifest"],
        &response["contract"],
        &response["lock"],
    );
    integrity(source, manifest, contract, lock)?;
    let business = response.get("business");
    check_release(source, lock, business)?;
    Ok((
        manifest.clone(),
        contract.clone(),
        lock.clone(),
        business.cloned(),
    ))
}

fn check_release(source: &Value, lock: &Value, release: Option<&Value>) -> Outcome {
    match (source["format"].as_u64(), release, lock.get("business")) {
        (Some(3), Some(value), Some(expected))
            if value.is_object() && *expected == super::hash(value) =>
        {
            Ok(())
        }
        (Some(1 | 2), None, None) => Ok(()),
        _ => Err(Failure::invalid(
            "Business release differs from compiler lock",
        )),
    }
}
fn integrity(source: &Value, manifest: &Value, contract: &Value, lock: &Value) -> Outcome {
    if lock["compiler"] != 1
        || !manifest.is_object()
        || !contract.is_object()
        || lock["source"] != super::hash(source)
        || lock["manifest"] != super::hash(manifest)
        || lock["contract"] != super::hash(contract)
    {
        return Err(Failure::invalid(
            "Generated files differ from lock. Compile again",
        ));
    }
    Ok(())
}

pub(super) async fn write(run: &Run, source: Value, dir: &Path) -> Outcome<Value> {
    use std::{fs, io::Write};
    let (manifest, contract, lock, business) = compile(run, &source).await?;
    fs::create_dir(dir)
        .map_err(|_| Failure::invalid("Choose a new package directory with an existing parent"))?;
    let mut files = vec![
        ("commerce.source.json", source),
        ("commerce.lock.json", lock.clone()),
        ("contract.json", contract),
        ("manifest.json", manifest),
    ];
    if let Some(release) = business {
        files.push(("business.json", release));
    }
    for (file, value) in files {
        let bytes = serde_json::to_vec_pretty(&value)
            .map_err(|_| Failure::invalid("Cannot encode package"))?;
        fs::File::create_new(dir.join(file))
            .and_then(|mut f| f.write_all(&bytes))
            .map_err(|_| Failure::invalid("Incomplete package. Use a fresh directory"))?;
    }
    Ok(lock)
}
pub(super) fn verify(dir: &Path, manifest: &Value, contract: Option<&Value>) -> Outcome<Value> {
    let source = read(&dir.join("commerce.source.json"))?;
    let lock = read(&dir.join("commerce.lock.json"))?;
    integrity(&source, manifest, contract.unwrap_or(&Value::Null), &lock)?;
    let path = dir.join("business.json");
    let release = path.exists().then(|| read(&path)).transpose()?;
    check_release(&source, &lock, release.as_ref())?;
    Ok(lock)
}
pub(super) async fn diff(run: &Run, base: Value, candidate: Value) -> Outcome<Value> {
    let (a, _, old, _) = compile(run, &base).await?;
    let (b, _, new, _) = compile(run, &candidate).await?;
    if a["id"] != b["id"] {
        return Err(Failure::invalid("Different capability IDs"));
    }
    let mut changes = serde_json::Map::new();
    for key in [
        "version",
        "name",
        "capability",
        "entities",
        "permissions",
        "actions",
        "surfaces",
        "apiRoutes",
        "views",
        "intelligence",
        "lifecycles",
    ] {
        if a[key] != b[key] {
            changes.insert(key.to_owned(), json!({"before":a[key],"after":b[key]}));
        }
    }
    for key in ["offers", "gaps", "currency", "locale"] {
        if base[key] != candidate[key] {
            changes.insert(
                key.to_owned(),
                json!({"before":base[key],"after":candidate[key]}),
            );
        }
    }
    Ok(
        json!({"base":old,"candidate":new,"changes":changes,"versionConflict":base!=candidate && a["version"]==b["version"]}),
    )
}

pub(super) fn merge(base: Value, left: Value, right: Value) -> Outcome<Value> {
    for v in [&base, &left, &right] {
        if v["id"] != base["id"] || v["context"] != base["context"] || v["format"] != base["format"]
        {
            return Err(Failure::invalid("Cannot merge different capabilities"));
        }
    }
    for key in [
        "publicAgentRead",
        "orderReview",
        "quoteReview",
        "storefront",
        "agentRead",
        "agentReads",
        "readPermission",
        "writePermission",
    ] {
        if left[key] != right[key] && left != base && right != base {
            return Err(Failure::invalid(
                "Resolve exposure changes explicitly before merging",
            ));
        }
    }
    if base["format"] == 3 && left != base && right != base {
        let grants = |source: &Value| -> BTreeSet<String> {
            source["processes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|row| row["agentRead"] == true)
                .map(|row| row["id"].to_string())
                .collect()
        };
        if grants(&left) != grants(&right) {
            return Err(Failure::invalid(
                "Resolve private process grants before merging",
            ));
        }
    }
    let merged = combine(Some(&base), Some(&left), Some(&right), "")?
        .ok_or_else(|| Failure::invalid("Missing source"))?;

    Ok(merged)
}
/// Named catalogue entries and processes have stable identity. Action order,
/// initial states and other positional lists remain indivisible.
fn indexed<'a>(
    rows: &'a [Value],
    path: &str,
) -> Outcome<(Vec<&'a str>, BTreeMap<&'a str, &'a Value>)> {
    let mut ids = Vec::new();
    let mut index = BTreeMap::new();
    for row in rows {
        let id = row["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| Failure::invalid(format!("Missing ID at {path}")))?;
        if index.insert(id, row).is_some() {
            return Err(Failure::invalid(format!("Duplicate ID at {path}/{id}")));
        }
        ids.push(id);
    }
    Ok((ids, index))
}

fn named(base: &[Value], a: &[Value], b: &[Value], path: &str) -> Outcome<Value> {
    let (original, x) = indexed(base, path)?;
    let (left, y) = indexed(a, path)?;
    let (right, z) = indexed(b, path)?;
    let order = if left == right || right == original {
        left
    } else if left == original {
        right
    } else if left.starts_with(&original) && right.starts_with(&original) {
        let mut ids = original;
        let added = left[ids.len()..]
            .iter()
            .chain(&right[ids.len()..])
            .copied()
            .collect::<BTreeSet<_>>();
        ids.extend(added);
        ids
    } else {
        return Err(Failure::invalid(format!("Resolve order at {path}")));
    };
    let mut results = BTreeMap::new();
    for id in x
        .keys()
        .chain(y.keys())
        .chain(z.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        let (old, l, r) = (x.get(id).copied(), y.get(id).copied(), z.get(id).copied());
        if path == "/offers"
            && let (Some(old), Some(l), Some(r)) = (old, l, r)
        {
            let commerce = |row: &Value| {
                let mut fields = row.as_object().cloned().unwrap_or_default();
                for key in ["name", "guide", "description"] {
                    fields.remove(key);
                }
                fields
            };
            if commerce(old) != commerce(l)
                && commerce(old) != commerce(r)
                && commerce(l) != commerce(r)
            {
                return Err(Failure::invalid(format!(
                    "Resolve commercial terms at {path}/{id}"
                )));
            }
        }
        if let Some(row) = combine(old, l, r, &format!("{path}/{id}"))? {
            results.insert(id, row);
        }
    }
    Ok(Value::Array(
        order
            .into_iter()
            .filter_map(|id| results.remove(id))
            .collect(),
    ))
}

fn combine(
    base: Option<&Value>,
    a: Option<&Value>,
    b: Option<&Value>,
    path: &str,
) -> Outcome<Option<Value>> {
    if a == b || b == base {
        return Ok(a.cloned());
    }
    if a == base {
        return Ok(b.cloned());
    }
    if matches!(path, "/offers" | "/processes")
        && let (Some(Value::Array(x)), Some(Value::Array(y)), Some(Value::Array(z))) = (base, a, b)
    {
        return named(x, y, z, path).map(Some);
    }
    let (Some(Value::Object(x)), Some(Value::Object(y)), Some(Value::Object(z))) = (base, a, b)
    else {
        return Err(Failure::invalid(format!("Merge conflict at {path}")));
    };
    let mut fields = serde_json::Map::new();
    for key in x
        .keys()
        .chain(y.keys())
        .chain(z.keys())
        .collect::<BTreeSet<_>>()
    {
        if let Some(value) = combine(x.get(key), y.get(key), z.get(key), &format!("{path}/{key}"))?
        {
            fields.insert(key.clone(), value);
        }
    }
    Ok(Some(Value::Object(fields)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merge_wholesale_sources_by_id_without_synthesizing_new_terms() {
        let base: Value =
            serde_json::from_str(include_str!("../../examples/business/trade_roast.json")).unwrap();
        let mut a = base.clone();
        let mut b = base.clone();
        a["offers"][0]["priceMinor"] = json!(1900);
        b["offers"][1]["deliveryDays"] = json!(7);
        b["offers"][0]["description"] = json!("October harvest");
        let merged = merge(base.clone(), a.clone(), b.clone()).unwrap();
        assert_eq!(merged["offers"][0]["priceMinor"], 1900);
        assert_eq!(merged["offers"][0]["description"], "October harvest");
        assert_eq!(merged["offers"][1]["deliveryDays"], 7);
        assert_eq!(merged, merge(base.clone(), b.clone(), a.clone()).unwrap());
        b["offers"][0]["taxBasisPoints"] = json!(700);
        assert!(merge(base.clone(), a.clone(), b.clone()).is_err());
        b["offers"].as_array_mut().unwrap().remove(0);
        assert!(merge(base, a, b).is_err());
    }
    #[test]
    fn merges_new_processes_by_identity_but_preserves_state_order() {
        let base = json!({"id":"shop","format":3,"processes":[{"id":"base","states":[1,2]}]});
        let mut a = base.clone();
        let mut b = base.clone();
        a["processes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"z"}));
        b["processes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"a"}));
        let result = merge(base.clone(), a.clone(), b.clone()).unwrap();
        assert_eq!(result["processes"][1]["id"], "a");
        a["processes"][0]["states"] = json!([2, 1]);
        b["processes"][0]["states"] = json!([1, 2, 3]);
        assert!(merge(base, a, b).is_err());
    }
    #[test]
    fn rejects_new_private_agent_grants_during_independent_catalogue_changes() {
        let base = json!({"id":"coffee","format":3,"processes":[{"id":"lots","agentRead":false}]});
        let mut left = base.clone();
        let mut right = base.clone();
        left["processes"][0]["agentRead"] = json!(true);
        right["offers"] = json!([{"id":"arabica"}]);
        assert!(merge(base, left, right).is_err());
    }
    #[test]
    fn combines_locales_but_rejects_competing_changes_and_exposure() {
        let base =
            json!({"id":"plans","format":2,"name":{"en":"Plans","de":"Pläne"},"agentReads":[]});
        let mut a = base.clone();
        let mut b = base.clone();
        a["name"]["en"] = json!("Membership");
        b["name"]["de"] = json!("Tarife");
        let merged = merge(base.clone(), a.clone(), b.clone()).unwrap();
        assert_eq!(merged["name"], json!({"en":"Membership","de":"Tarife"}));
        b["name"]["en"] = json!("Contracts");
        assert!(merge(base.clone(), a.clone(), b).is_err());
        let mut c = base.clone();
        c["agentReads"] = json!(["customers"]);
        assert!(merge(base, a, c).is_err());
    }
    #[test]
    fn lock_detects_changes_to_either_artifact_or_the_source() {
        let source = json!({"format":2});
        let manifest = json!({"id":"plans"});
        let contract = json!({"app":"plans"});
        let lock = json!({"compiler":1,"source":super::super::hash(&source),"manifest":super::super::hash(&manifest),"contract":super::super::hash(&contract)});
        assert!(integrity(&source, &manifest, &contract, &lock).is_ok());
        let changed = json!({});
        for (s, m, c) in [
            (&changed, &manifest, &contract),
            (&source, &changed, &contract),
            (&source, &manifest, &changed),
        ] {
            assert!(integrity(s, m, c, &lock).is_err());
        }
    }
}
