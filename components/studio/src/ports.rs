//! What reviewed work and proposal approval need from the server: the native operation registry, the app gateway's managed saves and the catalogue state.
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use veyndo_app_platform::domain::package_contract::Contract;
use veyndo_app_platform::domain::planning::AppChange;
use veyndo_core::document_merge::{Decided, Met};
use veyndo_core::{PortFuture, RequestContext};
use veyndo_intelligence::ports::AgentHost;

/// The figures and lists of the active business models. Their records belong to components this one does not depend on.
pub trait BusinessRecords: Send + Sync {
    fn figures<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        h: &'a RequestContext,
        tenant: &'a str,
    ) -> PortFuture<'a, crate::domain::business_figures::BusinessFigures>;
    /// The lists of business records a saved view can show, as the shop's models stand now.
    fn sources<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
    ) -> PortFuture<'a, Vec<crate::domain::saved_view::Source>>;
    /// One page of the list a resolved view shows, read with the rights of the caller.
    fn page<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        h: &'a RequestContext,
        tenant: &'a str,
        view: &'a crate::domain::saved_view::Definition,
        page: &'a crate::domain::saved_view::Page,
    ) -> PortFuture<'a, Value>;
}

static BUSINESS_RECORDS: std::sync::OnceLock<Box<dyn BusinessRecords>> = std::sync::OnceLock::new();

pub fn install_business_records(provider: Box<dyn BusinessRecords>) {
    let _ = BUSINESS_RECORDS.set(provider);
}

pub(crate) fn business_records() -> veyndo_core::Result<&'static dyn BusinessRecords> {
    BUSINESS_RECORDS
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Business records unavailable"))
}

/// A model whose sale changes: the version somebody can order now and then, or none.
#[derive(Serialize)]
pub struct Sale {
    pub model: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// One native operation as its contract describes it; planning, review and execution read the same description.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkOperation {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

/// The server side of reviewed work; binding, approval, execution and application stay in this component.
pub trait WorkHost: AgentHost {
    /// The native operations the actor may run now, as the operation registry describes them.
    fn work_operations(&self, h: &RequestContext) -> Vec<WorkOperation>;
    /// Binds an app change to the installed app's current revision and managed save contract.
    fn bind_change<'a>(
        &'a self,
        t: &'a str,
        change: &'a mut AppChange,
        h: &'a RequestContext,
    ) -> PortFuture<'a, ()>;
    /// Applies a bound app change inside the caller's transaction, merged into what a person changed since;
    /// a place both sides changed without a decision refuses the whole change.
    fn apply_change<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        change: &'a AppChange,
        h: &'a RequestContext,
        decided: Option<&'a Decided>,
    ) -> PortFuture<'a, Met>;
    /// How a bound app change meets its record now, without writing, and the change to run once nothing is open.
    fn review_change<'a>(
        &'a self,
        t: &'a str,
        change: &'a AppChange,
        h: &'a RequestContext,
        decided: Option<&'a Decided>,
    ) -> PortFuture<'a, (AppChange, Met)>;
    /// The catalogue state with its ports.
    fn catalog(&self) -> veyndo_catalog::ports::Catalog;
}

/// Where the units of a write come from.
#[derive(Clone, Copy)]
pub enum Source<'a> {
    /// A sandbox of the shop. It lends the bytes of its files.
    Sandbox(&'a str),
    /// A signed package. It states everything itself, brings no files, and its target is a sandbox.
    Package,
    /// What the shop itself consisted of once. A file it still has can be linked again; a deleted one is gone.
    History,
}

/// The shop units are published into and where they come from.
#[derive(Clone, Copy)]
pub struct ReleasePath<'a> {
    pub live: &'a str,
    pub from: Source<'a>,
}

impl<'a> ReleasePath<'a> {
    /// The sandbox the units come from.
    pub const fn stage(&self) -> Option<&'a str> {
        match self.from {
            Source::Sandbox(stage) => Some(stage),
            Source::Package | Source::History => None,
        }
    }
}

/// The live shop before a release: its units, and the names of the models it sold and could run.
#[derive(Clone, Copy)]
pub struct SoldBefore<'a> {
    pub units: &'a Value,
    pub running: &'a BTreeSet<String>,
}

