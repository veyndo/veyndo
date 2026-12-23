//! One simulated business from its first step to its report: whose turn it is, what the role decides, what the
//! shop answered and what changed. The run stops at its limits, and its credentials end with it.
use super::super::super::agent_runs::CURRENT;
use super::super::super::models::choice;
use super::super::super::run_journal as checkpoint;
use super::super::admit;
use super::decide::{self, Decided, Decision};
use super::desk::{Answer, Call, Desk, Problem, Shop};
use super::moves::{Change, Done, Purchase, Sessions, Turn};
use super::plan::Plan;
use crate::domain::actors::roles::{Operation, Role};
use crate::domain::actors::rules::{Choice, Draw};
use crate::domain::actors::world::{Deal, Move, Unit, World};
use crate::ports::AgentHost;
use crate::store::agent_runs::{Lease, complete_scenario, step_pending};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Instant;
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict, economic_time, hash};
use veyndo_identity::service::simulated_members as members;
use veyndo_shop::domain::geography::catalogue;
use veyndo_shop::service::read_cache::settings as shop_settings;

/// The checkpoint the run projection reads its steps from.
const STATE: &str = "scenario-state";
/// How much longer than the run a credential lasts, for the step that is under way when the time is up.
const GRACE_SECONDS: i64 = 180;

/// Why a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// Nobody has anything left to do.
    Completed,
    /// Everybody who could act chose to wait.
    Idle,
    /// The number of steps is used up.
    StepLimit,
    /// The time is used up.
    TimeLimit,
    /// The number of model calls, or the shop's AI budget, is used up.
    AiBudget,
    /// The shop let a role do something it has no right to.
    RightsBreached,
}

/// What a step led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The shop did it.
    Done,
    /// The shop refused the role an operation it has no right to, as it should.
    Refused,
    /// The shop did not do it.
    Failed,
    /// The shop let the role do something it has no right to.
    Breached,
    /// The role did nothing.
    Waited,
    /// The model answered something that was not on the list.
    Invalid,
    /// The run broke off before the answer came.
    Unknown,
}

/// What a step acted on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Input {
    /// The name in this run.
    pub target: String,
    /// An amount of money.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_minor: Option<i64>,
    /// A number of pieces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<i64>,
}

impl Input {
    fn of(choice: &Choice) -> Self {
        let counted = |unit| {
            choice
                .step
                .amount
                .filter(|range| range.unit == unit)
                .and(choice.amount)
        };
        Self {
            target: choice.step.target.clone(),
            amount_minor: counted(Unit::Minor),
            quantity: counted(Unit::Pieces),
        }
    }
}

/// One recorded step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// Its position in the run.
    pub index: usize,
    /// Who acted.
    pub role: Role,
    /// Whether the run let the role try something it has no right to.
    pub check: bool,
    /// What was done.
    pub operation: Operation,
    /// What it was done to.
    pub input: Input,
    /// How the role decided.
    pub decision: Decision,
    /// What came of it.
    pub result: Outcome,
    /// Why it did not work.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Problem>,
    /// The requests the role sent.
    pub calls: Vec<Call>,
    /// The records that changed.
    pub changes: Vec<Change>,
    /// What a reading step found.
    #[serde(skip_serializing_if = "Value::is_null", default)]
    pub found: Value,
    /// Whether the shop's answer never came and the shop was asked afterwards what it had done.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub looked_up: bool,
}

impl Step {
    /// What the role chose, as far as it is needed to look for the work.
    fn choice(&self) -> Choice {
        Choice {
            step: Move::on(self.operation, &self.input.target),
            amount: self.input.amount_minor.or(self.input.quantity),
        }
    }

    fn did(&mut self, done: Done) {
        self.result = Outcome::Done;
        self.changes.extend(done.changes);
        self.found = done.found;
    }
}

/// The durable state of a run, saved after every step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunState {
    world: World,
    sessions: Sessions,
    purchase: Purchase,
    calendar_start: i64,
    steps: Vec<Step>,
    active: Option<Step>,
    spent_ms: u64,
    ai_calls: u32,
}

