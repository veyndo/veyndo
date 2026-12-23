//! What the app platform needs from the server: the shared state, its own execution limits, the record rules of bundled apps, the commerce side of an installation and the action handlers the server owns.
use crate::domain::package_swap::{Change, Offer};
use crate::service::limits::ServiceLimits;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_model::{Action, Entity};
use veyndo_core::document_merge::DocumentKind;
use veyndo_core::{RequestContext, Result, State};

/// The pending check of a record against the rules of its bundled app.
pub type RuleFuture<'a> = Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>>;

/// Rules a bundled app adds to its own managed records; every write passes them inside the write transaction.
pub trait RecordRules: Send + Sync {
    /// The stored form of a record input; apps without their own form return it unchanged.
    fn normalize(&self, m: &Manifest, v: &Value) -> Result<Value>;
    /// Checks record fields against the app's own shape before a proposal is bound; it reads nothing.
    fn check(&self, m: &Manifest, e: &Entity, fields: &Value) -> Result<()>;
    /// The nested format a planner must follow for the records of this app; null without one.
    fn planning_format(&self, m: &Manifest) -> Value;
    /// The kind of document the records of an entity are, which decides how a proposal merges with later edits.
    fn document(&self, _m: &Manifest, _e: &Entity) -> DocumentKind {
        DocumentKind::Record
    }
    /// What a person protected in a record stays when a machine (model, agent, integration) writes it: puts it
    /// back in `next`, removes protection the machine set itself, and names what it had changed.
    fn keep_protected(&self, m: &Manifest, saved: &Value, next: &mut Value) -> Vec<String>;
    /// Checks a normalized record input before it is written.
    fn validate<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        m: &'a Manifest,
        e: &'a Entity,
        v: &'a Value,
    ) -> RuleFuture<'a>;
}

/// What installing or switching an app needs from commerce, inside the package transaction.
pub trait CommerceInstall: Send + Sync {
    /// Takes the shop configuration lock, so that installs and settings writes keep one order.
    fn lock<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
    ) -> RuleFuture<'a>;
    /// Checks that flows survive a replaced package and installs the payment methods it brings.
    fn install<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        m: &'a Manifest,
    ) -> RuleFuture<'a>;
    /// Brings what an app registers outside of its package (price rules) in line with the package and its switch,
    /// inside the transaction that changes them. It may be repeated.
    fn settle<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        app: &'a str,
    ) -> RuleFuture<'a>;
    /// What callers of `old` lose when `new` answers instead, by the host's capability contracts; it reads nothing.
    fn swap_changes(&self, old: &Offer<'_>, new: &Offer<'_>) -> Vec<Change>;
}

/// The pending result of an action the server runs itself.
pub type ActionFuture<'a> = Pin<Box<dyn Future<Output = Result<Value>> + Send + 'a>>;
/// The pending local answer of a connected hosted app, if it has one.
pub type HostedFuture<'a> = Pin<Box<dyn Future<Output = Result<Option<Value>>> + Send + 'a>>;

/// The pending shop id of a newly created environment.
pub type EnvironmentFuture<'a> = Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>>;

/// One admitted app action whose handler the server owns.
pub struct HostCall<'a> {
    pub actor: &'a RequestContext,
    pub tenant: &'a str,
    pub manifest: &'a Manifest,
    pub action: &'a Action,
    pub entity: Option<&'a Entity>,
    pub input: &'a Value,
}