/// What sandbox clone, snapshot and release need from the server: app installation and managed record saves with the bundled rules, flow checks, the settings guards and agent-run-free release authority.
pub trait ReleaseHost: Send + Sync {
    fn clone_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        stage: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Publishes the units the server owns: the business model and the purchasing rules of companies.
    fn publish_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        shops: ReleasePath<'a>,
        keys: &'a [String],
        current: &'a Value,
    ) -> PortFuture<'a, ()>;
    /// The models on sale in a shop with these units that it can run as it is.
    fn running_models<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        h: &'a RequestContext,
        tenant: &'a str,
        units: &'a Value,
    ) -> PortFuture<'a, BTreeSet<String>>;
    /// Refuses a release that leaves the live shop with a business model it cannot sell. Everything selected is already
    /// written in the transaction.
    fn admit_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        h: &'a RequestContext,
        tenant: &'a str,
        keys: &'a [String],
        current: &'a Value,
        before: SoldBefore<'a>,
    ) -> PortFuture<'a, ()>;
    /// For the changed units that concern what the shop sells: `agreements`, the versions a change replaces with the
    /// number of agreements open on them, and `needs`, the other changes it cannot be released without.
    fn consequences<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        changed: &'a [String],
        current: &'a Value,
        actual: &'a Value,
    ) -> PortFuture<'a, std::collections::BTreeMap<String, Value>>;
    /// The capabilities and apps the models on sale in a shop with these units need.
    fn requirements<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        units: &'a Value,
    ) -> PortFuture<'a, Value>;
    /// The one text a value is written as before its digest is taken; `docs/model-digests.md` states the rule.
    fn canonical(&self, value: &Value) -> String;
    /// The version and source commit of the running software.
    fn software(&self) -> Value;
    fn snapshot_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        result: &'a mut serde_json::Map<String, Value>,
    ) -> PortFuture<'a, ()>;
    /// Apply the same channel setup as an interactive write, inside the release transaction.
    fn channel_host(&self) -> impl veyndo_marketing::ports::ConfigurationHost + '_;
    /// Publication targets the live installation, even when the preview exposes more modules.
    fn module_installed(&self, tenant: &str, module: &str) -> bool;
    /// The shared state.
    fn core(&self) -> &veyndo_core::State;
    /// The cross-component checks of a settings write.
    fn settings_guards(&self) -> &dyn veyndo_shop::ports::SettingsGuards;
    /// The rules bundled apps add to their records, and which kind of document a record is.
    fn record_rules(&self) -> &dyn veyndo_app_platform::ports::RecordRules;
    /// The unit of an offer under the number that follows the one the shop has, because published numbers only go forward.
    fn next_offer(&self, offer: &Value, live: &Value) -> veyndo_core::Result<Value>;
    /// The models a shop with the units `after` would go on selling in the version a release brought, only because it is
    /// the highest: each with the version sold before the release. `history` is the shop before and after the release,
    /// `own` the shop now; a version somebody chose since stays.
    fn sold_again(
        &self,
        history: (&Value, &Value),
        own: &Value,
        after: &Value,
    ) -> veyndo_core::Result<Vec<(String, String)>>;
    /// The models a shop sells in another version with the units `after`, or on one of both sides only.
    fn sales(&self, own: &Value, after: &Value) -> veyndo_core::Result<Vec<Sale>>;
    /// The models a shop with these units sells, each with the units it sells them with.
    fn sold_with<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        units: &'a Value,
    ) -> PortFuture<'a, Vec<(String, BTreeSet<String>)>>;
    /// How much of each pool is booked at its busiest moment from now on.
    fn booked<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        pools: &'a [String],
    ) -> PortFuture<'a, Vec<(String, i64)>>;
    /// Runs an earlier version of an installed app again, with the contract it had and its records on the way back.
    fn restore_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        manifest: veyndo_app_model::manifest::Manifest,
    ) -> PortFuture<'a, ()>;
    /// Installs an app package with its contract inside the caller's transaction, which checks the ports of all its apps
    /// together.
    fn install_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        manifest: veyndo_app_model::manifest::Manifest,
        contract: Option<Contract>,
    ) -> PortFuture<'a, Value>;
    /// Asks for an app that got another switch what is asked of a person who switches it, when every app has its switch.
    fn admit_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        h: &'a RequestContext,
        app: &'a str,
        active: bool,
    ) -> PortFuture<'a, ()>;
    /// Brings what an app registers outside of its package (price rules) in line with the released state of the app.
    fn settle_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        app: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Saves a managed app record with the bundled record rules.
    fn save_record<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        manifest: &'a veyndo_app_model::manifest::Manifest,
        entity: &'a veyndo_app_model::Entity,
        value: &'a Value,
    ) -> PortFuture<'a, Value>;
    /// Checks a flow configuration against the final release aggregate.
    fn validate_flow<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        h: &'a RequestContext,
        value: &'a Value,
    ) -> PortFuture<'a, ()>;
    /// Requires the publishing actor's native action rights for a flow.
    fn authorize_flow(&self, h: &RequestContext, flow: &Value) -> veyndo_core::Result<()>;
    /// Compiles and caches the sandbox policy of a new environment.
    fn register_sandbox(&self, id: &str, wat: &str) -> veyndo_core::Result<()>;
}

/// What source-record imports need from the server: managed app record imports, product image intake, coupon configuration and the catalogue state.
pub trait ImportHost: Send + Sync {
    /// The shared state.
    fn core(&self) -> &veyndo_core::State;
    /// The catalogue state with its ports.
    fn catalog(&self) -> veyndo_catalog::ports::Catalog;
    /// Imports one managed app record into a reviewed destination package.
    fn import_record<'a>(
        &'a self,
        h: &'a RequestContext,
        id: &'a str,
        destination: &'a Value,
        digest: &'a str,
    ) -> PortFuture<'a, Value>;
    /// Compares one managed app record with its destination without writing.
    fn inspect_record<'a>(
        &'a self,
        h: &'a RequestContext,
        id: &'a str,
        destination: &'a Value,
        digest: &'a str,
    ) -> PortFuture<'a, (Value, Option<Value>)>;
    /// Stores an imported product image through the native asset owner.
    fn import_image<'a>(
        &'a self,
        h: &'a RequestContext,
        product: &'a str,
        id: &'a str,
        metadata: &'a Value,
        bytes: Vec<u8>,
    ) -> PortFuture<'a, Value>;
    /// Saves an imported coupon inactive and unreviewed through the native promotion owner.
    fn import_promotion<'a>(
        &'a self,
        h: &'a RequestContext,
        id: &'a str,
        data: &'a Value,
    ) -> PortFuture<'a, Value>;
}