impl RunState {
    /// Roles that did something the shop accepted.
    fn acted(&self, role: Role) -> bool {
        self.steps
            .iter()
            .any(|step| step.role == role && step.result == Outcome::Done)
    }

    fn checked(&self, role: Role) -> bool {
        self.steps
            .iter()
            .any(|step| step.role == role && step.check)
    }

    /// Whether the role waited since anything last changed.
    fn waits(&self, role: Role) -> bool {
        self.steps
            .iter()
            .rev()
            .take_while(|step| step.result != Outcome::Done)
            .any(|step| step.role == role && step.result == Outcome::Waited)
    }

    /// Whether the turn of the role is a check of its rights: once, as soon as it acted or has nothing else to do.
    fn checks(&self, role: Role, moves: &[Move]) -> bool {
        !self.checked(role) && (self.acted(role) || self.waits(role) || moves.is_empty())
    }

    /// Who can act: roles with something to do, and roles whose rights still have to be checked. A role is
    /// checked after it did something of its own, or when nobody has anything left to do.
    fn able(&self) -> Vec<Role> {
        let due = |role: Role| !self.checked(role);
        let mut able: Vec<Role> = self
            .world
            .roles
            .iter()
            .copied()
            .filter(|role| {
                due(*role) && self.acted(*role)
                    || !self.waits(*role) && !self.world.moves(*role).is_empty()
            })
            .collect();
        if able.is_empty() {
            able = self
                .world
                .roles
                .iter()
                .copied()
                .filter(|r| due(*r))
                .collect();
        }
        able
    }

    /// The turn of a role with everything it may read and change.
    fn turn<'a, 'b>(
        &'a mut self,
        desk: &'a mut Desk<'b>,
        prefix: &'a str,
        index: usize,
    ) -> Turn<'a, 'b> {
        Turn {
            desk,
            world: &mut self.world,
            sessions: &mut self.sessions,
            purchase: &self.purchase,
            prefix,
            calendar_start: self.calendar_start,
            index,
        }
    }

    fn resting(&self) -> Ending {
        let waiting = |role: &Role| self.waits(*role) && !self.world.moves(*role).is_empty();
        if self.world.roles.iter().any(waiting) {
            Ending::Idle
        } else {
            Ending::Completed
        }
    }
}

/// Runs a simulated business to its report.
pub async fn execute<H: AgentHost>(
    host: &H,
    t: &str,
    id: &str,
    h: &RequestContext,
    request: &Value,
) -> Result<Value> {
    let a = host.models().core;
    admit(a, h).await?;
    let plan = Plan::saved(request)?;
    let state = match checkpoint::load(host, STATE).await? {
        Some(saved) => {
            serde_json::from_value(saved).map_err(|_| bad("Invalid simulation journal"))?
        }
        None => begin(host, t, &plan).await?,
    };
    let shop = Shop {
        tenant: t.into(),
        channel: plan.channel.clone(),
        locale: plan.locale.clone(),
        currency: plan.currency.clone(),
        scale: plan.scale,
    };
    let seconds = plan.left(state.spent_ms).as_secs() as i64 + GRACE_SECONDS;
    let mut desk = Desk::open(host, h, &shop, id, &plan.roles, seconds).await?;
    let played = play(host, (t, id), h, request, &plan, state, &mut desk).await;
    desk.close(a).await;
    let report = played?;
    checkpoint::authorize(host).await?;
    let run = CURRENT
        .try_with(Clone::clone)
        .map_err(|_| bad("A simulation requires worker admission"))?;
    let lease = Lease {
        tenant: t,
        id,
        lease: &run.lease,
    };
    if !complete_scenario(a, lease, &report).await? {
        return Err(conflict("The simulation lost its lease"));
    }
    Ok(report)
}

