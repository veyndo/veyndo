//! Result contracts shared by cart projections and planner operations. Owners may enrich cart fields.
use super::planner;
use crate::apps;
use serde_json::{Value, json};
use veyndo_core::{Error, Result};

pub(super) fn schema(name: &str) -> Option<Value> {
    if let Some(schema) = task_output(name) {
        return Some(schema);
    }
    match name {
        "cart.create" | "cart.quote" | "cart.replace" | "checkout.select" => Some(cart()),
        "checkout.complete" => Some(checkout_complete()),
        "checkout.options" => Some(checkout_options()),
        planner::LIST => Some(list()),
        planner::CHECK => Some(check()),
        "automation.catalog" => Some(automation_catalog()),
        n if n.starts_with("b2b.") => Some(b2b_result()),
        n if n.starts_with("pos.") => Some(pos_result()),
        n if n.starts_with("currency.") || n.starts_with("merchant.currencies.") => {
            Some(currency_result())
        }
        n if n.starts_with("privacy.")
            || n.starts_with("legal.")
            || n.starts_with("merchant.legal.") =>
        {
            Some(legal_result())
        }
        n if n.starts_with("knowledge.") => Some(knowledge_result()),
        n if n.starts_with("automation.") => Some(automation_result()),
        n if n.starts_with("catalog.")
            || n.starts_with("merchant.product")
            || n.starts_with("merchant.categor") =>
        {
            Some(catalog_result())
        }
        n if n.starts_with("merchant.order")
            || n.starts_with("merchant.delivery")
            || n.starts_with("merchant.receipt")
            || n.starts_with("account.orders")
            || n.starts_with("account.reorder") =>
        {
            Some(order_result())
        }
        n if n.starts_with("checkout.payment") || n.starts_with("merchant.payment") => {
            Some(payment_result())
        }
        n if n.starts_with("merchant.customer")
            || n.starts_with("account.")
            || n.starts_with("team.") =>
        {
            Some(party_result())
        }
        n if n.starts_with("merchant.run.")
            || n.starts_with("merchant.scenario.")
            || n.starts_with("merchant.agents.")
            || n.starts_with("developer.") =>
        {
            Some(run_result())
        }
        n if n.starts_with("studio.")
            || n.starts_with("merchant.site.")
            || n.starts_with("merchant.grid.")
            || n.starts_with("merchant.reports.") =>
        {
            Some(workspace_result())
        }
        _ => Some(domain_result()),
    }
}

/// Required projections of the records returned by each owner. Extra fields are preserved.
fn task_output(name: &str) -> Option<Value> {
    let fields = match name {
        "catalog.search" => {
            "elements:array hasMore:boolean limit:integer locale:string currencyContext:object"
        }
        "merchant.products" => "elements:array hasMore:boolean limit:integer",
        "merchant.delivery.split" => "id:string revision:integer deliveries:array",
        "commerce.models.compile" => {
            "rootId:string rootVersion:string digest:string entries:object"
        }
        "commerce.offers.publish" => "offerId:string offerVersion:integer digest:string",
        "commerce.offers.list" => "offers:array",
        "commerce.offers.request" | "commerce.offers.quote" => {
            "quoteId:string digest:string terms:object expiresAt:integer"
        }
        "commerce.quotes.confirm" | "commerce.quotes.receipt" | "commerce.quotes.accept" => {
            "agreementId:string quoteId:string quoteDigest:string terms:object records:array"
        }
        "commerce.agreements.bind" | "commerce.agreements.settle" => {
            "agreementId:string modelId:string modelVersion:string compiledDigest:string openObligations:integer status:string revision:integer"
        }
        "commerce.capacity.pool.save" => "resourceKey:string totalCapacity:integer unit:string",
        "commerce.capacity.reserve" => {
            "id:string resourceKey:string startsAt:integer endsAt:integer quantity:integer state:string"
        }
        "commerce.capacity.release" => "id:string released:boolean",
        "commerce.entitlements.grant" | "commerce.entitlements.transition" => {
            "id:string orderId:string subjectId:string holderId:string state:string usedCount:integer revision:integer"
        }
        "commerce.rentals.create" => {
            "id:string orderId:string resourceKey:string state:string depositMinor:integer depositCapturedMinor:integer revision:integer"
        }
        "commerce.rentals.transition" => "rental:object capacityReleased:boolean",
        "commerce.metering.record" => {
            "subscriptionId:string externalEventId:string acceptedAsNew:boolean periodTotalUnits:integer"
        }
        "commerce.metering.rate" => {
            "subscriptionId:string periodKey:string tariffVersion:string currency:string totalUnits:integer rated:object"
        }
        "commerce.splits.record" => {
            "orderId:string currency:string currencyScale:integer grossMinor:integer revision:integer refundedMinor:integer shares:array releasedParties:array"
        }
        "commerce.splits.release" => "orderId:string partyId:string releasedMinor:integer",
        "commerce.splits.refund" => "orderId:string refundMinor:integer parts:array",
        "commerce.reconcile" => {
            "settled:boolean openObligations:integer openBalanceMinor:integer nextActions:array"
        }
        "commerce.tasks.plan" => {
            "profileId:string profileVersion:string channel:string tasks:array missingBindings:array"
        }
        "commerce.tools.discover" => "query:string tools:array",
        _ => return None,
    };
    let mut properties = serde_json::Map::new();
    for field in fields.split_whitespace() {
        let (key, kind) = field.split_once(':').expect("static result contract");
        properties.insert(key.into(), json!({"type":kind}));
    }
    let required = properties.keys().collect::<Vec<_>>();
    Some(json!({"type":"object","properties":properties,"required":required}))
}

