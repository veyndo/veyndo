//! Shop availability after identity derivation: paused shops keep merchant reads, archived and deleted shops are gone; settlement callbacks stay reachable. A shop that leaves this installation keeps merchant reads and nothing else; a callback for it is refused so that the provider calls again.
use crate::store::access_snapshot::live_status;
use veyndo_core::shop_scope::{header, tenant};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode};
use veyndo_kernel::verified_kernel;

/// A shop on its way to another installation, until its last copy here is deleted.
pub const LEAVING: [&str; 3] = ["leaving", "moving", "moved"];

/// Evaluate availability after identity derivation. Paused shops retain merchant GET access; deleted shops require restoration.
pub async fn admit(a: &State, h: &RequestContext, path: &str, method: &str) -> Result<bool> {
    if path.starts_with("/api/auth/")
        || path.starts_with("/api/platform/")
        || path.starts_with("/api/identity/")
        // The owner takes a move back or lets go of the shop while everything else is closed.
        || path == "/api/shop-moves"
        || path.starts_with("/api/shop-moves/")
        || path == "/api/capabilities"
        // Serve every shop; their handlers check the signature of the runner.
        || path == "/api/glass/quality/claim"
        || path == "/api/developer/runner/claim"
        || path == "/api/workspaces"
        || path == "/health"
        || path.starts_with("/assets/")
        || !["/api/", "/store-api/", "/ucp/", "/mcp", "/webhooks/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
    {
        return Ok(false);
    }
    let t = tenant(h)?;
    let status = if h.principal.tenant.as_deref() == Some(t.as_str()) && h.tenant_status.is_some() {
        h.tenant_status.clone()
    } else if let Some(access) = h
        .access
        .as_ref()
        .filter(|s| tenant(h).is_ok_and(|t| t == s.tenant))
    {
        access.status.clone()
    } else {
        live_status(a, &t).await?
    };
    let Some(status) = status else {
        return Err(Error(StatusCode::NOT_FOUND, "Shop not found".into()));
    };
    let read = (method == "GET"
        || method == "POST"
            && [
                "/api/search/product",
                "/api/search/order",
                "/api/merchant/quote",
            ]
            .contains(&path))
        && header(h, "x-rac-user").is_some()
        && path.starts_with("/api/");
    // Reconciliation callbacks for already-created payments must remain usable during suspension/trash.
    // Route exemption is availability only: the handler still verifies HMAC and original attempt identity.
    let settlement = method == "POST"
        && (path == "/store-api/payments/paypal/webhooks"
            || path
                .strip_prefix("/store-api/payment-providers/")
                .is_some_and(|tail| {
                    tail.strip_suffix("/webhooks")
                        .is_some_and(|id| !id.is_empty() && !id.contains('/'))
                }));
    let leaves = LEAVING.contains(&status.as_str());
    if !verified_kernel::shop_request_admissible(
        status == "active",
        status == "paused" || leaves,
        read,
        settlement && !leaves,
    ) {
        return Err(Error(
            if status == "archived" {
                StatusCode::GONE
            } else {
                StatusCode::SERVICE_UNAVAILABLE
            },
            if leaves {
                "This shop is moving to another installation; try again later".into()
            } else {
                "Shop is unavailable; contact the platform operator".into()
            },
        ));
    }
    Ok(true)
}
