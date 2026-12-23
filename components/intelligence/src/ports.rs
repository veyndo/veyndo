//! What agent runs, planning and shopping advice need from the server: native read operations, installed app tools and contracts, private app evidence, order facts, the native work vocabulary, proposal admission and publication.
use crate::domain::development::{Outcome, Work};
use crate::domain::experiment_outcome::RefusalReason;
use crate::domain::verdict::NeedIndex;
use crate::service::models::Models;
use crate::store::agent_runs::Resting;
use crate::store::preferences::AdviceContext;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_cognition::inference::Choice;
use veyndo_core::{PortFuture, RequestContext, State};
use veyndo_pricing::catalog::Product;

/// The schemas the server contributes to a planning response.
pub struct WorkSchemas {
    /// Navigation to a Studio place.
    pub navigation: Value,
    /// A reviewable list view.
    pub view: Value,
    /// A list to keep, described in a sentence.
    pub saved_view: Value,
    /// When to describe such a list, and the words the lists of this person take.
    pub saved_view_words: String,
    /// Native configuration work steps.
    pub operations: Value,
}

/// A request a simulated role sends to the shop, as its browser, its tool or its system would.
pub struct DoorRequest {
    /// GET, POST or PUT.
    pub method: &'static str,
    /// The path of a published route.
    pub path: String,
    /// Credentials and context.
    pub headers: Vec<(&'static str, String)>,
    /// The JSON body of a write.
    pub body: Option<Value>,
}

/// What the shop answered.
pub struct DoorAnswer {
    /// The HTTP status.
    pub status: u16,
    /// The JSON body; null when the answer has none.
    pub body: Value,
}

/// The shop's own front door: a request passes the same routes, sign-in, rights and limits as one from the
/// network. It inherits nothing from the run that sends it.
pub trait ShopDoor: Send + Sync {
    /// Sends one request and waits for the answer.
    fn send(&self, request: DoorRequest) -> PortFuture<'_, DoorAnswer>;
}

/// An offer whose whole life the shop records by itself: one thing for a time and, if it says so, what is used of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookable {
    /// The ID the cart names.
    pub offer: String,
    /// The version on sale.
    pub version: i32,
    /// The business model with its version.
    pub model: String,
    /// The line that lends the thing.
    pub loan: LoanLine,
    /// The line that meters its use.
    pub usage: Option<UsageLine>,
    /// From when on nothing is booked any more, in seconds since 1970; nothing when no booking lies ahead.
    pub booked_until: Option<i64>,
}

/// The line of an offer that lends a thing for a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoanLine {
    /// Its name in the model.
    pub id: String,
    /// The product that prices it.
    pub product: String,
    /// The price of that product in the main currency's minor unit.
    pub price_minor: i64,
    /// The pool it books from.
    pub resource: String,
    /// How many things the pool has.
    pub capacity: i64,
}

/// The line of an offer that bills use by the month.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageLine {
    /// Its name in the model.
    pub id: String,
    /// The product that carries it in the cart.
    pub product: String,
    /// The unit the meter counts.
    pub unit: String,
    /// What a month costs without any use.
    pub base_minor: i64,
    /// The units a month includes.
    pub included_units: i64,
    /// What every further unit costs.
    pub minor_per_unit: i64,
    /// Whether the month is paid before or after it.
    pub timing: String,
}

/// Why an offer cannot be played through a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unplayable {
    /// It lends nothing, or more than one thing at once.
    NoSingleLoan,
    /// It promises something no simulated person can do.
    OtherPromises,
    /// It does not bill use by the month at a stated price.
    NotMonthly,
    /// The pool it books from does not exist.
    NoPool,
}

/// The offers on sale of a shop, seen by whoever plays them through a year.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playable {
    /// Those a year can be played with.
    pub offers: Vec<Bookable>,
    /// The others by model, with the reason.
    pub others: Vec<(String, Unplayable)>,
}

/// What an admitted plan contains, for its verdict.
#[derive(Default)]
pub struct PlanContent {
    /// The index entries its changes, steps or views belong to.
    pub rests_on: Vec<String>,
    /// Whether it carries changes to review.
    pub work: bool,
    /// The Studio view it opens.
    pub opens: Option<String>,
}