fn strings() -> Value {
    json!({"type":"array","items":{"type":"string"}})
}

fn cart() -> Value {
    // All four operations project the same cart. Historical frozen carts can lack locale or minor totals.
    let amount = json!({"type":"object","properties":{
        "totalPrice":{"type":"number"},"currency":{"type":"string"},"currencyScale":{"type":"integer"},
        "totalMinor":{"type":"string"},"unitPrice":{"type":"number"}
    },"required":["totalPrice"]});
    let line = json!({"type":"object","properties":{
        "id":{"type":"string"},"quantity":{"type":"integer","minimum":1},"price":amount
    },"required":["id","quantity","price"]});
    json!({"type":"object","properties":{
        "id":{"type":"string"},"status":{"type":"string"},"revision":{"type":"integer","minimum":0},
        "lineItems":{"type":"array","items":line},"price":amount,
        "selectionNeedsConfirmation":{"type":"boolean"}
    },"required":["id","status","revision","lineItems","price"]})
}

fn checkout_complete() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},
        "orderNumber":{"type":"string"},
        "state":{"type":"string"},
        "cart":{"type":"object"},
        "payment":{"type":"object"},
        "obligations":{"type":"array","items":{"type":"object"}},
        "approvalRequired":{"type":"boolean"},
        "approvalId":{"type":"string"},
        "status":{"type":"string"}
    },"required":["id","orderNumber"]})
}

fn checkout_options() -> Value {
    json!({"type":"object","properties":{
        "shippingMethods":{"type":"array","items":{"type":"object"}},
        "paymentMethods":{"type":"array","items":{"type":"object"}},
        "countries":{"type":"array","items":{"type":"object"}},
        "currencies":{"type":"array","items":{"type":"object"}}
    }})
}

fn b2b_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"status":{"type":"string"},"revision":{"type":"integer","minimum":0},
        "companyId":{"type":"string"},"unitId":{"type":"string"},"items":{"type":"array"}
    }})
}

fn pos_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"status":{"type":"string"},"registerId":{"type":"string"},
        "sessionId":{"type":"string"},"totalMinor":{"type":"integer"},"items":{"type":"array"}
    }})
}

fn currency_result() -> Value {
    json!({"type":"object","properties":{
        "currencies":{"type":"array"},"selected":{"type":"string"},"base":{"type":"string"},
        "jobId":{"type":"string"},"status":{"type":"string"},"jobs":{"type":"array"}
    }})
}

fn legal_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"status":{"type":"string"},"version":{"type":"string"},
        "requests":{"type":"array"},"accepted":{"type":"boolean"}
    }})
}

fn knowledge_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"status":{"type":"string"},"items":{"type":"array"},
        "documents":{"type":"array"},"claims":{"type":"array"},"experiments":{"type":"array"}
    }})
}

fn automation_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"revision":{"type":"integer","minimum":0},"valid":{"type":"boolean"},
        "items":{"type":"array"},"flows":{"type":"array"},"rules":{"type":"array"}
    }})
}

fn automation_catalog() -> Value {
    let objects = json!({"type":"array","items":{"type":"object"}});
    json!({"type":"object","properties":{
        "upstream":{"type":"string"},
        "conditions":strings(),
        "fields":strings(),
        "events":strings(),
        "apps":objects,
        "rules":objects,
        "actions":strings(),
        "actionFacts":objects,
        "sourceConditions":objects,
        "sourceActions":objects,
        "flowCatalogVersion":{"type":"integer","minimum":1},
        "completeUpstreamConditionCatalog":{"type":"boolean"},
        "pipelineContract":{"type":"object"}
    },"required":["events","conditions","actions","sourceConditions","sourceActions"]})
}

fn catalog_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"revision":{"type":"integer","minimum":0},
        "products":{"type":"array"},"categories":{"type":"array"},"items":{"type":"array"}
    }})
}

fn order_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"orderNumber":{"type":"string"},"state":{"type":"string"},
        "revision":{"type":"integer","minimum":0},"orders":{"type":"array"},"receipts":{"type":"array"}
    }})
}

fn payment_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"state":{"type":"string"},"status":{"type":"string"},
        "methods":{"type":"array"},"providers":{"type":"array"},"settlement":{"type":"object"}
    }})
}

