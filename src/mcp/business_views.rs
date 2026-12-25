//! Kit part payloads of the business-model and kernel tools: offers, windows, rights, usage and the steps of an offer.
//!
//! Each payload holds only what the tool's own answer states (a meter reading also names the period and unit of its
//! accepted request). A price, a free count or a charge the answer leaves out is left out here as well, and an answer
//! without anything to show has no payload. The parts live in `frontend/src/kit/storefront`.
use super::business_parts::{
    Action, Charge, Flow, Free, Meter, Offer, OfferLine, Part, Payload, Price, Promise, Right,
    Rights, Slot, Slots, Stage, Step, Total, Window,
};
use super::record_views::kept;
use super::storefront_views::offer_link;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_kernel::eis::normalize_eis_verb_name;
use veyndo_pricing::money::{Currency, Money};
use veyndo_pricing::types::currency::scale;

/// The most lines, windows, rights and items the parts accept.
const LINES: usize = 20;
const SLOTS: usize = 24;
const RIGHTS: usize = 50;
const ITEMS: usize = 24;

/// What the answer of a tool shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Model,
    Steps,
    Records,
    Window,
    Right,
    Reading,
    RatedPeriod,
    Offers,
    Quote,
    Agreement,
    Hold,
    Bill,
}

/// The view of a tool; the kernel verbs have the same one under both of their names.
fn shows(name: &str) -> Option<Shows> {
    Some(match name {
        "commerce.models.compile" => Shows::Model,
        "commerce.tasks.plan" => Shows::Steps,
        "commerce.records.list" => Shows::Records,
        "commerce.capacity.reserve" => Shows::Window,
        "commerce.entitlements.grant" | "commerce.entitlements.transition" => Shows::Right,
        "commerce.metering.record" => Shows::Reading,
        "commerce.metering.rate" => Shows::RatedPeriod,
        // A valuation port prices an offer, as `request_quote` does.
        port if port.starts_with("eis.port.") => Shows::Quote,
        verb if verb.starts_with("eis.") || verb.starts_with("commerce.eis.") => {
            match normalize_eis_verb_name(verb)? {
                "discover_offers" => Shows::Offers,
                "request_quote" => Shows::Quote,
                "commit_agreement" => Shows::Agreement,
                "reserve_allocation" => Shows::Hold,
                "close_billing_period" => Shows::Bill,
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Whether a kit part shows the results of this tool.
pub(super) fn shown(name: &str) -> bool {
    shows(name).is_some()
}

/// Who asks: the language of the request, if it names one, and the shop with its public origin.
pub(super) struct Reader<'a> {
    pub locale: Option<&'a str>,
    pub shop: &'a str,
    pub origin: Option<&'a str>,
}

pub(super) fn text(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

/// An amount in the units of its currency; none for a currency nobody knows.
pub(super) fn amount(minor: i64, currency: &str, digits: Option<u8>) -> Option<f64> {
    let currency = Currency::new(currency, digits.or_else(|| scale(currency))?).ok()?;
    Money::new(minor, currency).decimal().parse().ok()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Line {
    line_id: String,
    commitment: String,
    charge: String,
    #[serde(deserialize_with = "lenient")]
    resource_key: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Commitments {
    #[serde(deserialize_with = "lenient_list")]
    commitments: Vec<Line>,
}

/// The lines of a model; what a line costs is decided by its product, which no model answer names a price for.
fn model_lines(lines: &[Line]) -> Vec<OfferLine> {
    lines
        .iter()
        .filter(|line| !line.line_id.is_empty())
        .take(LINES)
        .map(|line| OfferLine {
            id: text(&line.line_id, 200),
            label: text(line.resource_key.as_deref().unwrap_or(&line.line_id), 300),
            promise: Some(Promise {
                commitment: line.commitment.clone(),
                charge: line.charge.clone(),
            }),
            price: None,
        })
        .collect()
}

fn bundle(id: &str, lines: Vec<OfferLine>) -> Option<Offer> {
    (!id.is_empty() && !lines.is_empty()).then(|| Offer {
        bundle_id: text(id, 200),
        title: text(id, 300),
        description: None,
        lines,
        stage: None,
        valid_until: None,
        total: None,
    })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Compiled {
    root_id: String,
    #[serde(deserialize_with = "lenient")]
    offer_name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    offer_plan: Plan,
    /// The parameters of a published model per scope; its own are under the empty name.
    #[serde(deserialize_with = "lenient")]
    parameter_bindings: BTreeMap<String, Commitments>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Plan {
    #[serde(deserialize_with = "lenient_list")]
    lines: Vec<Line>,
}

fn model(answer: &Value) -> Option<Offer> {
    let compiled: Compiled = view(answer);
    let published = compiled.parameter_bindings.get("");
    let lines = match published {
        Some(own) if compiled.offer_plan.lines.is_empty() => &own.commitments,
        _ => &compiled.offer_plan.lines,
    };
    let shown = bundle(&compiled.root_id, model_lines(lines))?;
    Some(Offer {
        title: (compiled.offer_name.as_deref())
            .map_or_else(|| shown.title.clone(), |name| text(name, 300)),
        ..shown
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Receipt<T: Default + serde::de::DeserializeOwned> {
    #[serde(deserialize_with = "lenient")]
    result: T,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Offers {
    #[serde(deserialize_with = "lenient_list")]
    offers: Vec<Published>,
    offer_names: OfferNames,
}
/// What the shop calls the offers of an answer, by their ID, in the language of the request.
type OfferNames = BTreeMap<String, OfferName>;
#[derive(Deserialize, Default)]
#[serde(default)]
struct OfferName {
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    description: Option<String>,
}

/// The offer under the name the shop gave it, with its description; without a name it goes by the ID of its model.
fn titled(offer: Offer, names: &OfferNames, id: &str) -> Offer {
    let Some(texts) = names.get(id) else {
        return offer;
    };
    let described = texts.description.as_deref();
    Offer {
        title: (texts.name.as_deref()).map_or(offer.title, |name| text(name, 300)),
        description: (described.filter(|said| !said.is_empty())).map(|said| text(said, 4000)),
        ..offer
    }
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Published {
    #[serde(deserialize_with = "lenient")]
    offer: StoredOffer,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct StoredOffer {
    id: String,
    active: bool,
    model_lock_id: String,
    #[serde(deserialize_with = "lenient")]
    parameters: Commitments,
}

/// The model of an offer, quote or lock name such as `offer:rental@1.0.0`.
fn model_id(name: &str) -> &str {
    let name = name.strip_prefix("offer:").unwrap_or(name);
    name.split_once('@').map_or(name, |(id, _)| id)
}

fn offers(answer: &Value) -> Vec<Offer> {
    let found: Receipt<Offers> = view(answer);
    found
        .result
        .offers
        .iter()
        .map(|published| &published.offer)
        .filter(|offer| offer.active)
        .filter_map(|offer| {
            bundle(
                model_id(&offer.model_lock_id),
                model_lines(&offer.parameters.commitments),
            )
            .map(|shown| titled(shown, &found.result.offer_names, &offer.id))
        })
        .take(ITEMS)
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Quoted {
    #[serde(deserialize_with = "lenient")]
    quote: Quote,
    offer_names: OfferNames,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Quote {
    offer_id: String,
    currency: String,
    #[serde(deserialize_with = "lenient")]
    expires_at_epoch_secs: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    valuation_output: Valuation,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Valuation {
    accepted: bool,
    #[serde(deserialize_with = "lenient_list")]
    lines: Vec<PricedLine>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PricedLine {
    line_id: String,
    quantity: i64,
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<i64>,
}

/// A priced position; more than one piece names its number.
fn position(
    key: &str,
    quantity: i64,
    total: Option<i64>,
    currency: &str,
    digits: Option<u8>,
) -> OfferLine {
    let name = model_id(key);
    let label = if quantity > 1 {
        format!("{quantity} × {name}")
    } else {
        name.to_string()
    };
    OfferLine {
        id: text(key, 200),
        label: text(&label, 300),
        promise: None,
        price: total
            .and_then(|minor| amount(minor, currency, digits))
            .map(|price| Price {
                price,
                currency: currency.to_string(),
            }),
    }
}

fn quote(answer: &Value) -> Option<Offer> {
    let quoted: Receipt<Quoted> = view(answer);
    let quote = &quoted.result.quote;
    if !quote.valuation_output.accepted {
        return None;
    }
    let lines = quote
        .valuation_output
        .lines
        .iter()
        .filter(|line| !line.line_id.is_empty())
        .take(LINES)
        .map(|line| {
            position(
                &line.line_id,
                line.quantity,
                line.total_minor,
                &quote.currency,
                None,
            )
        })
        .collect();
    Some(Offer {
        stage: Some(Stage::Quote),
        valid_until: quote.expires_at_epoch_secs.filter(|until| *until > 0),
        total: quote
            .total_minor
            .and_then(|minor| amount(minor, &quote.currency, None))
            .map(|total_price| Total {
                total_price,
                currency: quote.currency.clone(),
            }),
        ..titled(
            bundle(model_id(&quote.offer_id), lines)?,
            &quoted.result.offer_names,
            &quote.offer_id,
        )
    })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Agreed {
    offer_names: OfferNames,
    #[serde(deserialize_with = "lenient")]
    agreement: AgreementHead,
    #[serde(deserialize_with = "lenient")]
    agreed: AgreedTerms,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AgreementHead {
    offer_id: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct AgreedTerms {
    #[serde(deserialize_with = "lenient_list")]
    terms: Vec<TermsVersion>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct TermsVersion {
    #[serde(deserialize_with = "lenient")]
    terms: Terms,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Terms {
    #[serde(deserialize_with = "lenient")]
    currency: TermsCurrency,
    #[serde(deserialize_with = "lenient_list")]
    positions: Vec<Position>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct TermsCurrency {
    code: String,
    #[serde(deserialize_with = "lenient")]
    minor_digits: Option<u8>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Position {
    key: String,
    #[serde(deserialize_with = "lenient")]
    amount: PositionAmount,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PositionAmount {
    quantity: i64,
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<i64>,
}

fn agreement(answer: &Value) -> Option<Offer> {
    let agreed: Receipt<Agreed> = view(answer);
    // The newest terms are the ones that hold.
    let terms = agreed.result.agreed.terms.last().map(|t| &t.terms)?;
    let lines = terms
        .positions
        .iter()
        .filter(|position| !position.key.is_empty())
        .take(LINES)
        .map(|p| {
            position(
                &p.key,
                p.amount.quantity,
                p.amount.total_minor,
                &terms.currency.code,
                terms.currency.minor_digits,
            )
        })
        .collect();
    Some(Offer {
        stage: Some(Stage::Agreement),
        ..titled(
            bundle(model_id(&agreed.result.agreement.offer_id), lines)?,
            &agreed.result.offer_names,
            &agreed.result.agreement.offer_id,
        )
    })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Booking {
    id: String,
    resource_key: String,
    state: String,
    starts_at: i64,
    ends_at: i64,
    quantity: i64,
}

/// The booked windows of each resource.
fn windows(rows: &[Booking], selected: bool) -> Vec<Slots> {
    let mut by_resource: BTreeMap<&str, Vec<Slot>> = BTreeMap::new();
    for row in rows {
        // A released window belongs to nobody any more.
        if row.id.is_empty() || row.resource_key.is_empty() || row.state == "released" {
            continue;
        }
        by_resource
            .entry(&row.resource_key)
            .or_default()
            .push(Slot {
                id: text(&row.id, 200),
                window: Some(Window {
                    starts_at: row.starts_at,
                    ends_at: row.ends_at,
                    held: row.quantity,
                }),
                free: None,
                selected,
            });
    }
    by_resource
        .iter()
        .flat_map(|(resource, slots)| {
            slots.chunks(SLOTS).map(|slots| Slots {
                resource_key: text(resource, 200),
                title: text(resource, 300),
                slots: slots.to_vec(),
            })
        })
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Held {
    #[serde(deserialize_with = "lenient")]
    allocation: Allocation,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Allocation {
    id: String,
    pool_id: String,
    state: String,
    quantity: i64,
    #[serde(deserialize_with = "lenient")]
    window: Option<EpochWindow>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EpochWindow {
    start_epoch_secs: i64,
    end_epoch_secs: i64,
}

/// A held allocation; one without a window has no time to show.
fn hold(answer: &Value) -> Vec<Slots> {
    let held: Receipt<Held> = view(answer);
    let allocation = held.result.allocation;
    let Some(window) = allocation.window else {
        return Vec::new();
    };
    windows(
        &[Booking {
            id: allocation.id,
            resource_key: allocation
                .pool_id
                .strip_prefix("pool:")
                .unwrap_or(&allocation.pool_id)
                .to_string(),
            state: allocation.state,
            starts_at: window.start_epoch_secs,
            ends_at: window.end_epoch_secs,
            quantity: allocation.quantity,
        }],
        true,
    )
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Pool {
    resource_key: String,
    total_capacity: i64,
    taken: i64,
}

/// What is free of a pool at this moment, as the list counts it; so the slot names no window.
fn pool(pool: &Pool) -> Option<Slots> {
    let total = pool.total_capacity;
    (!pool.resource_key.is_empty() && total > 0).then(|| Slots {
        resource_key: text(&pool.resource_key, 200),
        title: text(&pool.resource_key, 300),
        slots: vec![Slot {
            id: text(&pool.resource_key, 200),
            free: Some(Free {
                remaining: (total - pool.taken).max(0),
                total,
            }),
            ..Slot::default()
        }],
    })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Grant {
    id: String,
    subject_id: String,
    holder_id: String,
    title: Option<String>,
    holder_name: Option<String>,
    state: String,
    used_count: i64,
    #[serde(deserialize_with = "lenient")]
    max_uses: Option<i64>,
}

/// The rights of each holder, under the names people know where the list has them.
fn rights(rows: &[Grant]) -> Vec<Rights> {
    let mut by_holder: BTreeMap<(&str, &str), Vec<Right>> = BTreeMap::new();
    for row in rows {
        if row.id.is_empty() || row.subject_id.is_empty() || row.holder_id.is_empty() {
            continue;
        }
        let holder = row.holder_name.as_deref().unwrap_or(&row.holder_id);
        let one = by_holder.entry((&row.holder_id, holder)).or_default();
        one.push(Right {
            id: text(&row.id, 200),
            subject_label: text(row.title.as_deref().unwrap_or(&row.subject_id), 300),
            state: row.state.clone(),
            used_count: row.used_count,
            max_uses: row.max_uses,
        });
    }
    by_holder
        .iter()
        .flat_map(|((_, holder), rights)| {
            rights.chunks(RIGHTS).map(|rights| Rights {
                holder_label: text(holder, 200),
                entitlements: rights.to_vec(),
            })
        })
        .collect()
}

/// A period of a meter; without a name, a period or a unit there is nothing to read.
fn meter(
    (title, period, unit): (&str, &str, &str),
    consumed: i64,
    included: Option<i64>,
    charge: Option<(i64, &str)>,
) -> Option<Meter> {
    let named = !title.is_empty() && !period.is_empty() && !unit.is_empty();
    named.then(|| Meter {
        title: text(title, 300),
        period_key: text(period, 60),
        unit: text(unit, 40),
        consumed,
        included,
        charge: charge.and_then(|(minor, currency)| {
            Some(Charge {
                rated_charge: amount(minor, currency, None)?,
                currency: currency.to_string(),
            })
        }),
    })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RecordedReading {
    subscription_id: String,
    period_total_units: i64,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReadingRequest {
    period_key: String,
    meter_unit: String,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Rated {
    subscription_id: String,
    period_key: String,
    currency: String,
    #[serde(deserialize_with = "lenient")]
    rated: RatedLine,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RatedLine {
    key: String,
    unit: String,
    units: i64,
    #[serde(deserialize_with = "lenient")]
    included_units: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<i64>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Closed {
    period_key: String,
    #[serde(deserialize_with = "lenient")]
    bill: Bill,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Bill {
    currency: String,
    #[serde(deserialize_with = "lenient_list")]
    rated: Vec<RatedLine>,
}

fn rated(title: &str, period: &str, currency: &str, line: &RatedLine) -> Option<Meter> {
    let charge = line.total_minor.map(|minor| (minor, currency));
    meter(
        (title, period, &line.unit),
        line.units,
        line.included_units,
        charge,
    )
}

fn bill(answer: &Value) -> Vec<Meter> {
    let closed: Receipt<Closed> = view(answer);
    let Closed { period_key, bill } = closed.result;
    bill.rated
        .iter()
        .filter_map(|line| rated(&line.key, &period_key, &bill.currency, line))
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Period {
    subscription_id: String,
    period_key: String,
    total_units: i64,
    #[serde(deserialize_with = "lenient")]
    meter_unit: Option<String>,
    #[serde(deserialize_with = "lenient")]
    included_units: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
}

fn period(row: &Period) -> Option<Meter> {
    let unit = row.meter_unit.as_deref()?;
    meter(
        (&row.subscription_id, &row.period_key, unit),
        row.total_units,
        row.included_units,
        row.total_minor.zip(row.currency.as_deref()),
    )
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Records {
    kind: String,
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<Value>,
    #[serde(deserialize_with = "lenient_list")]
    withheld: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    next_cursor: Option<String>,
    #[serde(deserialize_with = "lenient")]
    order_numbers: BTreeMap<String, Option<String>>,
}

fn typed<T: Default + serde::de::DeserializeOwned>(elements: &[Value]) -> Vec<T> {
    elements.iter().map(view).collect()
}

/// The parts of a list, at most as many as the view shows.
fn parts<T>(found: impl IntoIterator<Item = T>, part: fn(T) -> Part) -> Vec<Part> {
    found.into_iter().take(ITEMS).map(part).collect()
}

/// One page of records in the part of its kind.
fn records(answer: &Value) -> Option<(&'static str, Vec<Part>)> {
    let page: Records = view(answer);
    let rows = &page.elements;
    Some(match page.kind.as_str() {
        "pools" => (
            "capacity-slot",
            parts(typed(rows).iter().filter_map(pool), Part::Slots),
        ),
        "reservations" => (
            "capacity-slot",
            parts(windows(&typed(rows), false), Part::Slots),
        ),
        "entitlements" => (
            "entitlement-list",
            parts(rights(&typed(rows)), Part::Rights),
        ),
        // An amount this member may not see would look like a period nobody has rated.
        "usage" if page.withheld.is_empty() => (
            "usage-meter",
            parts(typed(rows).iter().filter_map(period), Part::Meter),
        ),
        kind => (
            "record-list",
            vec![Part::Kept(kept(
                kind,
                &typed(rows),
                &page.order_numbers,
                page.next_cursor.is_some(),
            )?)],
        ),
    })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Steps {
    profile_id: String,
    #[serde(deserialize_with = "lenient_list")]
    tasks: Vec<Task>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Task {
    id: String,
    pattern: String,
    goal_key: String,
    #[serde(deserialize_with = "lenient")]
    locales: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(deserialize_with = "lenient_list")]
    actions: Vec<TaskAction>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct TaskAction {
    id: String,
    operation: String,
}

/// The steps of an offer; a goal without words in the reader's language leaves the name to the part.
fn steps(answer: &Value, locale: Option<&str>) -> Option<Flow> {
    let plan: Steps = view(answer);
    let language = locale.and_then(|l| l.split(['-', '_']).next());
    let tasks: Vec<_> = plan
        .tasks
        .iter()
        .filter(|task| !task.id.is_empty() && !task.pattern.is_empty())
        .take(ITEMS)
        .map(|task| Step {
            id: task.id.clone(),
            capability: task.pattern.clone(),
            goal: language
                .and_then(|language| task.locales.get(language))
                .and_then(|words| words.get(&task.goal_key))
                .map(|goal| text(goal, 300)),
            actions: task
                .actions
                .iter()
                .filter(|action| !action.id.is_empty() && !action.operation.is_empty())
                .take(ITEMS)
                .map(|action| Action {
                    id: action.id.clone(),
                    operation: action.operation.clone(),
                })
                .collect(),
        })
        .collect();
    (!plan.profile_id.is_empty() && !tasks.is_empty()).then(|| Flow {
        profile_id: text(&plan.profile_id, 200),
        tasks,
    })
}

/// The shop's own page of each offer, for its card and for its lines.
fn offer_links(offers: &[Offer], reader: &Reader) -> BTreeMap<String, String> {
    let mut links = BTreeMap::new();
    for offer in offers {
        if let Some(url) = offer_link(reader.shop, &offer.bundle_id, reader.origin) {
            for line in &offer.lines {
                links.insert(line.id.clone(), url.clone());
            }
            links.insert(offer.bundle_id.clone(), url);
        }
    }
    links
}

/// The part payload of a business tool's answer to `input`, or `None` when it has nothing to show.
pub(super) fn payload(
    name: &str,
    input: &Value,
    answer: &Value,
    reader: &Reader,
) -> Option<Payload> {
    let mut links = BTreeMap::new();
    let (part, mut items) = match shows(name)? {
        Shows::Steps => (
            "commerce-flow",
            parts(steps(answer, reader.locale), Part::Flow),
        ),
        Shows::Records => records(answer)?,
        Shows::Model => ("offer-bundle", parts(model(answer), Part::Offer)),
        Shows::Offers => {
            let found = offers(answer);
            links = offer_links(&found, reader);
            ("offer-bundle", parts(found, Part::Offer))
        }
        Shows::Quote => ("offer-bundle", parts(quote(answer), Part::Offer)),
        Shows::Agreement => ("offer-bundle", parts(agreement(answer), Part::Offer)),
        Shows::Window => (
            "capacity-slot",
            parts(windows(&[view(answer)], true), Part::Slots),
        ),
        Shows::Hold => ("capacity-slot", parts(hold(answer), Part::Slots)),
        Shows::Right => (
            "entitlement-list",
            parts(rights(&[view(answer)]), Part::Rights),
        ),
        Shows::Reading => {
            let request: ReadingRequest = view(input);
            let reading: RecordedReading = view(answer);
            let names = (
                reading.subscription_id.as_str(),
                request.period_key.as_str(),
                request.meter_unit.as_str(),
            );
            let counted = meter(names, reading.period_total_units, None, None);
            ("usage-meter", parts(counted, Part::Meter))
        }
        Shows::RatedPeriod => {
            let Rated {
                subscription_id,
                period_key,
                currency,
                rated: line,
            } = view(answer);
            let period = rated(&subscription_id, &period_key, &currency, &line);
            ("usage-meter", parts(period, Part::Meter))
        }
        Shows::Bill => ("usage-meter", parts(bill(answer), Part::Meter)),
    };
    let props = if items.len() == 1 { items.pop() } else { None };
    (props.is_some() || !items.is_empty()).then(|| Payload {
        part,
        locale: reader.locale.map(str::to_string),
        links,
        props,
        items,
    })
}

#[cfg(test)]
#[path = "business_views_tests.rs"]
mod tests;
