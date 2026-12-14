//! Tie a native buyer trial to an immutable staging revision, then release only the reviewed units.
use super::{Failure, Outcome, Run, Value, hash, json, package, runs, sandbox};
use crate::failure::Exit;
use std::collections::BTreeSet;
use veyndo_sdk::RequestOptions;

fn changed() -> Failure {
    Failure::new(
        Exit::Conflict,
        "Business, evidence or shop changed. Inspect the diff and run a new pilot",
    )
}
fn text(v: &Value) -> Outcome<&str> {
    v.as_str().filter(|s| !s.is_empty()).ok_or_else(changed)
}
fn offers(business: &Value) -> Outcome<&Vec<Value>> {
    if business["gaps"] != json!([]) {
        return Err(changed());
    }
    business["offers"]
        .as_array()
        .filter(|a| (1..=20).contains(&a.len()))
        .ok_or_else(changed)
}
fn only_price(row: &Value) -> Outcome<()> {
    let mut before = row["before"].clone();
    let after = &row["after"];
    if !before.is_object()
        || !after["price"].is_number()
        || after["price_decimal"] != after["price"]
        || before["price_decimal"] == after["price_decimal"]
    {
        return Err(changed());
    }
    for key in ["price", "price_decimal"] {
        before[key] = after[key].clone();
    }
    if before != *after {
        return Err(changed());
    }
    Ok(())
}

fn select(
    scope: &str,
    diff: &Value,
    manifest: &Value,
    business: &Value,
    prices_only: bool,
) -> Outcome<Vec<Value>> {
    let changes = diff["changes"].as_array().ok_or_else(changed)?;
    if diff["environment"] != scope
        || diff["reviewVersion"] != 1
        || text(&diff["lock"]["revision"])?.len() != 64
    {
        return Err(changed());
    }
    let mut keys = BTreeSet::new();
    let mut selected = vec![];
    let mut unit = |key: String, fresh: bool| -> Outcome<&Value> {
        let mut rows = changes.iter().filter(|c| c["key"] == key);
        let row = rows.next().ok_or_else(changed)?;
        if rows.next().is_some()
            || !keys.insert(key.clone())
            || row["conflict"] != false
            || row["strategy"] != "publish"
            || text(&row["digest"])?.len() != 64
        {
            return Err(changed());
        }
        if prices_only {
            only_price(row)?;
        } else if fresh {
            let lock = &diff["lock"]["units"][&key];
            if !lock.is_object()
                || lock.get("live") != Some(&Value::Null)
                || !lock["stageBase"].is_null()
                || !lock["liveBase"].is_null()
            {
                return Err(changed());
            }
        }
        selected.push(json!({"key":key,"digest":row["digest"]}));
        Ok(&row["after"])
    };
    let app = text(&manifest["id"])?;
    if business["appendOffers"] == true {
        // Publish the app once. Further groups contain only new products and guides.
        let key = format!("app:{app}");
        let lock = &diff["lock"]["units"][&key];
        let expected = hash(&json!({"active":true,"manifest":manifest}));
        if lock["stage"]["digest"] != expected
            || lock["live"]["digest"] != expected
            || changes.iter().any(|row| row["key"] == key)
        {
            return Err(changed());
        }
    } else if !prices_only {
        let installed = unit(format!("app:{app}"), true)?;
        if installed["manifest"] != *manifest || installed["active"] != true {
            return Err(changed());
        }
    }
    for offer in offers(business)? {
        let product = &offer["product"];
        let id = text(&product["id"])?;
        let p = unit(format!("product:{id}"), true)?;
        let c = &product["commerce"];
        let translation = &product["translations"][text(&business["locale"])?];
        if p["id"] != id
            || p["active"] != true
            || p["product_number"] != product["catalog"]["productNumber"]
            || p["price_decimal"].as_f64() != c["price"].as_f64()
            || p["tax_rate_decimal"].as_f64() != c["taxRate"].as_f64()
            || p["min_purchase"] != c["minPurchase"]
            || p["purchase_steps"] != c["purchaseSteps"]
            || p["delivery_days"] != c["deliveryDays"]
            || p["name"] != translation["name"]
            || p["description"] != translation["description"]
            || p["extra"]["priceCurrency"] != business["currency"]
            || p["advanced_prices"] != json!([])
        {
            return Err(changed());
        }
        if prices_only {
            continue;
        }
        let guide = unit(format!("appdata:{app}:entries:{id}"), false)?;
        let mut expected = offer["guide"]["fields"].clone();
        expected["id"] = json!(id);
        if guide != &expected {
            return Err(changed());
        }
    }
    Ok(selected)
}