async fn play<H: AgentHost>(
    host: &H,
    (t, id): (&str, &str),
    h: &RequestContext,
    request: &Value,
    plan: &Plan,
    mut state: RunState,
    desk: &mut Desk<'_>,
) -> Result<Value> {
    let a = host.models().core;
    let clock = Instant::now();
    let before = state.spent_ms;
    let prefix = members::record_prefix(id);
    if let Some(mut broken) = state.active.take() {
        find_out(desk, &mut state, &prefix, &mut broken).await?;
        state.steps.push(broken);
    }
    let ending = loop {
        checkpoint::authorize(host).await?;
        admit(a, h).await?;
        state.spent_ms = before + clock.elapsed().as_millis() as u64;
        checkpoint::save(host, STATE, &json!(state)).await?;
        if state.steps.last().map(|step| step.result) == Some(Outcome::Breached) {
            break Ending::RightsBreached;
        }
        if state.steps.len() >= plan.step_limit {
            break Ending::StepLimit;
        }
        if plan.left(state.spent_ms).is_zero() {
            break Ending::TimeLimit;
        }
        let index = state.steps.len();
        let mut draw = Draw::at(plan.seed, index);
        let Some(role) = draw.role(&state.able()) else {
            break state.resting();
        };
        let moves = state.world.moves(role);
        let check = state.checks(role, &moves);
        let (choice, decision) = if check {
            let step = Move::on(role.forbidden(), "boundary");
            (Some(Choice { step, amount: None }), Decision::check())
        } else if plan.by_model() {
            if state.ai_calls >= plan.ai_call_limit {
                break Ending::AiBudget;
            }
            // The call counts before it is made: a run that breaks off meanwhile does not get it back.
            state.ai_calls += 1;
            checkpoint::save(host, STATE, &json!(state)).await?;
            let asked = decide::Asked {
                plan,
                role,
                moves: &moves,
                steps: &state.steps,
                choice: choice(request)?,
                patience: plan.left(state.spent_ms),
            };
            match decide::by_model(host, h, t, asked).await? {
                Decided::Move(choice, decision) => (Some(choice), decision),
                Decided::Nothing(decision) => (None, decision),
                Decided::Invalid(decision) => {
                    state
                        .steps
                        .push(idle(index, role, decision, Outcome::Invalid));
                    continue;
                }
                Decided::OutOfBudget => {
                    state.ai_calls -= 1;
                    break Ending::AiBudget;
                }
                Decided::OutOfTime => break Ending::TimeLimit,
            }
        } else {
            (draw.choose(&moves), Decision::rules())
        };
        let Some(choice) = choice else {
            state
                .steps
                .push(idle(index, role, decision, Outcome::Waited));
            continue;
        };
        let mut step = Step {
            operation: choice.step.operation,
            input: Input::of(&choice),
            check,
            ..idle(index, role, decision, Outcome::Unknown)
        };
        let prepared = if check {
            Ok(())
        } else {
            state
                .turn(desk, &prefix, index)
                .prepare(role, &choice)
                .await
        };
        state.active = Some(step.clone());
        checkpoint::save(host, STATE, &json!(state)).await?;
        fence(host, t, id, index).await?;
        let mut turn = state.turn(desk, &prefix, index);
        if check {
            let (answer, known) = turn.overstep(role).await;
            (step.result, step.problem) = judged(answer, known);
        } else {
            let answer = match prepared {
                Ok(()) => turn.take(role, &choice).await,
                Err(problem) => Err(problem),
            };
            match answer {
                Ok(done) => step.did(done),
                Err(problem)
                    if problem.tells_nothing()
                        && find_out(desk, &mut state, &prefix, &mut step).await? => {}
                Err(problem) => {
                    step.result = Outcome::Failed;
                    step.problem = Some(problem);
                    state.world.decline(&choice.step);
                }
            }
        }
        step.calls.extend(desk.take_calls());
        step.changes
            .extend(observe(desk, &mut state.world, &prefix).await?);
        state.active = None;
        state.steps.push(step);
    };
    observe(desk, &mut state.world, &prefix).await?;
    Ok(report(plan, &state, ending))
}

