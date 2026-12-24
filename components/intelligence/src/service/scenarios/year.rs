//! A variant of a business run through a year of virtual time in a private sandbox: what can be played, the run itself, the evidence behind every figure, the comparison of two variants and the clock of the sandbox.
use super::super::agent_runs::{enqueue, operate};
use super::{admit, catalogue};
use crate::domain::year::evidence::Booking;
use crate::domain::year::figures::{Counted, Figure, Name, OfPart, Way, by_part, figures};
use crate::domain::year::shares::Shares;
use crate::domain::year::sheet::{Assumption, Sheet, Topic};
use crate::ports::AgentHost;
use crate::store::product_reads::{ScenarioRun, scenario_runs};
use crate::store::{agent_runs, simulated_year as store};
use chrono::DateTime;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::{channel as channel_id, header};
use veyndo_core::store::environments;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, economic_time};
use veyndo_identity::allowed;
use veyndo_runtime::tenant_scope::{Scope, scoped};
mod hands;
mod plan;
mod run;
use plan::{KIND, Plan, Wish};
pub use run::execute;

/// How many bookings one answer shows.
const PAGE: usize = 50;

/// The operations of a simulated year.
pub const CAPABILITIES: &[(&str, &str)] = &[
    (
        "merchant.scenario.year",
        "Run the offer of a private sandbox through a year of virtual time with simulated customers who follow an assumption sheet",
    ),
    (
        "merchant.scenario.year.plan",
        "Read which offers of a private sandbox can be run through a year, the example assumptions, the sandbox clock and the years of its sibling sandboxes",
    ),
    (
        "merchant.scenario.year.evidence",
        "Read the figures of a simulated year and the bookings, refusals, obligations and bills one of them was counted from",
    ),
    (
        "merchant.scenario.year.compare",
        "Compare the years of two private sandboxes of the same shop: variant, assumptions and every figure",
    ),
    (
        "merchant.scenario.clock.set",
        "Set the clock of a private sandbox to a later time and do what has become due by then",
    ),
];

/// The input schema of an operation of this module.
pub fn schema(name: &str) -> Option<Value> {
    let id = json!({"type":"string","minLength":1,"maxLength":40});
    let shop = json!({"type":"string","minLength":1,"maxLength":64});
    Some(match name {
        "merchant.scenario.year" => plan::schema(),
        "merchant.scenario.year.plan" => {
            json!({"type":"object","properties":{},"additionalProperties":false})
        }
        "merchant.scenario.year.evidence" => {
            json!({"type":"object","required":["id"],"additionalProperties":false,"properties":{"id":id,
                "figure":{"type":"string","minLength":1,"maxLength":40},"after":{"type":"integer","minimum":0},
                "part":{"type":"string","minLength":1,"maxLength":200,"description":"Count the figure for this part of the offer alone: one a buyer can choose, or one that comes later"}}})
        }
        "merchant.scenario.year.compare" => {
            json!({"type":"object","required":["id","otherShop","otherId"],"additionalProperties":false,"properties":{"id":id,"otherShop":shop,"otherId":id}})
        }
        "merchant.scenario.clock.set" => {
            json!({"type":"object","required":["at"],"additionalProperties":false,"properties":{
                "at":{"type":"integer","minimum":1_577_836_800,"maximum":4_102_444_799_i64,"description":"Seconds since 1970"}}})
        }
        _ => return None,
    })
}

/// The input of the operations that read or set something, already checked against its schema.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Asked {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    figure: Option<String>,
    #[serde(deserialize_with = "lenient")]
    part: Option<String>,
    #[serde(deserialize_with = "lenient")]
    after: i32,
    #[serde(deserialize_with = "lenient")]
    other_shop: String,
    #[serde(deserialize_with = "lenient")]
    other_id: String,
    #[serde(deserialize_with = "lenient")]
    at: i64,
}

/// Runs an operation of this module in an admitted sandbox.
pub async fn invoke<H: AgentHost>(
    host: &H,
    h: &RequestContext,
    t: &str,
    name: &str,
    v: &Value,
) -> Result<Value> {
    let asked: Asked = view(v);
    match name {
        "merchant.scenario.year" => create(host, h, t, v).await,
        "merchant.scenario.year.plan" => offered(host, h, t).await,
        "merchant.scenario.year.evidence" => evidence(host, h, t, &asked).await,
        "merchant.scenario.year.compare" => compare(host, h, t, &asked).await,
        _ => set_clock(host, h, t, asked.at).await,
    }
}