/// The server side of agent work; read rounds, the run journal and planning stay in this component.
pub trait AgentHost: Send + Sync {
    /// The admitted proposal the server's native review produces.
    type Plan: serde::Serialize + Send;
    /// The model context: state, providers and inference slots.
    fn models(&self) -> Models<'_>;
    /// The front door of the shop for simulated roles.
    fn door(&self) -> Box<dyn ShopDoor>;
    /// The native read operations the actor may call.
    fn reads(&self, h: &RequestContext) -> Vec<Value>;
    /// The input schema of a native tool.
    fn tool_schema(&self, name: &str) -> Value;
    /// Invokes a native operation through the shared capability dispatcher.
    fn read<'a>(
        &'a self,
        h: &'a RequestContext,
        name: &'a str,
        input: &'a Value,
    ) -> PortFuture<'a, Value>;
    /// The installed app tools the actor may call, or only the shopper-visible ones.
    fn app_tools<'a>(&'a self, h: &'a RequestContext, public: bool) -> PortFuture<'a, Vec<Value>>;
    /// Calls an installed app's read tool.
    fn app_read<'a>(
        &'a self,
        h: &'a RequestContext,
        name: &'a str,
        input: &'a Value,
        resource: Option<&'a str>,
    ) -> PortFuture<'a, Value>;
    /// The consent-bound private preference context of the shopper's cart.
    fn advice_context<'a>(&'a self, h: &'a RequestContext) -> PortFuture<'a, AdviceContext>;
    /// The installed apps' records and actions relevant to an instruction.
    fn planning_context<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        instruction: &'a str,
    ) -> PortFuture<'a, Value>;
    /// The managed save contracts of the named apps.
    fn planning_contracts<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        apps: &'a [String],
    ) -> PortFuture<'a, Value>;
    /// Bounded summary of the tenant System Index (native operations, active apps, substrates) for architecture-aware planning.
    fn system_index<'a>(
        &'a self,
        _t: &'a str,
        _h: &'a RequestContext,
        _query: &'a str,
    ) -> PortFuture<'a, Value> {
        Box::pin(async { Ok(serde_json::json!({})) })
    }
    /// What other shops offer for the merchant's need, best answer first, in the texts those shops released; nothing
    /// for a caller who may not take it over. `vector` is the need as the turn already embedded it.
    fn shared<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        need: (&'a str, &'a str),
        vector: Option<Vec<f32>>,
    ) -> PortFuture<'a, Value>;
    /// The entries of the system index a verdict of this caller may rest on, with those of the named offers of other
    /// shops that are still open.
    fn need_index<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        shared: &'a [String],
    ) -> PortFuture<'a, NeedIndex>;
    /// What an admitted plan itself rests on and opens, read from its content.
    fn content(&self, plan: &Self::Plan) -> PlanContent;
    /// Merchant-private external sources relevant to an instruction.
    fn private_evidence<'a>(&'a self, t: &'a str, instruction: &'a str) -> PortFuture<'a, Value>;
    /// The shop's order facts.
    fn order_facts<'a>(&'a self, t: &'a str) -> PortFuture<'a, Value>;
    /// The schemas of navigation, list views, views to keep and native work for the actor.
    fn work_schemas<'a>(&'a self, t: &'a str, h: &'a RequestContext)
    -> PortFuture<'a, WorkSchemas>;
    /// The native configuration work operations the actor may propose.
    fn work_catalogue(&self, h: &RequestContext) -> Value;
    /// Native read-only admission of a model proposal: the plan, the products it touches and the policy revision.
    fn admit<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        prepared: &'a Value,
        locale: &'a str,
        candidate: &'a Value,
    ) -> PortFuture<'a, (Self::Plan, Vec<Product>, i64)>;
    /// Replays an admitted plan in the shop twin; the stored result never fails or changes the plan.
    fn simulate<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        plan: &'a Self::Plan,
        policy_revision: i64,
    ) -> PortFuture<'a, Value>;
    /// The digest of a sandbox's release configuration projection; it excludes credentials, stock and operational records.
    fn configuration_digest<'a>(&'a self, t: &'a str) -> PortFuture<'a, String>;
    /// The digest of the variant of a business a sandbox holds: its release configuration without the moments at which
    /// it was entered. Two sandboxes that are set up the same have the same one.
    fn variant_digest<'a>(&'a self, t: &'a str) -> PortFuture<'a, String>;
    /// Gives empty products of a private sandbox a test stock quantity.
    fn fill_test_stock<'a>(&'a self, t: &'a str, quantity: i32) -> PortFuture<'a, Value>;
    /// The digest of a document by the rule every other digest of the shop follows.
    fn digest(&self, document: &Value) -> String;
    /// The offers a simulated year can be played with.
    fn playable<'a>(&'a self, t: &'a str) -> PortFuture<'a, Playable>;
    /// Ends an open cart whose buyer never came back, together with the time it holds.
    fn give_up_cart<'a>(&'a self, t: &'a str, token: &'a str) -> PortFuture<'a, ()>;
    /// Does what the time of a sandbox with its own clock has made due. The shared workers leave such a sandbox alone.
    /// Returns the number of steps.
    fn catch_up<'a>(&'a self, t: &'a str) -> PortFuture<'a, usize>;
}