/// Asks the shop what came of a step without an answer. False when the shop did not do it. A check of
/// rights is made again: whoever is refused changed nothing.
async fn find_out(
    desk: &mut Desk<'_>,
    state: &mut RunState,
    prefix: &str,
    step: &mut Step,
) -> Result<bool> {
    let seen = observe(desk, &mut state.world, prefix).await?;
    let mut turn = state.turn(desk, prefix, step.index);
    let done = if step.check {
        let (answer, known) = turn.overstep(step.role).await;
        (step.result, step.problem) = judged(answer, known);
        true
    } else {
        let found = turn.look_up(step.role, &step.choice(), &seen).await;
        let found = found.map_err(|problem| {
            Error(
                StatusCode::BAD_GATEWAY,
                format!(
                    "The run cannot find out what came of step {}: {}",
                    step.index + 1,
                    problem.detail
                ),
            )
        })?;
        found.map(|done| step.did(done)).is_some()
    };
    step.calls.extend(desk.take_calls());
    step.looked_up = true;
    step.changes.extend(seen);
    step.changes
        .extend(observe(desk, &mut state.world, prefix).await?);
    Ok(done)
}

/// Marks the step as under way, so that a crash is not mistaken for a step that never happened.
async fn fence<H: AgentHost>(host: &H, t: &str, id: &str, index: usize) -> Result<()> {
    let run = CURRENT
        .try_with(Clone::clone)
        .map_err(|_| bad("A simulation requires worker admission"))?;
    let lease = Lease {
        tenant: t,
        id,
        lease: &run.lease,
    };
    let step = format!("scenario-step-{index}");
    if !step_pending(host.models().core, lease, &step).await? {
        return Err(conflict("The simulation was stopped"));
    }
    Ok(())
}

/// The first state of a run: an empty business and the buyer's way to pay.
async fn begin<H: AgentHost>(host: &H, t: &str, plan: &Plan) -> Result<RunState> {
    let (settings, _) = shop_settings(host.models().core, t, &plan.channel).await?;
    let purchase = settings
        .countries
        .iter()
        .find_map(|country| {
            let payment = settings.payments.iter().find(|p| {
                p.active && p.mode == "simulated" && !p.business_only && p.available_in(country)
            })?;
            let shipping = settings
                .shipping
                .iter()
                .find(|s| s.active && s.countries.contains(country))?;
            let region = catalogue(&settings.country_definitions)
                .into_iter()
                .find(|c| c.code == *country)
                .and_then(|c| c.states.first().map(|s| s.code.clone()));
            Some(Purchase {
                payment: payment.id.clone(),
                shipping: shipping.id.clone(),
                country: country.clone(),
                region: region.unwrap_or_default(),
            })
        })
        .ok_or(conflict(
            "Enable a simulated payment and a shipping method for one country before simulating a business",
        ))?;
    let now = economic_time::seconds(&host.models().core.db, t).await?;
    let today = now.div_euclid(86_400) * 86_400;
    Ok(RunState {
        world: World::new(plan.business, plan.roles.clone()),
        sessions: Sessions::default(),
        purchase,
        calendar_start: today + 7 * 86_400,
        steps: Vec::new(),
        active: None,
        spent_ms: 0,
        ai_calls: 0,
    })
}

fn idle(index: usize, role: Role, decision: Decision, result: Outcome) -> Step {
    Step {
        index,
        role,
        check: false,
        operation: Operation::Wait,
        input: Input::default(),
        decision,
        result,
        problem: None,
        calls: Vec::new(),
        changes: Vec::new(),
        found: Value::Null,
        looked_up: false,
    }
}

/// Only a refusal for lack of rights is the right answer to a check. An answer about the content of the
/// request means that the shop looked at it. A shop that is out of order, or that did not know who asked,
/// says nothing about rights.
fn judged(answer: Answer, known: bool) -> (Outcome, Option<Problem>) {
    match answer {
        Err(problem) if known && problem.denies_access() => (Outcome::Refused, Some(problem)),
        Err(problem)
            if problem.denies_access() || problem.status == 429 || problem.tells_nothing() =>
        {
            (Outcome::Failed, Some(problem))
        }
        Err(problem) => (Outcome::Breached, Some(problem)),
        Ok(_) => (Outcome::Breached, None),
    }
}

