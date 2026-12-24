//! HTTP/MCP rights for merchant CRM, fulfillment and company settings.
use super::{
    addresses, company_public, customer_create, customer_lookup, customers, grid_plan, imports,
    manual_orders, orders, receipts, workflow,
};
use crate::auth::SecureRoutes;
use crate::commerce;
use crate::foundation::App;
use axum::Router;
use axum::routing::get;
use axum::routing::post;
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/imports/inspect",
            &[("POST", "apps.manage")],
            post(imports::inspect_route),
        )
        .secure_route(
            "/api/merchant/imports",
            &[("POST", "apps.manage")],
            post(imports::route).layer(axum::extract::DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .secure_route(
            "/api/merchant/grid/plan",
            &[("POST", "assistant.use")],
            post(grid_plan::plan),
        )
        .secure_route(
            "/api/merchant/customers/create-context",
            &[("GET", "customers.write")],
            get(customer_create::context),
        )
        .secure_route(
            "/api/merchant/customers/lookup",
            &[("GET", "customers.read")],
            get(customer_lookup::lookup),
        )
        .secure_route(
            "/api/settings/master-data",
            &[("GET", "settings.read"), ("PUT", "settings.write")],
            get(veyndo_orders::http::company::get).put(veyndo_orders::http::company::put),
        )
        .secure_route(
            "/api/settings/master-data/channels/{id}",
            &[("GET", "settings.read"), ("PUT", "settings.write")],
            get(veyndo_orders::http::company::get_channel)
                .put(veyndo_orders::http::company::put_channel),
        )
        .secure_route(
            "/api/settings/company-logo",
            &[("POST", "settings.write")],
            post(veyndo_orders::http::company_logo::upload),
        )
        .secure_route(
            "/api/settings/company-logo/{id}",
            &[("GET", "settings.read")],
            get(veyndo_orders::http::company_logo::preview),
        )
        .route("/store-api/company", get(company_public::get))
        .route(
            "/store-api/company-logo/{id}",
            get(veyndo_orders::http::company_logo::public),
        )
        .secure_route(
            "/api/merchant/order-state-machine",
            &[("GET", "orders.read"), ("PUT", "settings.write")],
            get(workflow::get).put(workflow::save),
        )
        .secure_route(
            "/api/merchant/customer-groups",
            &[("GET", "settings.read")],
            get(commerce::groups),
        )
        .secure_route(
            "/api/merchant/customers",
            &[("GET", "customers.read"), ("POST", "customers.write")],
            get(customers::list).post(customer_create::create),
        )
        .secure_route(
            "/api/merchant/customers/{email}/addresses",
            &[("GET", "customers.read"), ("POST", "customers.write")],
            get(addresses::list).post(addresses::create),
        )
        .secure_route(
            "/api/merchant/customers/{email}/addresses/{id}",
            &[("PUT", "customers.write"), ("DELETE", "customers.write")],
            axum::routing::put(addresses::save).delete(addresses::remove),
        )
        .secure_route(
            "/api/merchant/customers/{email}",
            &[
                ("GET", "customers.read"),
                ("PUT", "customers.write"),
                ("DELETE", "customers.write"),
            ],
            get(customers::detail)
                .put(customers::save)
                .delete(veyndo_customers::http::merchant_crm::erase),
        )
        .secure_route(
            "/api/merchant/order-drafts/{operation}",
            &[("POST", "orders.write")],
            post(manual_orders::route),
        )
        .secure_route(
            "/api/merchant/orders",
            &[("GET", "orders.read")],
            get(orders::list),
        )
        .secure_route(
            "/api/merchant/orders/{id}",
            &[("GET", "orders.read")],
            get(orders::detail),
        )
        .secure_route(
            "/api/merchant/orders/{id}/deliveries/split",
            &[("POST", "orders.write")],
            post(commerce::split_delivery),
        )
        .secure_route(
            "/api/merchant/orders/{id}/notes",
            &[("POST", "orders.write")],
            post(orders::note),
        )
        .secure_route(
            "/api/merchant/orders/{id}/receipts",
            &[("GET", "documents.read"), ("POST", "documents.create")],
            get(receipts::list).post(receipts::create),
        )
        .secure_route(
            "/api/merchant/receipts/settings",
            &[("GET", "settings.read"), ("PUT", "settings.write")],
            get(receipts::settings).put(receipts::save_settings),
        )
        .secure_route(
            "/api/merchant/receipts/{id}/pdf",
            &[("GET", "documents.read")],
            get(receipts::pdf),
        )
        .layer(axum::extract::DefaultBodyLimit::max(
            2 * 1024 * 1024 + 65536,
        ))
}