fn evidence<'a>(
    status: &'a Value,
    preview: &Value,
    scope: &str,
    task: &str,
    count: usize,
) -> Outcome<&'a Value> {
    let proof = &status["trialReport"];
    let checks = proof["checks"].as_array().ok_or_else(changed)?;
    let plans = preview["plans"].as_array().ok_or_else(changed)?;
    if status["state"] != "ready"
        || status["taskId"] != task
        || proof["taskId"] != task
        || proof["scope"] != scope
        || proof["digest"] != preview["digest"]
        || proof["passed"] != true
        || proof["published"] != false
        || proof["completed"] != preview["calls"]
        || proof["journeys"] != count
        || checks.len() != count
        || plans.len() != count
        || checks.iter().zip(plans).any(|(c, p)| {
            !p["expected"].is_object()
                || c["expected"] != p["expected"]
                || ["currency", "grossMinor", "scale"]
                    .iter()
                    .any(|k| c["actual"][k] != p["expected"][k] || c["actual"][k].is_null())
                || c["passed"] != true
                || c["actual"]["lineMatches"] != true
        })
    {
        return Err(changed());
    }
    Ok(proof)
}

pub(super) async fn run(
    run: &Run,
    scope: &str,
    source: Value,
    task: Option<String>,
    approve: Option<String>,
    prices_only: bool,
) -> Outcome<Value> {
    let shop = run.context.require_shop()?;
    sandbox::known(run, scope).await?;
    let (manifest, _, lock, release) = package::compile(run, &source).await?;
    let business = release.ok_or_else(changed)?;
    let client = run.context.client()?;
    let diff = client
        .studio()
        .get_environments_by_id_diff(scope, RequestOptions::default())
        .await?;
    let selected = select(scope, &diff, &manifest, &business, prices_only)?;
    let revision = &diff["lock"]["revision"];
    let binding = json!({"version":1,"server":run.context.server,"shop":shop,"sandbox":scope,"revision":revision,"package":lock,"units":selected});
    let id = hash(&binding);
    let Some(task) = task else {
        let queued = approve.is_some();
        let data = runs::queue(run, scope, source, &id, approve, None).await?;
        return Ok(
            json!({"phase":"trial","binding":binding,"queued":queued,"published":false,"result":data}),
        );
    };
    let preview = runs::queue(run, scope, source, &id, None, None).await?;
    let status = runs::status(run, scope, &task, false).await?;
    let proof = evidence(
        &status["runs"][0],
        &preview["preview"],
        scope,
        &task,
        offers(&business)?.len(),
    )?;
    let digest = hash(&json!(["publish", binding, proof]));
    let Some(token) = approve else {
        let changes = diff["changes"]
            .as_array()
            .ok_or_else(changed)?
            .iter()
            .filter(|row| selected.iter().any(|s| s["key"] == row["key"]))
            .collect::<Vec<_>>();
        return Ok(
            json!({"phase":"release","reviewDigest":digest,"binding":binding,"evidence":proof,
            "changes":changes,"inventoryCopied":false,"published":false}),
        );
    };
    if token != digest {
        return Err(changed());
    }
    let body = json!({"approve":true,"revision":revision,"selections":selected});
    let receipt = client
        .studio()
        .post_environments_by_id_release(scope, RequestOptions::json(body))
        .await?;
    text(&receipt["id"])?;
    let actual = receipt["published"].as_array().ok_or_else(changed)?;
    if actual.len() != selected.len() || selected.iter().any(|s| !actual.contains(&s["key"])) {
        return Err(Failure::new(
            Exit::Failure,
            "Unexpected release receipt. Inspect shop history before continuing",
        ));
    }
    Ok(
        json!({"phase":"release","binding":binding,"published":true,"receipt":receipt,"inventoryCopied":false,"task":task}),
    )
}

pub(super) async fn observe(run: &Run, source: Value) -> Outcome<Value> {
    let shop = run.context.require_shop()?;
    let (_, _, lock, release) = package::compile(run, &source).await?;
    let business = release.ok_or_else(changed)?;
    let client = run.context.client()?;
    let report = client
        .studio()
        .post_merchant_reports(RequestOptions::json(
            json!({"currency":business["currency"]}),
        ))
        .await?;
    if report["permissions"]["products"] != true
        || report["filters"]["currency"] != business["currency"]
    {
        return Err(changed());
    }
    let products = report["products"].as_array().ok_or_else(changed)?;
    let mut rows = vec![];
    for offer in offers(&business)? {
        let id = text(&offer["product"]["id"])?;
        let live = client
            .catalog()
            .get_merchant_products_by_id(id, RequestOptions::default())
            .await?;
        let expected = &offer["product"]["commerce"];
        if live["id"] != id
            || live["catalog"]["productNumber"] != offer["product"]["catalog"]["productNumber"]
            || live["extra"]["priceCurrency"] != business["currency"]
            || live["commerce"]["price"].as_f64() != expected["price"].as_f64()
            || live["commerce"]["minPurchase"] != expected["minPurchase"]
            || live["commerce"]["purchaseSteps"] != expected["purchaseSteps"]
            || live["commerce"]["advancedPrices"] != json!([])
        {
            return Err(changed());
        }
        let found = products.iter().find(|r| r["id"] == id);
        let ordered = found
            .map(|r| text(&r["quantity"])?.parse::<u64>().map_err(|_| changed()))
            .transpose()?;
        let stock = live["commerce"]["stock"].as_i64().ok_or_else(changed)?;
        let minimum = live["commerce"]["minPurchase"]
            .as_i64()
            .ok_or_else(changed)?;
        let action = if stock < minimum {
            "reviewAvailability"
        } else if let Some(q) = ordered {
            if q > stock as u64 {
                "reviewReplenishment"
            } else {
                "monitor"
            }
        } else {
            "outsideReportOrNoSales"
        };
        rows.push(json!({"product":id,"stock":stock,"minimum":minimum,"reportedUnits":ordered,"orders":found.map(|r|&r["orders"]),"suggestion":action}));
    }
    let filters = &report["filters"];
    Ok(
        json!({"shop":shop,"source":lock["source"],"from":filters["from"],"toExclusive":filters["toExclusive"],
        "currency":filters["currency"],"shopTotals":report["totals"],"offers":rows,"topProductsLimit":20,"written":false}),
    )
}