/// Reads every order again and names what changed since the last time.
async fn observe(desk: &Desk<'_>, world: &mut World, prefix: &str) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    let World {
        orders, accounts, ..
    } = world;
    for deal in orders {
        let answer = desk.projection(&deal.id).await.map_err(|problem| {
            Error(
                StatusCode::BAD_GATEWAY,
                format!(
                    "The run cannot read order {}: {}",
                    deal.name, problem.detail
                ),
            )
        })?;
        note(deal, accounts, &view(&answer), prefix, &mut changes);
    }
    Ok(changes)
}

/// Takes over what the shop says about an order and records every difference.
fn note(
    deal: &mut Deal,
    accounts: &mut BTreeMap<String, i64>,
    seen: &Projection,
    prefix: &str,
    changes: &mut Vec<Change>,
) {
    for (id, node) in &seen.obligations {
        let before = deal
            .obligations
            .insert(node.node_key.clone(), node.state.clone());
        if before.as_ref() != Some(&node.state) {
            changes.push(Change {
                record: "obligation".into(),
                name: format!("{}/{}", deal.name, node.node_key),
                id: id.clone(),
                from: json!(before),
                to: json!(node.state),
            });
        }
    }
    for account in &seen.ledger_accounts {
        deal.accounts
            .insert(account.id.clone(), account.balance_minor);
        let before = accounts.insert(account.id.clone(), account.balance_minor);
        if before != Some(account.balance_minor) {
            changes.push(Change {
                record: "account".into(),
                name: account
                    .id
                    .replace(&seen.agreement.id, &deal.name)
                    .replace(&deal.id, &deal.name)
                    .replace(&format!("{prefix}_"), ""),
                id: account.id.clone(),
                from: json!(before.unwrap_or(0)),
                to: json!(account.balance_minor),
            });
        }
    }
    deal.agreement.clone_from(&seen.agreement.id);
}

/// The order of steps without anything the shop made up, such as IDs: equal for equal start values.
fn sequence(steps: &[Step]) -> String {
    let rows: Vec<Value> = steps
        .iter()
        .map(|step| json!([step.role, step.check, step.operation, step.input]))
        .collect();
    hash(&json!(rows).to_string())
}

fn report(plan: &Plan, state: &RunState, ending: Ending) -> Value {
    let orders: Vec<Value> = state
        .world
        .orders
        .iter()
        .map(|deal| {
            let open = deal
                .obligations
                .values()
                .filter(|state| ["ready", "pending"].contains(&state.as_str()))
                .count();
            json!({"name":deal.name,"id":deal.id,"source":deal.source,"totalMinor":deal.total_minor,
                "openObligations":open,"obligations":deal.obligations,"accounts":deal.accounts})
        })
        .collect();
    let roles: Vec<Value> = plan
        .roles
        .iter()
        .map(|role| {
            let of = |result: Outcome| {
                state
                    .steps
                    .iter()
                    .filter(|step| step.role == *role && step.result == result)
                    .count()
            };
            json!({"role":role,"done":of(Outcome::Done),"failed":of(Outcome::Failed) + of(Outcome::Invalid) + of(Outcome::Unknown),
                "refused":of(Outcome::Refused),"breached":of(Outcome::Breached),"waited":of(Outcome::Waited)})
        })
        .collect();
    let prompt = plan.by_model().then(decide::evidence);
    json!({"scenario":{"kind":"business","title":plan.title,"group":plan.group,"business":plan.business,"roles":plan.roles,
        "decision":plan.decision,"seed":plan.seed,"stepLimit":plan.step_limit,"seconds":plan.seconds,"aiCallLimit":plan.ai_call_limit,
        "instruction":plan.instruction,"inference":plan.inference,
        "currency":plan.currency,"scale":plan.scale,"inputDigest":plan.input_digest,"steps":state.steps,"outcome":ending,
        "orders":orders,"summary":roles,"accounts":state.world.accounts,"ledgerBalanced":state.world.accounts.values().sum::<i64>() == 0,"sequenceDigest":sequence(&state.steps),
        "aiCalls":state.ai_calls,"elapsedSeconds":state.spent_ms.div_ceil(1000),"synthetic":true,"execution":"shop-interfaces","prompt":prompt}})
}