/// Whether a stored run request is a year.
pub fn plays(request: &Value) -> bool {
    super::business::kind(request).as_deref() == Some(KIND)
}

fn actor(h: &RequestContext) -> Result<&str> {
    header(h, "x-rac-user").ok_or(bad("Scenario actor required"))
}

/// Queues a year. No model takes part, so it costs no AI budget.
async fn create<H: AgentHost>(host: &H, h: &RequestContext, t: &str, v: &Value) -> Result<Value> {
    let a = host.models().core;
    let wish = Wish::deserialize(v).map_err(|_| bad("Invalid simulation request"))?;
    for role in run::ROLES {
        let rights = role.rights().unwrap_or_default();
        if let Some(right) = rights.iter().find(|right| !allowed(h, right)) {
            return Err(Error(
                StatusCode::FORBIDDEN,
                format!(
                    "The role {} needs the right {right}, which you do not hold",
                    role.name()
                ),
            ));
        }
    }
    let input = host.digest(v);
    let group = &wish.request_id;
    let known = scenario_runs(
        &a.db,
        t,
        actor(h)?,
        Some(group),
        h.principal.agent_key.as_deref(),
    );
    if let Some(row) = known.await?.first() {
        // The same request again is the same run, however far it is by now.
        if Plan::saved(&row.run_request).is_ok_and(|plan| plan.input_digest == input) {
            let run = operate(a, h, "merchant.run.status", &json!({"id":row.id})).await?;
            return Ok(json!({"id":group,"runs":[run],"private":true,"synthetic":true}));
        }
        return Err(conflict(
            "Agent request ID was already used with different input",
        ));
    }
    if store::unfinished(&a.db, t).await? {
        return Err(conflict(
            "A year of this sandbox is not over; finish or stop it first",
        ));
    }
    let playable = host.playable(t).await?;
    let mut offer = playable
        .offers
        .into_iter()
        .find(|offer| offer.offer == wish.offer)
        .ok_or(conflict("This offer cannot be run through a year"))?;
    let (calendar, assumptions, shares) = wish.admitted(&offer)?;
    let earliest = earliest(a, t, offer.booked_until.take()).await?;
    if calendar.start < earliest {
        return Err(Error(
            StatusCode::CONFLICT,
            format!(
                "The first day has to be {} or later: the clock and the bookings of the sandbox reach until then",
                date(earliest)
            ),
        ));
    }
    let settings = catalogue::settings(a, h, t).await?;
    let currency = settings.currencies.selected("")?;
    let locale = settings
        .locales
        .iter()
        .find(|locale| **locale == settings.main_locale)
        .or_else(|| settings.locales.first())
        .ok_or(bad("Enable a channel language before simulating a year"))?;
    let plan = Plan {
        kind: KIND.into(),
        group: group.clone(),
        title: wish.title.clone(),
        offer,
        calendar,
        seed: wish.seed,
        assumptions,
        shares,
        channel: channel_id(h).into(),
        locale: locale.clone(),
        currency: currency.code.clone(),
        scale: currency.scale,
        input_digest: input,
        members: 1,
    };
    let instruction = format!("Run {} through {} days", plan.offer.model, wish.days);
    let request = json!({"instruction":instruction,"requestId":format!("{group}-0"),"locale":locale,"channel":plan.channel,"scenario":plan});
    let run = enqueue(a, h, request, None).await?;
    Ok(json!({"id":group,"runs":[run],"private":true,"synthetic":true}))
}

/// The first midnight at which nothing of the time before is under way: not before the clock of the sandbox, and not
/// before the last booking of the offer is over.
async fn earliest(a: &State, t: &str, booked_until: Option<i64>) -> Result<i64> {
    let now = economic_time::seconds(&a.db, t).await?;
    let free = booked_until.unwrap_or(now).max(now);
    Ok(free.div_euclid(86_400) * 86_400 + if free % 86_400 == 0 { 0 } else { 86_400 })
}

fn date(at: i64) -> String {
    DateTime::from_timestamp(at, 0)
        .unwrap_or_default()
        .format("%Y-%m-%d")
        .to_string()
}