fn party_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"email":{"type":"string"},"roles":{"type":"array"},
        "customers":{"type":"array"},"addresses":{"type":"array"}
    }})
}

fn run_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"runId":{"type":"string"},"status":{"type":"string"},
        "state":{"type":"string"},"runs":{"type":"array"},"items":{"type":"array"}
    }})
}

fn workspace_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"revision":{"type":"integer","minimum":0},"status":{"type":"string"},
        "document":{"type":"object"},"items":{"type":"array"}
    }})
}

fn domain_result() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string"},"status":{"type":"string"},"revision":{"type":"integer","minimum":0},
        "ok":{"type":"boolean"},"items":{"type":"array"}
    }})
}

fn list() -> Value {
    let facts = json!({"type":"object","properties":{
        "audience":{"type":"string","enum":["shopper","merchant"]},"writes":{"type":"boolean"},
        "permissions":strings(),"requires":strings(),"risk":{"type":"string","enum":["low","medium","high"]},
        "effects":strings(),"conditions":strings()
    },"required":["audience","writes","permissions","requires","risk","effects","conditions"]});
    let operation = json!({"type":"object","properties":{
        "name":{"type":"string"},"admitted":{"type":"boolean"},"readOnly":{"type":"boolean"},
        "requiresApproval":{"type":"boolean"},"facts":facts,"ucp":strings(),"cost":{"type":"string"}
    },"required":["name","admitted","readOnly","requiresApproval","facts","ucp","cost"]});
    let flow = json!({"type":"object","properties":{
        "name":{"type":"string"},"admitted":{"type":"boolean"},"requiresApproval":{"type":"boolean"},
        "facts":facts,"cost":{"type":"string"}
    },"required":["name","admitted","requiresApproval","facts","cost"]});
    let ucp = json!({"type":"object","properties":{
        "id":{"type":"string"},"version":{"type":"string"},"operations":strings(),
        "requiresApproval":{"type":"boolean"}
    },"required":["id","version","operations","requiresApproval"]});
    json!({"type":"object","properties":{
        "version":{"type":"integer","enum":[1]},"operations":{"type":"array","items":operation},
        "flowActions":{"type":"array","items":flow},"ucpCapabilities":{"type":"array","items":ucp}
    },"required":["version","operations","flowActions","ucpCapabilities"],"additionalProperties":false})
}

fn check() -> Value {
    let step = json!({"type":"object","properties":{
        "index":{"type":"integer","minimum":0},"name":{"type":"string"},
        "verdict":{"type":"string","enum":["allowed","approval","blocked","unknown"]},
        "reasons":strings(),"unmetRequires":strings(),"compensation":{"type":"string"},
        "argumentError":{"type":"string"}
    },"required":["index","name","verdict","reasons","unmetRequires"],"additionalProperties":false});
    json!({"type":"object","properties":{
        "steps":{"type":"array","items":step,"minItems":1,"maxItems":50},
        "approvalRequired":{"type":"boolean"},"executable":{"type":"boolean"}
    },"required":["steps","approvalRequired","executable"],"additionalProperties":false})
}

/// Requests keep the native 64 KiB budget. A full catalogue can exceed it. Check the entire
/// envelope and every member of unconstrained collections separately, never a sample.
pub(super) fn validate(schema: &Value, value: &Value) -> Result<()> {
    if apps::validate_native_input(schema, value).is_ok() {
        return Ok(());
    }
    let bytes = value.to_string().len();
    if !(65_537..=1_048_576).contains(&bytes) {
        return Err(Error::output_contract());
    }
    let mut envelope = value.clone();
    check_collections(schema, &mut envelope)?;
    apps::validate_native_input(schema, &envelope).map_err(|_| Error::output_contract())
}

fn check_collections(schema: &Value, value: &mut Value) -> Result<()> {
    // Only descend through declared records. A parent enum or array-level constraint
    // (length, uniqueness, etc.) must always be checked on the original value.
    if schema.get("enum").is_some() {
        return Ok(());
    }
    if let (Some(fields), Some(properties)) = (
        value.as_object_mut(),
        schema.get("properties").and_then(Value::as_object),
    ) {
        for (key, field) in fields {
            if let Some(child) = properties.get(key) {
                check_collections(child, field)?;
            }
        }
    } else if let Some(items) = value.as_array_mut()
        && schema.as_object().is_some_and(|s| s.len() == 2)
        && schema.get("type").and_then(Value::as_str) == Some("array")
        && let Some(item) = schema.get("items").filter(|item| item.is_object())
    {
        if items.len() > 1000 {
            return Err(Error::output_contract());
        }
        let wrapper = json!({"type":"object","properties":{"item":item}});
        for member in items.drain(..) {
            let wrapped = Value::Object([("item".into(), member)].into_iter().collect());
            apps::validate_native_input(&wrapper, &wrapped)
                .map_err(|_| Error::output_contract())?;
        }
    }
    Ok(())
}