/// An order's agreement as the shop reports it.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Projection {
    #[serde(deserialize_with = "lenient")]
    agreement: Agreement,
    #[serde(deserialize_with = "lenient_list")]
    obligations: Vec<(String, Obligation)>,
    #[serde(deserialize_with = "lenient_list")]
    ledger_accounts: Vec<Account>,
}

/// The agreement behind an order.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Agreement {
    id: String,
}

/// One obligation of an agreement.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Obligation {
    node_key: String,
    state: String,
}

/// One ledger account of an agreement.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Account {
    id: String,
    balance_minor: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::actors::roles::Business;
    use crate::domain::actors::world::{Amount, Offer};

    fn state(roles: &[Role]) -> RunState {
        RunState {
            world: World::new(Business::Rental, roles.to_vec()),
            sessions: Sessions::default(),
            purchase: Purchase::default(),
            calendar_start: 0,
            steps: Vec::new(),
            active: None,
            spent_ms: 0,
            ai_calls: 0,
        }
    }

    fn step(role: Role, result: Outcome, check: bool) -> Step {
        Step {
            check,
            ..idle(0, role, Decision::rules(), result)
        }
    }

    #[test]
    fn a_role_is_checked_after_its_first_step_and_everybody_is_checked_before_the_end() {
        let mut run = state(&[Role::Merchant, Role::Customer, Role::Accounting]);
        assert_eq!(run.able(), [Role::Merchant, Role::Customer]);
        run.world.account = Some("c".into());
        run.steps.push(step(Role::Customer, Outcome::Done, false));
        assert_eq!(
            run.able(),
            [Role::Merchant, Role::Customer],
            "the customer has nothing to do but a check"
        );
        run.steps.push(step(Role::Customer, Outcome::Refused, true));
        assert_eq!(run.able(), [Role::Merchant]);
        run.world.offers = vec![
            Offer {
                published: true,
                calendar: Some("k".into()),
                ..Offer::default()
            };
            2
        ];
        run.world.orders = vec![
            Deal {
                viewed: true,
                stated: true,
                ..Deal::default()
            };
            3
        ];
        assert_eq!(
            run.able(),
            [Role::Merchant, Role::Accounting],
            "nobody has work, two are unchecked"
        );
        for role in [Role::Merchant, Role::Accounting] {
            run.steps.push(step(role, Outcome::Refused, true));
        }
        assert!(run.able().is_empty());
        assert_eq!(run.resting(), Ending::Completed);
    }

    #[test]
    fn a_role_that_waits_acts_again_once_something_happened() {
        let mut run = state(&[Role::Merchant, Role::Customer]);
        run.steps.extend([
            step(Role::Merchant, Outcome::Refused, true),
            step(Role::Customer, Outcome::Refused, true),
            step(Role::Merchant, Outcome::Waited, false),
        ]);
        assert_eq!(run.able(), [Role::Customer]);
        run.steps.push(step(Role::Customer, Outcome::Waited, false));
        assert!(run.able().is_empty());
        assert_eq!(run.resting(), Ending::Idle);
        run.steps.push(step(Role::Customer, Outcome::Done, false));
        assert_eq!(run.able(), [Role::Merchant, Role::Customer]);
    }

    #[test]
    fn a_role_that_only_waits_is_checked_instead_of_asked_again() {
        let mut run = state(&[Role::Merchant, Role::Customer]);
        let checks = |run: &RunState| run.checks(Role::Merchant, &run.world.moves(Role::Merchant));
        assert!(!checks(&run), "the merchant has work");
        run.steps.extend([
            step(Role::Merchant, Outcome::Waited, false),
            step(Role::Customer, Outcome::Waited, false),
        ]);
        assert_eq!(run.able(), [Role::Merchant, Role::Customer]);
        assert!(checks(&run));
        run.steps.push(step(Role::Merchant, Outcome::Refused, true));
        assert_eq!(run.able(), [Role::Customer]);
        assert!(!checks(&run));
    }

    #[test]
    fn only_a_refusal_for_lack_of_rights_passes_a_check() {
        let given = |status, known| {
            let detail = String::new();
            judged(Err(Problem { status, detail }), known).0
        };
        let answer = |status| given(status, true);
        assert_eq!(answer(401), Outcome::Refused);
        assert_eq!(answer(403), Outcome::Refused);
        assert_eq!(
            given(401, false),
            Outcome::Failed,
            "an identity that has ended says nothing about rights"
        );
        for looked_at in [400, 404, 409, 422] {
            assert_eq!(answer(looked_at), Outcome::Breached, "{looked_at}");
        }
        for no_answer in [0, 429, 500, 503] {
            assert_eq!(answer(no_answer), Outcome::Failed, "{no_answer}");
        }
        assert_eq!(judged(Ok(Value::Null), true).0, Outcome::Breached);
    }

    #[test]
    fn a_step_names_what_to_look_for() {
        let mut asked = step(Role::Employee, Outcome::Unknown, false);
        asked.operation = Operation::RentalOpen;
        asked.input = Input {
            target: "order-1".into(),
            amount_minor: Some(2_000),
            quantity: None,
        };
        let choice = asked.choice();
        assert_eq!(choice.step, Move::on(Operation::RentalOpen, "order-1"));
        assert_eq!(choice.amount, Some(2_000));
    }

    #[test]
    fn changes_name_the_record_the_old_and_the_new_value() {
        let mut deal = Deal {
            name: "order-1".into(),
            id: "o9".into(),
            ..Deal::default()
        };
        let seen = |state: &str, balance: i64| -> Projection {
            view(&json!({"agreement":{"id":"kagr"},
                "obligations":[["ob1",{"nodeKey":"ship_parcel","state":state}]],
                "ledgerAccounts":[{"id":"acct:deposit_owed:o9:sim_1_order_1_rental","balanceMinor":balance}]}))
        };
        let (mut changes, mut accounts) = (Vec::new(), BTreeMap::new());
        note(
            &mut deal,
            &mut accounts,
            &seen("ready", 0),
            "sim_1",
            &mut changes,
        );
        changes.clear();
        note(
            &mut deal,
            &mut accounts,
            &seen("satisfied", -500),
            "sim_1",
            &mut changes,
        );
        assert_eq!(
            json!(changes),
            json!([
                {"record":"obligation","name":"order-1/ship_parcel","id":"ob1","from":"ready","to":"satisfied"},
                {"record":"account","name":"acct:deposit_owed:order-1:order_1_rental","id":"acct:deposit_owed:o9:sim_1_order_1_rental","from":0,"to":-500}
            ])
        );
        changes.clear();
        note(
            &mut deal,
            &mut accounts,
            &seen("satisfied", -500),
            "sim_1",
            &mut changes,
        );
        assert!(changes.is_empty(), "nothing changed");
        assert_eq!(deal.agreement, "kagr");
    }

    #[test]
    fn the_sequence_ignores_what_the_shop_made_up_and_sees_every_decision() {
        let choice = Choice {
            step: Move::with(
                Operation::OrderPlace,
                "offer-1",
                Amount {
                    unit: Unit::Pieces,
                    min: 1,
                    max: 3,
                    step: 1,
                },
            ),
            amount: Some(2),
        };
        let mut first = step(Role::Customer, Outcome::Done, false);
        first.input = Input::of(&choice);
        assert_eq!(json!(first.input), json!({"target":"offer-1","quantity":2}));
        let mut second = first.clone();
        second.changes.push(Change {
            record: "order".into(),
            name: "order-1".into(),
            id: "another".into(),
            from: Value::Null,
            to: json!("placed"),
        });
        assert_eq!(sequence(&[first.clone()]), sequence(&[second.clone()]));
        second.input.quantity = Some(3);
        assert_ne!(sequence(&[first]), sequence(&[second]));
    }

    #[test]
    fn saved_steps_read_back() {
        let mut run = state(&[Role::Merchant, Role::Customer]);
        run.steps.push(step(Role::Customer, Outcome::Refused, true));
        run.active = Some(step(Role::Merchant, Outcome::Unknown, false));
        let saved: RunState = serde_json::from_value(json!(run)).unwrap();
        assert_eq!(saved, run);
        assert!(saved.checked(Role::Customer) && !saved.checked(Role::Merchant));
    }
}