/// App Studio as a run uses it: building from an approved brief, finding a build again and taking a released one back.
pub trait DevelopmentHost: AgentHost {
    /// Starts one build for the approved work of this run. An attempt that ends without an outcome is recorded with
    /// its cost before the error is returned.
    fn develop<'a>(
        &'a self,
        h: &'a RequestContext,
        run: &'a str,
        work: &'a Work,
        choice: Option<&'a Choice>,
    ) -> PortFuture<'a, Outcome>;
    /// The build an interrupted attempt of this work already saved.
    fn developed<'a>(&'a self, work: &'a Work) -> PortFuture<'a, Option<Outcome>>;
    /// Takes a released build out of the live shop again and notes it with its run in the same transaction, unless
    /// something later replaced it.
    fn take_back<'a>(
        &'a self,
        h: &'a RequestContext,
        live: &'a str,
        build: &'a str,
        run: Resting<'a>,
    ) -> PortFuture<'a, TakenBack>;
}
/// What taking a released build back did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakenBack {
    /// The app is switched off; its data stays.
    Deactivated { app: String },
    /// The version released before this build runs again.
    Restored { app: String, version: String },
    /// Nothing was changed, for this reason.
    Kept { app: String, reason: &'static str },
}

/// Public network evidence: a DNS-pinned client that reaches only public HTTPS addresses, without proxies or redirects.
pub trait PublicEgress: Send + Sync {
    /// A pinned client for the origin of a public HTTPS URL.
    fn client<'a>(&'a self, url: &'a reqwest::Url) -> PortFuture<'a, reqwest::Client>;
}

/// What product questions, retrieval previews and the product knowledge view need from the server: the model context, the product detail, catalogue localization and private app evidence.
pub trait KnowledgeHost: Send + Sync {
    /// The model context: state, providers and inference slots.
    fn models(&self) -> Models<'_>;
    /// The storefront product detail of the request, with its authoritative snapshot under `product`.
    fn detail<'a>(&'a self, h: &'a RequestContext, id: &'a str) -> PortFuture<'a, Value>;
    /// The products translated along the reader's language chain.
    fn localize<'a>(
        &'a self,
        tenant: &'a str,
        chain: &'a [String],
        products: Vec<Product>,
    ) -> PortFuture<'a, Vec<Product>>;
    /// Merchant-private app evidence matching a query.
    fn evidence<'a>(&'a self, tenant: &'a str, query: &'a str) -> PortFuture<'a, Value>;
    /// The merchant-private app evidence graph of the shop.
    fn graph<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, Value>;
}

/// What catalogue intake needs from the server: models, public egress, provider admission, agentic readiness and the native product creation.
pub trait IntakeHost: Send + Sync {
    /// The model context: state, providers and inference slots.
    fn models(&self) -> Models<'_>;
    /// The DNS-pinned public HTTPS egress.
    fn egress(&self) -> &dyn PublicEgress;
    /// Admits one call of a bounded external provider for the shop; dropping the guard releases it.
    fn admit<'a>(
        &'a self,
        tenant: &'a str,
        provider: &'a str,
    ) -> PortFuture<'a, Box<dyn Send + Sync>>;
    /// The agentic commerce readiness of the request's channel.
    fn readiness<'a>(&'a self, h: &'a RequestContext) -> PortFuture<'a, Value>;
    /// Creates one product through the native product editor.
    fn create<'a>(&'a self, h: &'a RequestContext, product: Value) -> PortFuture<'a, Value>;
}