/// Action handlers that touch carts, files, payments or search stay with the server; the gateway admits the call first.
pub trait HostActions: Send + Sync {
    /// The local answer of a connected hosted app; `None` lets the declared handler run.
    fn hosted<'a>(&'a self, tenant: &'a str, app: &'a str, action: &'a str) -> HostedFuture<'a>;
    /// Runs a handler the platform does not own.
    fn run<'a>(&'a self, call: HostCall<'a>) -> ActionFuture<'a>;
    /// Admits an object a storefront visitor names in a surface context: their own customer or unit, a visible product or the current sales channel.
    fn visitor_object<'a>(
        &'a self,
        h: &'a RequestContext,
        key: &'a str,
        id: &'a str,
    ) -> RuleFuture<'a>;
    /// Removes the imported sources of an app after its service asked for it.
    fn purge_sources<'a>(&'a self, tenant: &'a str, app: &'a str, cursor: i64) -> RuleFuture<'a>;
    /// Clones the live shop into a personal preview environment of the actor and returns its shop id.
    fn create_preview<'a>(&'a self, h: &'a RequestContext, actor: &'a str)
    -> EnvironmentFuture<'a>;
}

/// The state of the app platform; it dereferences to the shared database and HTTP state.
#[derive(Clone)]
pub struct Platform {
    pub core: State,
    pub limits: Arc<ServiceLimits>,
    pub rules: &'static dyn RecordRules,
    pub commerce: &'static dyn CommerceInstall,
    pub actions: Arc<dyn HostActions>,
}
impl std::ops::Deref for Platform {
    type Target = State;
    fn deref(&self) -> &State {
        &self.core
    }
}

/// Installs a managed hosted app of the shop inside the caller's transaction, from the bundled packages of this process.
pub trait HostedInstall: Send + Sync {
    /// Installs or keeps the app `id` for the tenant.
    fn ensure<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        tenant: &'a str,
        id: &'a str,
    ) -> veyndo_core::PortFuture<'a, ()>;
}

/// What the app platform reads or writes at owners it may not depend on: customers (which reach apps through
/// their own dependencies) and the preview registry of the studio (which depends on apps).
pub trait Directory: Send + Sync {
    /// Whether a company or unit belongs to the shop and purchasing is active.
    fn purchasing_exists<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        kind: &'a str,
        id: &'a str,
    ) -> veyndo_core::PortFuture<'a, bool>;
    /// Whether the shop has the customer.
    fn customer_exists<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        id: &'a str,
    ) -> veyndo_core::PortFuture<'a, bool>;
    /// Keeps a personal preview environment for another hour.
    fn extend_preview<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        environment: &'a str,
    ) -> veyndo_core::PortFuture<'a, ()>;
    /// Whether the page verifier builds or measures a designed page of any shop; it does one piece of work at a time.
    fn page_check_in_hand<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
    ) -> veyndo_core::PortFuture<'a, bool>;
}

static DIRECTORY: std::sync::OnceLock<Box<dyn Directory>> = std::sync::OnceLock::new();

/// Registers the server's directory once at startup; a second registration is ignored.
pub fn install_directory(directory: Box<dyn Directory>) {
    let _ = DIRECTORY.set(directory);
}

/// The registered directory; unavailable in processes that did not register one.
pub fn directory() -> Result<&'static dyn Directory> {
    DIRECTORY.get().map(Box::as_ref).ok_or_else(|| {
        veyndo_core::Error(
            veyndo_core::StatusCode::SERVICE_UNAVAILABLE,
            "App directory unavailable".into(),
        )
    })
}

/// Idempotent answer or event to persist with the changed parcel.
pub enum BookingStep {
    Settled(Value),
    Changed(&'static str),
}

/// Shipping operations are supplied by the selected provider.
pub trait CarrierBooking: Send + Sync {
    fn transition(
        &self,
        parcel: &mut Value,
        reserve: bool,
        closed: bool,
        intent: &Value,
    ) -> veyndo_core::Result<BookingStep>;
}
static BOOKING: std::sync::OnceLock<Box<dyn CarrierBooking>> = std::sync::OnceLock::new();
pub fn install_booking(provider: Box<dyn CarrierBooking>) {
    let _ = BOOKING.set(provider);
}
pub(crate) fn booking() -> veyndo_core::Result<&'static dyn CarrierBooking> {
    BOOKING
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Carrier booking unavailable"))
}
#[test]
fn missing_booking_provider_refuses_shipping() {
    assert!(booking().is_err());
}
