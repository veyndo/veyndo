//! HTTP transport registry; domain behavior lives in dedicated modules.
use crate::agent::model_providers;
use crate::agent::semantic_search;
use crate::auth::SecureRoutes;
use crate::cart_routes::add_items;
use crate::cart_routes::create_cart;
use crate::cart_routes::edit_cart;
use crate::cart_routes::get_cart;
use crate::cart_routes::place_order;
use crate::cart_routes::preview_cart;
use crate::catalog_routes::catalog_request;
use crate::catalog_routes::health;
use crate::customer::login;
use crate::extensions::activate_extension;
use crate::extensions::admin_catalog;
use crate::extensions::extension_state;
use crate::foundation::App;
use crate::localization::context_info;
use crate::localization::preview_quote;
use crate::order_routes::orders;
use crate::proposal_routes::{agent_apply, agent_merge};
use crate::studio::merchant_overview;
use crate::studio::track_channels;
use crate::{
    accounts, agent_gateway, agent_runs, api_v1, apps, assets, auth, brand_redirect,
    business_packages, categories, checkout, checkout_handoff, cognition, commerce, currencies,
    developer, documents, feeds, graphql, history, legal, marketing, mcp, operations, page_shell,
    payments, performance, platform, relocation, security_headers, sharing, shop_domains, staging,
    storefront_pages, studio, translations, ucp,
};
use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use axum::routing::post;
use veyndo_core::http_limits;
use veyndo_core::observability;
use veyndo_intelligence::http::agents::chat as merchant_chat;
use veyndo_intelligence::http::agents::conversation;
use veyndo_intelligence::http::agents::conversation_list as conversations;
use veyndo_intelligence::http::agents::knowledge_graph;
use veyndo_intelligence::http::agents::knowledge_status;
use veyndo_intelligence::http::agents::reindex;
use veyndo_intelligence::http::experience::forget_personalization;
use veyndo_intelligence::http::experience::personalization;
use veyndo_intelligence::http::experience::policy_stats;
use veyndo_studio::http::proposals::agent_plan;
use veyndo_studio::http::proposals::tasks;
mod http_profile;
pub(crate) use http_profile::api_host;
/// Routers that the owning modules build themselves.
fn modules() -> Router<App> {
    Router::new()
        .merge(auth::entry_router())
        .route("/products/{id}", get(storefront_pages::product_page))
        .route(
            "/products/{id}/{slug}",
            get(storefront_pages::product_page_slug),
        )
        .merge(platform::router())
        .merge(relocation::router())
        .merge(commerce::catalog_intake::router())
        .merge(shop_domains::frontends::router())
        .merge(currencies::router())
        .merge(translations::router())
        .merge(apps::app_router())
        .merge(apps::site_builder::router())
        .merge(checkout_handoff::router())
        .merge(graphql::router())
        .route(mcp::poppy::PATH, get(mcp::poppy::discovery))
        .merge(agent_gateway::router())
        .merge(commerce::supply_proposal::router())
        .merge(documents::router())
        .merge(staging::router())
        .merge(studio::personal::router())
        .merge(studio::reports::router())
        .merge(developer::router())
        .merge(sharing::router())
        .merge(business_packages::router())
        .merge(accounts::router())
        .merge(legal::router())
        .merge(operations::router())
        .merge(crate::modular_commerce::router())
        .merge(history::router())
        .merge(assets::router())
        .merge(categories::router())
        .merge(feeds::router())
        .merge(crate::extensibility::router())
        .merge(commerce::product_admin_router())
        .merge(marketing::router())
        .merge(crate::project::optional_routers())
        .merge(payments::payment_router())
        .merge(cognition::cognition_router())
        .merge(agent_runs::router())
}
/// Channel settings, the outbox retry, health, sign-in and the workspace.
fn workspace_routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/channels/{channel}",
            &[("GET", "settings.read"), ("PUT", "settings.write")],
            get(commerce::get_scope)
                .put(commerce::save_scope)
                .layer(axum::extract::DefaultBodyLimit::max(
                    http_limits::SETTINGS_BYTES,
                ))
                .layer(axum::middleware::from_fn(http_limits::settings_errors)),
        )
        .secure_route(
            "/api/merchant/commerce/methods/{area}/{id}/dependencies",
            &[("GET", "settings.read")],
            get(commerce::method_dependencies),
        )
        .secure_route(
            "/api/merchant/health",
            &[("GET", "overview.read")],
            get(veyndo_studio::http::shop_health::health),
        )
        .secure_route(
            "/api/runtime/outbox/quarantine",
            &[("GET", "settings.read")],
            get(veyndo_studio::http::outbox::quarantine),
        )
        .secure_route(
            "/api/runtime/outbox/{id}/retry",
            &[("POST", "settings.write")],
            post(veyndo_studio::http::outbox::retry),
        )
        .route(
            "/release/status",
            get(crate::modular_commerce::public_release_status_http),
        )
        .secure_route(
            "/api/auth/register",
            &[("POST", "public")],
            post(auth::register_user),
        )
        .secure_route(
            "/api/auth/login",
            &[("POST", "public")],
            post(auth::user_login),
        )
        .secure_route(
            "/api/auth/session",
            &[("GET", "read")],
            get(auth::user_session),
        )
        .secure_route(
            "/api/auth/logout",
            &[("POST", "read")],
            post(auth::user_logout),
        )
        .secure_route("/api/auth/access", &[("GET", "read")], get(auth::access))
        .secure_route(
            "/api/auth/sessions",
            &[("GET", "read")],
            get(auth::sessions),
        )
        .secure_route(
            "/api/auth/sessions/{id}",
            &[("DELETE", "read")],
            axum::routing::delete(auth::revoke_session),
        )
        .secure_route(
            "/api/workspace/invitations/{id}",
            &[("DELETE", "team.manage")],
            axum::routing::delete(auth::revoke_invite),
        )
        .secure_route(
            "/api/auth/accept",
            &[("POST", "public")],
            post(auth::accept_invite),
        )
        .secure_route(
            "/api/workspaces",
            &[("POST", "read")],
            post(auth::create_workspace),
        )
        .secure_route(
            "/api/workspace/members",
            &[("GET", "team.manage")],
            get(auth::members),
        )
        .secure_route(
            "/api/workspace/integrations",
            &[("GET", "team.manage"), ("POST", "team.manage")],
            get(auth::integration_list).post(auth::integration_create),
        )
        .secure_route(
            "/api/workspace/integrations/{id}",
            &[("DELETE", "team.manage")],
            axum::routing::delete(auth::integration_revoke),
        )
        .secure_route(
            "/api/workspace/members/{id}",
            &[("PUT", "team.manage")],
            axum::routing::put(auth::update_member),
        )
        .secure_route(
            "/api/workspace/invitations",
            &[("POST", "team.manage")],
            post(auth::invite_user),
        )
}
/// Storefront catalogue, cart and checkout, and the merchant side of commerce.
fn commerce_routes() -> Router<App> {
    Router::new()
        .route("/store-api/context", get(context_info))
        .route("/store-api/countries", get(commerce::country_catalogue))
        .secure_route(
            "/api/merchant/overview",
            &[("GET", "read")],
            get(merchant_overview),
        )
        .secure_route(
            "/api/merchant/quote",
            &[("POST", "catalog.read")],
            post(preview_quote),
        )
        .secure_route(
            "/api/capabilities",
            &[("GET", "public")],
            get(crate::capabilities::capabilities),
        )
        .route("/store-api/product", post(catalog_request))
        .route(
            "/store-api/product/{id}",
            get(commerce::product_detail).post(commerce::product_detail),
        )
        .route(
            "/store-api/product/{id}/reviews",
            post(veyndo_catalog::http::reviews::submit),
        )
        .route("/store-api/checkout/options", get(commerce::options))
        .merge(checkout::router())
        .route(
            "/store-api/checkout/context",
            axum::routing::put(commerce::select_checkout),
        )
        .secure_route(
            "/api/merchant/commerce",
            &[("GET", "settings.read"), ("PUT", "settings.write")],
            get(commerce::merchant_config)
                .put(commerce::save_config)
                .layer(axum::extract::DefaultBodyLimit::max(
                    http_limits::SETTINGS_BYTES,
                ))
                .layer(axum::middleware::from_fn(http_limits::settings_errors)),
        )
        .secure_route(
            "/api/merchant/reviews/{id}",
            &[("PUT", "catalog.write")],
            axum::routing::put(veyndo_catalog::http::reviews::moderate),
        )
        .secure_route(
            "/api/merchant/orders/{id}/transition",
            &[("POST", "orders.write")],
            post(commerce::transition_order),
        )
        .route(
            "/store-api/checkout/cart",
            get(get_cart).post(create_cart).put(edit_cart),
        )
        .route("/store-api/checkout/cart/line-item", post(add_items))
        .route("/store-api/checkout/cart/preview", post(preview_cart))
        .route("/store-api/checkout/order", post(place_order))
        .route("/store-api/account/login", post(login))
        .secure_route(
            "/api/merchant/products/{id}",
            &[("GET", "catalog.read"), ("PUT", "catalog.write")],
            get(commerce::product_editor).put(commerce::edit_product),
        )
        .secure_route(
            "/api/search/product",
            &[("POST", "catalog.read")],
            post(admin_catalog),
        )
        .secure_route(
            "/api/search/order",
            &[("POST", "orders.read")],
            post(orders),
        )
}
/// Assistant, knowledge, personalization, extensions and the agent protocols.
fn assistant_routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/agent/plan",
            &[("POST", "assistant.use")],
            post(agent_plan),
        )
        .secure_route(
            "/api/agent/providers",
            &[("GET", "read")],
            get(model_providers),
        )
        .secure_route(
            "/api/agent/chat",
            &[("POST", "assistant.use")],
            post(merchant_chat),
        )
        .secure_route(
            "/api/agent/conversations",
            &[("GET", "assistant.use")],
            get(conversations),
        )
        .secure_route(
            "/api/agent/conversations/{id}",
            &[("GET", "assistant.use")],
            get(conversation),
        )
        .secure_route(
            "/api/knowledge",
            &[("GET", "knowledge.read")],
            get(knowledge_graph),
        )
        .secure_route(
            "/api/knowledge/status",
            &[("GET", "knowledge.read")],
            get(knowledge_status),
        )
        .secure_route(
            "/api/knowledge/search",
            &[("POST", "knowledge.read")],
            post(semantic_search),
        )
        .secure_route(
            "/api/knowledge/reindex",
            &[("POST", "knowledge.write")],
            post(reindex),
        )
        .secure_route("/api/agent/tasks", &[("GET", "assistant.use")], get(tasks))
        .secure_route(
            "/api/agent/tasks/{id}/apply",
            &[("POST", "catalog.write")],
            post(agent_apply),
        )
        .secure_route(
            "/api/agent/tasks/{id}/merge",
            &[("POST", "assistant.use")],
            post(agent_merge),
        )
        .secure_route(
            "/api/policy",
            &[("GET", "knowledge.read")],
            get(policy_stats),
        )
        .secure_route(
            "/api/experience",
            &[("POST", "public")],
            post(crate::experience::experience),
        )
        .route("/store-api/personalization/events", post(personalization))
        .route(
            "/store-api/personalization",
            axum::routing::delete(forget_personalization),
        )
        .secure_route(
            "/api/concierge",
            &[("POST", "public")],
            post(crate::concierge::concierge),
        )
        .secure_route(
            "/api/runtime",
            &[("GET", "settings.read")],
            get(veyndo_studio::http::outbox::runtime),
        )
        .secure_route(
            "/api/extensions/activate",
            &[("POST", "apps.manage")],
            post(activate_extension),
        )
        .secure_route(
            "/api/extensions",
            &[("GET", "apps.manage")],
            get(extension_state),
        )
        .route(
            "/mcp",
            post(crate::mcp::mcp).get(|| async { StatusCode::METHOD_NOT_ALLOWED }),
        )
        .merge(ucp::ucp_router())
        .merge(crate::acp::router())
        .merge(crate::onx::router())
}
pub(crate) fn router(a: App) -> Router {
    let served = layered(a);
    // `/graphql` is rewritten before routing, so it passes every layer as the Store API endpoint it serves.
    // `/v1/...` is translated in front of the same router: each v1 route runs the existing route it names.
    api_v1::front(tower::ServiceExt::map_request(
        served,
        graphql::alias as fn(axum::extract::Request) -> axum::extract::Request,
    ))
}
/// Every route inside the shared layers, from the outermost (logging) to the response cache.
fn layered(a: App) -> Router {
    Router::new()
        .merge(modules())
        .merge(workspace_routes())
        .merge(commerce_routes())
        .merge(assistant_routes())
        .fallback(page_shell::assets)
        .layer(axum::middleware::from_fn(crate::project::route_gate))
        .layer(axum::extract::DefaultBodyLimit::max(64 * 1024))
        // Inside authentication: a replayed v1 POST is keyed by the shop and the caller's credentials.
        .layer(axum::middleware::from_fn_with_state(
            a.clone(),
            api_v1::replay,
        ))
        .layer(axum::middleware::from_fn_with_state(
            a.clone(),
            performance::public_cache::serve,
        ))
        .layer(axum::middleware::from_fn(performance::memoize))
        .layer(axum::middleware::from_fn_with_state(
            a.clone(),
            shop_domains::frontends::serve,
        ))
        .layer(axum::middleware::from_fn_with_state(
            a.clone(),
            track_channels,
        ))
        .layer(axum::middleware::from_fn_with_state(
            a.clone(),
            auth::authenticate,
        ))
        .layer(axum::middleware::from_fn_with_state(
            a.core.clone(),
            auth::browser::apply,
        ))
        .layer(axum::middleware::from_fn_with_state(
            a.core.clone(),
            accounts::browser::apply,
        ))
        .layer(axum::middleware::from_fn(performance::delivery::classify))
        // Process health has no shop or identity dependency, including on minimal builds,
        // while still enforcing host-to-tenant resolution and unknown-shop checks.
        .route("/health", get(health))
        .layer(axum::middleware::from_fn_with_state(
            a.clone(),
            shop_domains::resolve,
        ))
        .layer(performance::delivery::compression())
        .layer(axum::middleware::from_fn(security_headers::apply))
        .layer(axum::middleware::from_fn(brand_redirect::apply))
        .layer(axum::middleware::from_fn(http_profile::admit))
        // Outermost after logging: a listed anonymous read answers its preflight before profile/brand routing.
        .layer(axum::middleware::from_fn(crate::browser_reads::apply))
        .layer(axum::middleware::from_fn(observability::request))
        .with_state(a)
}
