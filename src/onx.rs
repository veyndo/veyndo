//! onX (Order Network eXchange) 1.0.0 MCP server over streamable HTTP: partner admission, the onX tool catalogue and JSON-RPC; tools call the owning operations.
use crate::foundation::App;
use crate::mcp::protocol::{self, RpcError};
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_platform::store::onx_partners;
use veyndo_core::document::{Raw, lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, Result, hash};
mod inbound;
mod mapping;
mod outbound;
mod tools;

/// The onX specification version this server implements.
pub(crate) const ONX_VERSION: &str = "1.0.0";

pub(crate) fn router() -> Router<App> {
    use veyndo_app_platform::http::onx_partners as partners;
    use veyndo_identity::route_policy::SecureRoutes;
    Router::new()
        .route(
            "/onx/mcp",
            post(serve).get(|| async { StatusCode::METHOD_NOT_ALLOWED }),
        )
        .secure_route(
            "/api/onx/partners",
            &[("GET", "team.manage"), ("POST", "team.manage")],
            axum::routing::get(partners::list).post(partners::create),
        )
        .secure_route(
            "/api/onx/partners/{id}",
            &[("PUT", "team.manage"), ("DELETE", "team.manage")],
            axum::routing::put(partners::update).delete(partners::revoke),
        )
        .secure_route(
            "/api/onx/partners/{id}/events",
            &[("GET", "team.manage")],
            axum::routing::get(partners::events),
        )
        .secure_route(
            "/api/onx/partners/{id}/events/{event}/redeliver",
            &[("POST", "team.manage")],
            post(partners::redeliver),
        )
}

/// The admitted partner of one onX request and the shop it acts in.
pub(crate) struct Partner {
    pub(crate) tenant: String,
    pub(crate) id: String,
    pub(crate) capabilities: Vec<String>,
    pub(crate) sales_channel_id: Option<String>,
    pub(crate) locale: Option<String>,
}
impl Partner {
    pub(crate) fn may(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }
}

/// Admits only an active partner's own integration key; a personal session or an app key is not a partner.
async fn partner(a: &App, h: &RequestContext) -> Result<Partner> {
    let token = header(h, "authorization")
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or(Error(
            StatusCode::UNAUTHORIZED,
            "onX partner key required".into(),
        ))?;
    if h.principal.personal_session || h.principal.app.is_some() {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "onX requires a partner key from Studio → onX partners".into(),
        ));
    }
    let tenant = crate::foundation::merchant(a, h)?;
    let row = onx_partners::by_credential(&a.core, &tenant, &hash(token))
        .await?
        .ok_or(Error(
            StatusCode::FORBIDDEN,
            "This key belongs to no onX partner of this shop".into(),
        ))?;
    if !row.active {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "This onX partner is paused or revoked".into(),
        ));
    }
    Ok(Partner {
        tenant,
        id: row.id,
        capabilities: view(&row.capabilities),
        sales_channel_id: row.sales_channel_id,
        locale: row.locale,
    })
}

/// The request parameters this endpoint reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RpcRequest {
    #[serde(deserialize_with = "lenient")]
    params: Raw<RpcParams>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RpcParams {
    protocol_version: Value,
}

/// One JSON-RPC request of a partner.
pub(crate) async fn serve(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Response {
    let (id, method) = match protocol::envelope(&v) {
        Ok(request) => request,
        Err(error) => return Json(error.response(Value::Null)).into_response(),
    };
    let partner = match partner(&a, &h).await {
        Ok(partner) => partner,
        Err(error) => return error.into_response(),
    };
    if v.get("id").is_none() {
        return StatusCode::ACCEPTED.into_response();
    }
    let request: RpcRequest = view(&v);
    let result = match method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": if request.params.protocol_version == "2025-11-25" { "2025-11-25" } else { "2026-07-28" },
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "veyndo-onx", "version": env!("CARGO_PKG_VERSION")},
            "instructions": format!("onX (Order Network eXchange) {ONX_VERSION}. Money is a decimal number in the order currency; captured orders need per-line tax in customFields veyndo:taxRate and veyndo:taxAmount unless orderTax is 0. x-veyndo-get-events and x-veyndo-ack-events deliver this partner's subscribed order events."),
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::list(&partner)})),
        "tools/call" => tools::call(&a, &h, &partner, &request.params.raw).await,
        _ => Err(RpcError::method()),
    };
    Json(match result {
        Ok(r) => json!({"jsonrpc":"2.0","id":id,"result":r}),
        Err(e) => e.response(id),
    })
    .into_response()
}
