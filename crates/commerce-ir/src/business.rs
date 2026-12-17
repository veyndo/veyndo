//! Compile a business description to one native app, merchant workflows and a reproducible catalogue.
use super::{capability, digest, workspace};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_app_model::{
    declarations::identifier,
    lifecycle,
    manifest::{Manifest, canonical_digest},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Business {
    format: u8,
    id: String,
    version: String,
    locale: String,
    name: String,
    intent: String,
    currency: String,
    offers: Vec<Offer>,
    #[serde(default)]
    append_offers: bool,
    processes: Vec<Process>,
    shopper_title: String,
    public_agent_read: bool,
    order_review: String,
    quote_review: String,
    gaps: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Offer {
    id: String,
    sku: String,
    name: String,
    description: String,
    guide: String,
    price_minor: u64,
    tax_basis_points: u32,
    stock: u32,
    minimum: u32,
    increment: u32,
    delivery_days: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Process {
    id: String,
    title: String,
    fields: Vec<Field>,
    states: Vec<State>,
    agent_read: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    id: String,
    label: String,
    kind: String,
    required: bool,
    immutable: bool,
    reference: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    id: String,
    label: String,
    next: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub locale: String,
    pub currency: String,
    pub offers: Vec<Item>,
    /// Continue a reviewed catalogue on an identical private installation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub append_offers: bool,
    pub shop_wide_reviews: Vec<String>,
    pub private_agent_reads: Vec<String>,
    pub public_agent_read: bool,
    pub gaps: Vec<String>,
    pub lifecycle_checks: usize,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub product: Value,
    pub guide: Value,
    pub price_probe: Value,
}
pub struct BusinessPackage {
    pub manifest: Value,
    pub contract: Value,
    pub lock: Value,
    pub release: Release,
}
type Result<T> = std::result::Result<T, &'static str>;
fn text(s: &str, limit: usize) -> bool {
    !s.trim().is_empty() && s.len() <= limit && !s.contains('\0')
}
fn label(locale: &str, s: &str) -> Value {
    json!({"en":s, (locale):s})
}

fn entity(p: &Process, locale: &str, known: &BTreeSet<&str>) -> Result<Value> {
    if !identifier(&p.id)
        || p.id.len() > 23
        || ["entries", "workspace", "shopper"].contains(&p.id.as_str())
        || !text(&p.title, 80)
        || !(2..=12).contains(&p.states.len())
        || !(1..=12).contains(&p.fields.len())
    {
        return Err("Expected named processes, 1..12 fields and 2..12 states");
    }
    let mut fields = Vec::new();
    let mut immutable = Vec::new();
    for f in &p.fields {
        if !identifier(&f.id)
            || f.id == "status"
            || !text(&f.label, 80)
            || !matches!(f.kind.as_str(), "string" | "integer" | "boolean")
        {
            return Err("Invalid business field");
        }
        let mut field =
            json!({"name":f.id,"kind":f.kind,"label":label(locale,&f.label),"required":f.required});
        if !f.reference.is_empty() {
            if f.kind != "string" || !known.contains(f.reference.as_str()) {
                return Err("Reference must identify an earlier process");
            }
            field
                .as_object_mut()
                .unwrap()
                .insert("references".into(), json!(f.reference));
        }
        if f.immutable {
            immutable.push(f.id.clone())
        }
        fields.push(field);
    }
    let ids: BTreeSet<_> = p.states.iter().map(|s| s.id.as_str()).collect();
    if ids.len() != p.states.len() {
        return Err("Duplicate workflow state");
    }
    let mut choices = vec![];
    let mut transitions = vec![];
    let mut reachable = BTreeSet::from([p.states[0].id.as_str()]);
    let mut finishing: BTreeSet<_> = p
        .states
        .iter()
        .filter(|s| s.next.is_empty())
        .map(|s| s.id.as_str())
        .collect();
    for state in &p.states {
        if !identifier(&state.id)
            || !text(&state.label, 80)
            || state.next.iter().collect::<BTreeSet<_>>().len() != state.next.len()
        {
            return Err("Invalid state or duplicate transition");
        }
        choices.push(json!({"value":state.id,"label":label(locale,&state.label)}));
        for next in &state.next {
            if !ids.contains(next.as_str()) || next == &state.id {
                return Err("Invalid workflow destination");
            }
            transitions.push(json!({"from":state.id,"to":next}));
        }
    }
    for _ in 0..ids.len() {
        for s in &p.states {
            if reachable.contains(s.id.as_str()) {
                reachable.extend(s.next.iter().map(String::as_str));
            }
            if s.next.iter().any(|n| finishing.contains(n.as_str())) {
                finishing.insert(&s.id);
            }
        }
    }
    if reachable != ids || finishing != ids {
        return Err("Every business state must be reachable and have a route to completion");
    }
    fields.push(json!({"name":"status","kind":"string","label":label(locale,"Status"),"required":true,"choices":choices}));
    Ok(
        json!({"name":p.id,"label":label(locale,&p.title),"fields":fields,"workflow":{"field":"status","initial":p.states[0].id,"transitions":transitions,"immutableFields":immutable}}),
    )
}

fn verify(m: &Manifest, b: &Business) -> Result<usize> {
    let mut total = 0;
    for p in &b.processes {
        let e = m
            .entities
            .iter()
            .find(|e| e.name == p.id)
            .ok_or("Missing workflow")?;
        for to in &p.states {
            let after = json!({"status":to.id});
            if lifecycle::change(e, None, &after).is_ok() != (to.id == p.states[0].id) {
                return Err("Incorrect initial state");
            }
            total += 1;
            for from in &p.states {
                let before = json!({"status":from.id});
                if lifecycle::change(e, Some(&before), &after).is_ok()
                    != (from.id == to.id || from.next.contains(&to.id))
                {
                    return Err("Lifecycle conformance mismatch");
                }
                total += 1;
            }
            for field in p.fields.iter().filter(|f| f.immutable) {
                let mut changed = after.clone();
                changed[&field.id] = json!("changed");
                if lifecycle::change(e, Some(&after), &changed).is_ok() {
                    return Err("Immutable field may change");
                }
                total += 1;
            }
        }
    }
    Ok(total)
}
fn policies(b: &Business) -> Result<Vec<veyndo_app_model::native_lifecycle::Contract>> {
    let mut rules = vec![];
    let recipe: Manifest = serde_json::from_str(include_str!(
        "../../../extensions/apps/production-review/manifest.json"
    ))
    .map_err(|_| "Invalid native lifecycle recipe")?;
    for (object, title) in [("order", &b.order_review), ("quote", &b.quote_review)] {
        if title.is_empty() {
            continue;
        }
        if !text(title, 80) {
            return Err("Invalid native review title");
        }
        let mut rule = recipe
            .lifecycles
            .iter()
            .find(|c| c.object == object)
            .ok_or("Missing lifecycle")?
            .clone();
        let state = rule.states.first_mut().ok_or("Missing state")?;
        state.label = std::collections::HashMap::from([
            ("en".to_string(), title.clone()),
            (b.locale.clone(), title.clone()),
        ]);
        for transition in &mut rule.transitions {
            let language = b.locale.split('-').next().unwrap();
            let labels = &mut transition.label;
            let value = labels
                .iter()
                .find(|(k, _)| k.split('-').next() == Some(language))
                .map(|(_, v)| v)
                .or_else(|| labels.get("en-GB"))
                .ok_or("Missing transition label")?
                .clone();
            labels.insert(b.locale.clone(), value);
        }
        rules.push(rule);
    }
    Ok(rules)
}
fn offers(b: &Business, scale: u8) -> Result<Vec<Item>> {
    let mut codes = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut items = vec![];
    if scale > 3 {
        return Err("Unsupported currency scale");
    }
    let unit = 10_u64.pow(scale.into());
    for o in &b.offers {
        if !identifier(&o.id)
            || !ids.insert(&o.id)
            || !text(&o.sku, 64)
            || !codes.insert(o.sku.trim().to_uppercase())
            || !text(&o.name, 150)
            || !text(&o.description, 2000)
            || !text(&o.guide, 1500)
            || o.price_minor == 0
            || o.price_minor > 1_000_000 * unit
            || o.tax_basis_points > 5000
            || o.stock > 1_000_000
            || o.delivery_days > 365
            || !(1..=1_000_000).contains(&o.minimum)
            || !(1..=1_000_000).contains(&o.increment)
        {
            return Err("Invalid offer, money, quantity or duplicate product identity");
        }
        let product = json!({"id":o.id,"revision":0,"catalog":{"active":true,"productNumber":o.sku,"categoryIds":[]},
            "translations":{(&b.locale):{"name":o.name,"description":o.description}},
            "extra":{"priceCurrency":b.currency,"automation":{}},
            "commerce":{"price":o.price_minor as f64/unit as f64,"taxRate":f64::from(o.tax_basis_points)/100.0,
               "stock":o.stock,"minPurchase":o.minimum,"purchaseSteps":o.increment,"deliveryDays":o.delivery_days,"advancedPrices":[],"media":[],"properties":{}}});
        let guide = json!({"id":o.id,"revision":0,"fields":{"product_id":o.id,"title":{(&b.locale):o.name},"body":{(&b.locale):o.guide}}});
        items.push(Item {
            product,
            guide,
            price_probe: Value::Null,
        });
    }
    Ok(items)
}
pub fn compile(source: &Value, scale: u8) -> Result<BusinessPackage> {
    let b: Business =
        serde_json::from_value(source.clone()).map_err(|_| "Invalid format 3 business document")?;
    if b.format != 3
        || source.to_string().len() > 49152
        || !identifier(&b.id)
        || !text(&b.name, 80)
        || !text(&b.intent, 800)
        || !text(&b.shopper_title, 80)
        || !text(&b.locale, 20)
        || !b
            .locale
            .bytes()
            .all(|c| c.is_ascii_alphabetic() || c == b'-')
        || b.currency.len() != 3
        || !b.currency.bytes().all(|c| c.is_ascii_uppercase())
        || !(1..=6).contains(&b.processes.len())
        || !(1..=20).contains(&b.offers.len())
        || b.gaps.len() > 16
        || b.gaps.iter().any(|g| !text(g, 350))
    {
        return Err("Invalid business identity, language, currency, processes, offers or gaps");
    }
    let name = label(&b.locale, &b.name);
    let intent = label(&b.locale, &b.intent);
    let mut known = BTreeSet::new();
    let mut entities = vec![];
    let mut agent = vec![];
    for p in &b.processes {
        entities.push(entity(p, &b.locale, &known)?);
        if !known.insert(p.id.as_str()) {
            return Err("Duplicate business process");
        }
        if p.agent_read {
            agent.push(p.id.clone())
        }
    }
    let private = json!({"format":2,"id":b.id,"version":b.version,"name":name,"intent":intent,"readPermission":"orders.read","writePermission":"orders.write","entities":entities,"agentReads":agent,"transitions":[]});
    let (manifest, mut contract, _) = workspace::compile(&private)?;
    let (public, tools, _) = capability::compile(
        &json!({"format":1,"id":b.id,"version":b.version,"name":label(&b.locale,&b.shopper_title),"intent":intent,"context":"product","storefront":true,"agentRead":b.public_agent_read}),
    )?;
    let mut typed: Manifest = serde_json::from_value(manifest).map_err(|_| "Invalid workspace")?;
    let public: Manifest = serde_json::from_value(public).map_err(|_| "Invalid buyer surface")?;
    typed.entities.extend(public.entities);
    typed.actions.extend(public.actions);
    typed.surfaces.extend(public.surfaces);
    typed.views.extend(public.views);
    typed.api_routes = public.api_routes;
    typed.permissions.push("storefront.slot".into());
    if b.public_agent_read {
        typed
            .intelligence
            .as_mut()
            .ok_or("Missing tools")?
            .tools
            .push("list_entries".into());
    }
    let facts = contract
        .get_mut("tools")
        .and_then(Value::as_object_mut)
        .ok_or("Missing tool contract")?;
    facts.extend(
        tools
            .get("tools")
            .and_then(Value::as_object)
            .ok_or("Missing buyer contract")?
            .clone(),
    );
    typed.lifecycles = policies(&b)?;
    if !typed.lifecycles.is_empty() {
        typed.permissions.push("commerce.lifecycle".into());
    }
    let manifest = json!(typed);
    let checks = verify(&typed, &b)?;
    let release = Release {
        offers: offers(&b, scale)?,
        append_offers: b.append_offers,
        locale: b.locale,
        currency: b.currency,
        shop_wide_reviews: typed.lifecycles.iter().map(|r| r.object.clone()).collect(),
        private_agent_reads: agent,
        public_agent_read: b.public_agent_read,
        gaps: b.gaps,
        lifecycle_checks: checks,
    };
    let lock = json!({"compiler":1,"source":digest(source),"manifest":digest(&manifest),"contract":digest(&contract),"manifestDigest":canonical_digest(&typed),"examples":checks,"business":digest(&json!(release))});
    Ok(BusinessPackage {
        manifest,
        contract,
        lock,
        release,
    })
}