/// What a year can be played with, what a sheet starts with, and the years it can be compared with.
async fn offered<H: AgentHost>(host: &H, h: &RequestContext, t: &str) -> Result<Value> {
    let a = host.models().core;
    let playable = host.playable(t).await?;
    let mut offers = Vec::new();
    for offer in playable.offers {
        let from = earliest(a, t, offer.booked_until).await?;
        let asked: Vec<Assumption> = plan::asked(&offer)
            .into_iter()
            .map(Assumption::example)
            .collect();
        let shares = Shares::example(&plan::choices(&offer));
        offers
            .push(json!({"offer":offer,"earliest":date(from),"assumptions":asked,"shares":shares}));
    }
    let others: Vec<Value> = playable
        .others
        .into_iter()
        .map(|(model, reason)| json!({"model":model,"reason":reason}))
        .collect();
    let bounds: Vec<Value> = Topic::ALL
        .into_iter()
        .map(|topic| {
            let (least, most) = topic.bounds();
            json!({"name":topic.name(),"min":least,"max":most})
        })
        .collect();
    let clock = economic_time::clock(&a.db, t)
        .await?
        .map(|at| at.timestamp());
    Ok(
        json!({"clock":clock,"offers":offers,"others":others,"assumptions":Sheet::example(),"bounds":bounds,
        "days":crate::domain::year::plan::MOST_DAYS,"bookings":crate::domain::year::plan::MOST_ARRIVALS,"years":years(host, h, t).await?}),
    )
}

/// The private sandboxes of the same live shop, this one first.
async fn siblings(a: &State, t: &str) -> Result<Vec<environments::PrivateEnvironment>> {
    // Every sandbox is a shop of its own; only a privileged read sees which ones belong together.
    let mut tx = a.db.begin_privileged().await?;
    let live = environments::live_parent(&mut tx, t)
        .await?
        .ok_or(conflict(
            "Open a private sandbox before simulating customers",
        ))?;
    let mut shops = environments::private_environments(&mut *tx, &live).await?;
    tx.commit().await?;
    shops.sort_by_key(|shop| shop.tenant != t);
    Ok(shops)
}

/// Runs a read in a sibling sandbox. The rights of the caller come from the live shop and are the same in all of them.
async fn within<T>(
    h: &RequestContext,
    shop: &str,
    read: impl Future<Output = Result<T>>,
) -> Result<T> {
    let scope = Scope::Actor {
        tenant: shop.into(),
        actor: actor(h)?.into(),
    };
    scoped(scope, read).await
}

/// The caller's own finished years in every sandbox of the shop.
async fn years<H: AgentHost>(host: &H, h: &RequestContext, t: &str) -> Result<Vec<Value>> {
    let a = host.models().core;
    let mut years = Vec::new();
    for shop in siblings(a, t).await? {
        let runs = within(h, &shop.tenant, own(a, h, &shop.tenant, None)).await?;
        for row in runs {
            let Some(saved) = within(
                h,
                &shop.tenant,
                agent_runs::get(&a.db, &shop.tenant, &row.id),
            )
            .await?
            else {
                continue;
            };
            let Ok(report) = finished(&saved.proposal) else {
                continue;
            };
            years.push(json!({"shop":shop.tenant,"shopName":shop.name,"id":report.plan.group,"title":report.plan.title,
                "startDate":date(report.plan.calendar.start),"days":report.plan.calendar.days,"seed":report.plan.seed,
                "variantDigest":report.variant_digest,"resultDigest":report.result_digest}));
        }
    }
    Ok(years)
}

/// The caller's year runs in a sandbox, of one name or all.
async fn own(
    a: &State,
    h: &RequestContext,
    shop: &str,
    group: Option<&str>,
) -> Result<Vec<ScenarioRun>> {
    let agent = h.principal.agent_key.as_deref();
    let rows = scenario_runs(&a.db, shop, actor(h)?, group, agent).await?;
    Ok(rows
        .into_iter()
        .filter(|row| plays(&row.run_request))
        .collect())
}

/// A finished year as its run reported it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    #[serde(flatten)]
    plan: Plan,
    variant_digest: String,
    result_digest: String,
}

/// The proposal of a finished run.
#[derive(Deserialize)]
struct Published {
    scenario: Report,
}

fn finished(proposal: &Value) -> Result<Report> {
    Published::deserialize(proposal)
        .map(|published| published.scenario)
        .map_err(|_| conflict("This year is not over yet"))
}