pub(super) async fn reprice(
    run: &Run,
    scope: &str,
    source: Value,
    id: &str,
    approve: Option<String>,
) -> Outcome<Value> {
    let shop = run.context.require_shop()?;
    sandbox::known(run, scope).await?;
    let (_, _, lock, release) = package::compile(run, &source).await?;
    let business = release.ok_or_else(changed)?;
    let item = offers(&business)?
        .iter()
        .find(|x| x["product"]["id"] == id)
        .ok_or_else(changed)?;
    let product = &item["product"];
    let client = run.context.client_for(scope)?;
    let mut current = client
        .catalog()
        .get_merchant_products_by_id(id, RequestOptions::default())
        .await?;
    let before = &current["commerce"]["price"];
    let after = &product["commerce"]["price"];
    if current["id"] != id
        || current["catalog"]["productNumber"] != product["catalog"]["productNumber"]
        || !current["contentRevision"].is_number()
        || current["extra"]["priceCurrency"] != business["currency"]
        || current["commerce"]["advancedPrices"] != json!([])
        || !before.is_number()
        || !after.is_number()
        || before.as_f64() == after.as_f64()
    {
        return Err(changed());
    }
    let review = json!({"server":run.context.server,"shop":shop,"sandbox":scope,"source":lock["source"],
        "id":id,"sku":current["catalog"]["productNumber"],"revision":current["contentRevision"],
        "currency":business["currency"],"from":before,"to":after});
    let digest = hash(&json!(["stagePrice", review]));
    let Some(token) = approve else {
        return Ok(json!({"review":review,"reviewDigest":digest,"staged":false,"published":false}));
    };
    if token != digest {
        return Err(changed());
    }
    current["commerce"]
        .as_object_mut()
        .ok_or_else(changed)?
        .remove("stock");
    current["commerce"]["price"] = after.clone();
    client
        .catalog()
        .put_merchant_products_by_id(id, RequestOptions::json(current))
        .await?;
    Ok(json!({"review":review,"staged":true,"published":false}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trial_receipts_are_scoped_and_must_match_each_native_quote() {
        let expected =
            json!({"product":"cup","quantity":1,"currency":"EUR","scale":2,"grossMinor":"1900"});
        let preview = json!({"digest":"snapshot","calls":3,"plans":[{"expected":expected}]});
        let status = json!({"state":"ready","taskId":"t","trialReport":{"scope":"stage","taskId":"t","digest":"snapshot",
            "passed":true,"published":false,"completed":3,"journeys":1,"checks":[{"expected":expected,"passed":true,
            "actual":{"lineMatches":true,"currency":"EUR","scale":2,"grossMinor":"1900"}}]}});
        assert!(evidence(&status, &preview, "stage", "t", 1).is_ok());
        for (path, value) in [
            ("/state", json!("uncertain")),
            ("/taskId", json!("other")),
            ("/trialReport/scope", json!("other")),
            ("/trialReport/digest", json!("stale")),
            ("/trialReport/completed", json!(2)),
            ("/trialReport/checks/0/actual/grossMinor", json!("1901")),
            ("/trialReport/checks/0/actual/currency", json!("USD")),
            ("/trialReport/checks/0/actual/lineMatches", json!(false)),
            ("/trialReport/checks/0/expected/product", json!("other")),
            ("/trialReport/checks", json!([])),
        ] {
            let mut changed = status.clone();
            *changed.pointer_mut(path).unwrap() = value;
            assert!(
                evidence(&changed, &preview, "stage", "t", 1).is_err(),
                "{path}"
            );
        }
    }
    #[test]
    fn a_price_release_rejects_other_changes_and_inconsistent_prices() {
        let item = json!({"price":4,"price_decimal":4,"name":"Cup","tax_rate":19});
        let mut row = json!({"before":item,"after":item});
        assert!(only_price(&row).is_err());
        row["after"]["price"] = json!(5);
        assert!(only_price(&row).is_err());
        row["after"]["price_decimal"] = json!(5);
        assert!(only_price(&row).is_ok());
        for (field, v) in [
            ("tax_rate", json!(0)),
            ("name", json!("Jar")),
            ("tags", json!(["flash"])),
        ] {
            let mut altered = row.clone();
            altered["after"][field] = v;
            assert!(only_price(&altered).is_err());
        }
    }
}
