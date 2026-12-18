//! Host HTTP routes uniting PostgreSQL-backed modular commerce primitives (models, agreements, capacities, entitlements, rentals, metered usage, settlement splits, reconciliation, live TaskSpecs, design plans, handover and release checks).
mod experiences;
mod handover;
mod task_dispatch;
use crate::auth::SecureRoutes;
use crate::foundation::{App, merchant};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
pub(crate) use task_dispatch::live_surface;
use veyndo_core::document::lenient;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::tenant;
use veyndo_core::{Error, Result, StatusCode, bad, uid};
use veyndo_host::composition::{ModelDefinition, ModelLock, ModelRegistry, compile_model};
mod offers;
pub(crate) use offers::bind_checkout_obligations;
use offers::{
    accept_quote_http, decode, issue_quote, list_offers_http, merchant_accept, merchant_actor,
    publish_offer, publish_offer_http, quote_http, store_accept_http, store_quote_http,
    store_receipt_http,
};
use veyndo_orders::store::commercial_quotes as quote_store;

use veyndo_core::conflict;

use veyndo_host::profile::BusinessModelProfile;
use veyndo_host::tasks::SurfaceChannel;
use veyndo_host::templates::TemplateCatalog;
use veyndo_inventory::store::allocations as cap_store;
use veyndo_orders::domain::obligations::{FulfilmentKind, Obligation, ObligationState};
use veyndo_orders::domain::reconciliation::ReconciliationPlan;
use veyndo_orders::store::commerce_models as order_store;
use veyndo_payments::domain::payouts::SettlementSplit;
use veyndo_payments::domain::subscriptions::{Outcome as CycleOutcome, entitlement_directive};
use veyndo_payments::store::settlement_splits as split_store;
use veyndo_pricing::domain::metering::UsageTariff;
use veyndo_pricing::domain::offer::SubjectRef;
use veyndo_pricing::store::metering as meter_store;

mod capacity;
use capacity::{exec_release_capacity, exec_reserve_capacity, exec_upsert_pool, public_hold_id};
mod entitlements;
use entitlements::{exec_grant_entitlement, exec_transition_entitlement};
mod rentals;
use rentals::{exec_create_rental, exec_transition_rental};
mod metering;
use metering::{exec_rate_metering, exec_record_metering};
mod settlement;
use settlement::{exec_reconcile_order, exec_record_split, exec_refund_split, exec_release_payout};
mod agreements;
use agreements::{
    CompileModelReq, checked_lock, exec_bind_agreement, exec_compile_models, exec_settle_agreement,
    publish_models,
};
mod fulfilment;
use fulfilment::apply_obligations;
mod bindings;
mod status;
pub(crate) use bindings::{CAPABILITIES, buyer_operation, invoke_capability, permission, schema};
mod surfaces;
use surfaces::{
    DiscoverQuery, exec_discover_tools, load_builtin_profile, parse_channel, profile_installed,
    resolve_profile_for_tenant,
};
/// Mount all modular commerce routes with explicit RBAC guards.
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/offers/publish",
            &[("POST", "settings.write")],
            post(publish_offer_http),
        )
        .secure_route(
            "/api/merchant/commerce/offers/quote",
            &[("POST", "orders.write")],
            post(quote_http),
        )
        .secure_route(
            "/api/merchant/commerce/quotes/accept",
            &[("POST", "orders.write")],
            post(accept_quote_http),
        )
        .route("/store-api/commerce/offers", get(list_offers_http))
        .route("/store-api/commerce/offers/quote", post(store_quote_http))
        .route("/store-api/commerce/quotes/accept", post(store_accept_http))
        .route(
            "/store-api/commerce/quotes/receipt",
            post(store_receipt_http),
        )
        .secure_route(
            "/api/merchant/commerce/design/plan",
            &[("POST", "settings.read")],
            post(experiences::plan),
        )
        .route(
            "/store-api/commerce/experience/{profile}",
            get(experiences::live),
        )
        .secure_route(
            "/api/merchant/commerce/design/preview",
            &[("POST", "channels.manage")],
            post(experiences::preview).layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .secure_route(
            "/api/merchant/commerce/design/preview/{revision}",
            &[("GET", "channels.manage")],
            get(experiences::private),
        )
        .secure_route(
            "/api/merchant/commerce/design/review/{revision}",
            &[("GET", "channels.manage")],
            get(experiences::review),
        )
        .secure_route(
            "/api/merchant/commerce/design/approve",
            &[("POST", "channels.manage")],
            post(experiences::approve).layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .secure_route(
            "/api/merchant/commerce/design/rollback",
            &[("POST", "channels.manage")],
            post(experiences::rollback),
        )
        .secure_route(
            "/api/merchant/commerce/design/publish",
            &[("POST", "channels.manage")],
            post(experiences::publish),
        )
        .secure_route(
            "/api/merchant/commerce/handover/export",
            &[("POST", "settings.write")],
            post(handover::export),
        )
        .secure_route(
            "/api/merchant/commerce/handover/import",
            &[("POST", "settings.write")],
            post(handover::import).layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .merge(agreements::routes())
        .merge(capacity::routes())
        .merge(entitlements::routes())
        .merge(rentals::routes())
        .merge(metering::routes())
        .merge(settlement::routes())
        .merge(surfaces::routes())
        .merge(status::routes())
}