/// The recorded bookings of a run in a sandbox.
async fn recorded(a: &State, shop: &str, id: &str) -> Result<Vec<Booking>> {
    store::bookings(&a.db, shop, id)
        .await?
        .into_iter()
        .map(|row| serde_json::from_value(row.record))
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| bad("Invalid simulation journal"))
}

fn missing() -> Error {
    Error(StatusCode::NOT_FOUND, "Scenario not found".into())
}

/// The figures of a year and the bookings behind one of them. A year that was stopped shows what it recorded.
async fn evidence<H: AgentHost>(
    host: &H,
    h: &RequestContext,
    t: &str,
    asked: &Asked,
) -> Result<Value> {
    let a = host.models().core;
    let row = own(a, h, t, Some(&asked.id)).await?;
    let row = row.first().ok_or_else(missing)?;
    let plan = Plan::saved(&row.run_request)?;
    let bookings = recorded(a, t, &row.id).await?;
    let counted = match asked.part.as_deref() {
        None => figures(plan.calendar, plan.offer.capacity(), &bookings),
        Some(part) => {
            let mut parts = by_part(&plan.offer, plan.calendar, &bookings).into_iter();
            let part = parts.find(|one| one.part == part);
            part.ok_or(bad("The offer has no such part to count"))?
                .figures
        }
    };
    let behind = match asked.figure.as_deref() {
        None => None,
        Some(name) => Some(
            counted
                .into_iter()
                .find(|figure| json!(figure.name) == name)
                .ok_or(bad("Unknown figure"))?,
        ),
    };
    let chosen: Vec<&Booking> = bookings
        .iter()
        .filter(|booking| {
            let number = &booking.arrival.number;
            behind
                .as_ref()
                .is_none_or(|figure| figure.bookings.contains(number))
        })
        .collect();
    let page: Vec<&Booking> = chosen
        .iter()
        .copied()
        .filter(|booking| booking.arrival.number > asked.after)
        .take(PAGE + 1)
        .collect();
    let next = (page.len() > PAGE).then(|| page[PAGE - 1].arrival.number);
    Ok(
        json!({"id":asked.id,"figures":run::shown(&plan, &bookings),"parts":run::shown_by_part(&plan, &bookings),
        "part":asked.part,"figure":behind.as_ref().map(|figure| figure.name),
        "total":chosen.len(),"bookings":page.iter().take(PAGE).collect::<Vec<_>>(),"next":next,"currency":plan.currency,"scale":plan.scale}),
    )
}

/// Two finished years side by side. What the variants are made of, what the people assumed and what the shops did are
/// three different things and stay apart.
async fn compare<H: AgentHost>(
    host: &H,
    h: &RequestContext,
    t: &str,
    asked: &Asked,
) -> Result<Value> {
    let a = host.models().core;
    let known = siblings(a, t).await?;
    if !known.iter().any(|shop| shop.tenant == asked.other_shop) {
        return Err(missing());
    }
    let (left, before) = within(h, t, year_of(a, h, t, &asked.id)).await?;
    let (right, after) = within(
        h,
        &asked.other_shop,
        year_of(a, h, &asked.other_shop, &asked.other_id),
    )
    .await?;
    let counted = |report: &Report, bookings: &[Booking]| {
        let capacity = report.plan.offer.capacity();
        figures(report.plan.calendar, capacity, bookings)
    };
    let figures: Vec<Value> = counted(&left, &before)
        .iter()
        .zip(&counted(&right, &after))
        .map(|(one, other): (&Figure, &Figure)| {
            json!({"name":one.name,"unit":one.unit,"left":one.value,"right":other.value,"difference":other.value - one.value})
        })
        .collect();
    let parts = beside(
        &by_part(&left.plan.offer, left.plan.calendar, &before),
        &by_part(&right.plan.offer, right.plan.calendar, &after),
    );
    let shares: Vec<Value> = left
        .plan
        .shares
        .changed(&right.plan.shares)
        .into_iter()
        .map(|(part, one, other)| json!({"part":part,"left":one,"right":other}))
        .collect();
    let same_people = left.plan.same_people(&right.plan);
    // The digest covers what a shop is set up as. How much it has of its goods is no part of that.
    let same_variant = left.variant_digest == right.variant_digest
        && left.plan.offer.stock() == right.plan.offer.stock();
    // Only bookings of the same people can be laid side by side.
    let changed = same_people.then(|| {
        let other =
            |booking: &(&Booking, &Booking)| booking.0.comparable() != booking.1.comparable();
        before
            .iter()
            .zip(&after)
            .filter(other)
            .map(|(one, _)| one.arrival.number)
            .collect::<Vec<_>>()
    });
    let assumptions: Vec<Value> = left
        .plan
        .assumptions
        .changed(&right.plan.assumptions)
        .into_iter()
        .map(|(topic, one, other)| json!({"name":topic,"unit":topic.unit(),"left":one,"right":other}))
        .collect();
    let side = |shop: &str, report: &Report| {
        let name = known.iter().find(|known| known.tenant == shop);
        json!({"shop":shop,"shopName":name.map(|known| known.name.as_str()),"id":report.plan.group,"title":report.plan.title,
            "offer":report.plan.offer,"startDate":date(report.plan.calendar.start),"days":report.plan.calendar.days,"seed":report.plan.seed,
            "currency":report.plan.currency,"scale":report.plan.scale,"variantDigest":report.variant_digest,"resultDigest":report.result_digest})
    };
    Ok(
        json!({"left":side(t, &left),"right":side(&asked.other_shop, &right),"sameVariant":same_variant,
        "samePeople":same_people,"sameResult":left.result_digest == right.result_digest,"assumptions":assumptions,"shares":shares,"figures":figures,"parts":parts,
        "changedBookings":changed}),
    )
}