/// The kernel verb that starts an experiment of a goal.
pub const START_EXPERIMENT: &str = "start_experiment";
/// The kernel verb that publishes a proved layout of a goal.
pub const PUBLISH_EXPERIMENT: &str = "publish_experiment";
/// The verbs of an experiment. The kernel does not run them itself, but a mandate names them and counts their amount.
pub const EXPERIMENT_VERBS: [&str; 2] = [START_EXPERIMENT, PUBLISH_EXPERIMENT];

/// The budget a new goal gets: a mandate of the goal's own principal, limited by the mandate of the person who gives it.
pub struct BudgetTerms<'a> {
    /// The goal the budget is for.
    pub goal: &'a str,
    /// The person who gives it.
    pub giver: &'a str,
    /// Its ceiling in minor units of `currency`.
    pub total_minor: i64,
    /// The currency it counts.
    pub currency: &'a str,
    /// When it ends, in seconds since 1970.
    pub ends_at: i64,
}

/// One step of a goal and what it reserves.
pub struct StepTerms<'a> {
    /// The goal whose budget pays.
    pub goal: &'a str,
    /// The experiment the step belongs to; the same step of the same experiment reserves once.
    pub experiment: &'a str,
    /// [`START_EXPERIMENT`] or [`PUBLISH_EXPERIMENT`].
    pub verb: &'static str,
    /// The reserved amount in minor units of `currency`.
    pub amount_minor: i64,
    /// The currency of the goal.
    pub currency: &'a str,
    /// The approval another person gave for exactly this step.
    pub approval_digest: Option<&'a str>,
}

/// What the kernel counted for a goal.
#[derive(Clone, Debug)]
pub struct BudgetState {
    /// The mandate that is the budget.
    pub mandate: String,
    /// Its ceiling.
    pub total_minor: i64,
    /// What its steps reserved.
    pub reserved_minor: i64,
    /// Whether it still permits a step: neither revoked nor expired, and neither is any mandate it rests on.
    pub usable: bool,
}

/// An admitted step: its amount is reserved in the open transaction, and nothing of it remains without [`Self::commit`].
pub trait OpenStep: Send {
    /// The transaction the step writes in.
    fn conn(&mut self) -> &mut sqlx::PgConnection;
    /// Keeps the step and its amount.
    fn commit(self: Box<Self>) -> PortFuture<'static, ()>;
}

/// Whether the kernel lets a step start.
pub enum Admission {
    /// The step's amount is reserved; its transaction is open.
    Open(Box<dyn OpenStep>),
    /// Nothing started: the goal's budget does not cover the step, or another person has to approve it.
    Refused(RefusalReason, veyndo_core::Error),
}

/// The budgets of goals. The kernel owns them: this component stores the id of a mandate and never a sum.
pub trait GoalBudgets: Send + Sync {
    /// The principal a signed-in person or credential acts as.
    fn holder<'a>(&self, h: &'a RequestContext) -> &'a str;
    /// Refuses a person whose own mandates do not permit the verb; a person without any mandate acts on the shop's permission.
    fn admit<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        person: &'a str,
        verb: &'static str,
    ) -> PortFuture<'a, ()>;
    /// Gives a goal its budget and returns the id of its mandate.
    fn open<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        terms: BudgetTerms<'a>,
    ) -> PortFuture<'a, String>;
    /// Reserves a step from the goal's budget and leaves its transaction open, or says why it does not start.
    fn step<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        terms: StepTerms<'a>,
    ) -> PortFuture<'a, Admission>;
    /// What the kernel counted for the named goals.
    fn states<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        mandates: &'a [String],
    ) -> PortFuture<'a, Vec<BudgetState>>;
    /// Ends a goal's budget; what was reserved stays counted.
    fn close<'a>(&'a self, a: &'a State, t: &'a str, mandate: &'a str) -> PortFuture<'a, ()>;
}

static BUDGETS: std::sync::OnceLock<Box<dyn GoalBudgets>> = std::sync::OnceLock::new();

/// Registers the server's kernel for goals; repeated calls keep the first registration.
pub fn install_budgets(budgets: Box<dyn GoalBudgets>) {
    let _ = BUDGETS.set(budgets);
}

/// The registered kernel; without it no goal is opened and no step starts.
pub(crate) fn budgets() -> veyndo_core::Result<&'static dyn GoalBudgets> {
    BUDGETS
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("The kernel is unavailable for goals"))
}