/// What two years counted for each part, side by side. A part only one of the offers has stands without the other side.
fn beside(left: &[OfPart], right: &[OfPart]) -> Vec<Value> {
    type Counts = Vec<(Name, Counted, i64)>;
    let of = |side: &[OfPart], (part, way): (&str, Way)| -> Option<Counts> {
        let found = side.iter().find(|one| one.part == part && one.way == way)?;
        let count = |figure: &Figure| (figure.name, figure.unit, figure.value);
        Some(found.figures.iter().map(count).collect())
    };
    let mut names: Vec<(&str, Way)> = Vec::new();
    for one in left.iter().chain(right) {
        let name = (one.part.as_str(), one.way);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let row = |name: (&str, Way)| {
        let (one, other) = (of(left, name), of(right, name));
        let every = one.as_ref().or(other.as_ref()).cloned().unwrap_or_default();
        let value = |side: &Option<Counts>, wanted: Name| {
            let found = side.iter().flatten().find(|(name, _, _)| *name == wanted);
            found.map(|(_, _, value)| *value)
        };
        let figures: Vec<Value> = every
            .into_iter()
            .map(|(name, unit, _)| {
                let (one, other) = (value(&one, name), value(&other, name));
                let difference = one.zip(other).map(|(one, other)| other - one);
                json!({"name":name,"unit":unit,"left":one,"right":other,"difference":difference})
            })
            .collect();
        json!({"part":name.0,"way":name.1,"figures":figures})
    };
    names.into_iter().map(row).collect()
}

async fn year_of(
    a: &State,
    h: &RequestContext,
    shop: &str,
    id: &str,
) -> Result<(Report, Vec<Booking>)> {
    let row = own(a, h, shop, Some(id)).await?;
    let row = row.first().ok_or_else(missing)?;
    let saved = agent_runs::get(&a.db, shop, &row.id)
        .await?
        .ok_or_else(missing)?;
    Ok((
        finished(&saved.proposal)?,
        recorded(a, shop, &row.id).await?,
    ))
}

/// Sets the clock of the sandbox forward and lets the shop do what has become due. A year that runs sets the clock itself.
async fn set_clock<H: AgentHost>(host: &H, h: &RequestContext, t: &str, at: i64) -> Result<Value> {
    let a = host.models().core;
    admit(a, h).await?;
    if store::unfinished(&a.db, t).await? {
        return Err(conflict(
            "A year of this sandbox is not over; finish or stop it first",
        ));
    }
    let to = DateTime::from_timestamp(at, 0).ok_or(bad("Invalid time"))?;
    let now = economic_time::now(&a.db, t).await?;
    if to < now {
        return Err(conflict("The clock of a sandbox only goes forward"));
    }
    let mut tx = a.db.begin().await?;
    economic_time::set(&mut tx, t, to).await?;
    tx.commit().await?;
    let steps = host.catch_up(t).await?;
    Ok(json!({"clock":at,"steps":steps}))
}
