//! Who calls: resolves merchant credentials, customer sessions, linked agents and visitors to the kernel principal and role the EIS dispatcher enforces, and decides whose entitlements a storefront caller reads.
use crate::auth::{allowed, permit};
use crate::foundation::App;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{header, tenant};
use veyndo_core::{Error, Result, StatusCode};
use veyndo_kernel::eis::buyer::{BUYER, BUYER_VERBS, GUEST, GUEST_PRINCIPAL, GUEST_VERBS};
use veyndo_kernel::eis::normalize_eis_verb_name;
use veyndo_orders::store::commerce_models::{self, StoredEntitlement};
use veyndo_orders::store::payment_ledger::order_cart_id;

/// The kernel principal and role a request acts with.
pub(crate) struct Actor {
    pub(crate) principal: String,
    pub(crate) role: String,
}

/// The merchant permission each EIS verb needs.
pub(crate) fn permission(verb: &str) -> &'static str {
    match verb {
        "inspect_project_lock" => "settings.read",
        "discover_offers" | "inspect_action_space" | "read_ledger_statement" => "orders.read",
        "approve_mandate_action" => "b2b.manage",
        _ => "orders.write",
    }
}

/// Whether a verb (or tool name) only reads; a dynamic evaluator tool writes a quote.
pub(crate) fn reads(verb: &str) -> bool {
    matches!(
        normalize_eis_verb_name(verb),
        Some(
            "inspect_project_lock"
                | "discover_offers"
                | "inspect_action_space"
                | "read_ledger_statement"
        )
    )
}

/// Decisions of one person for one side of an agreement. A merchant credential takes them only as itself: it is the
/// seller, so what it accepted or approved in another name would be its own word.
fn is_personal(verb: &str) -> bool {
    matches!(
        normalize_eis_verb_name(verb),
        Some("propose_amendment" | "accept_amendment" | "approve_mandate_action")
    )
}

/// The principal a request names, in its body or query before its `x-principal-id` header; `@self` names nobody.
fn named<'a>(h: &'a RequestContext, explicit: Option<&'a str>) -> Option<&'a str> {
    [explicit, header(h, "x-principal-id")]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|name| !name.is_empty() && *name != "@self")
}

/// The signed-in merchant user; a credential without a user acts as `operator`.
pub(crate) fn own(h: &RequestContext) -> &str {
    h.principal
        .user
        .as_deref()
        .map(str::trim)
        .filter(|user| !user.is_empty())
        .unwrap_or("operator")
}

/// A merchant acts as itself. Writing for another principal or in another role needs the right that sets up mandates, reading needs `orders.read`.
pub(crate) fn merchant(
    h: &RequestContext,
    explicit: Option<&str>,
    role: Option<&str>,
    verb: &str,
) -> Result<Actor> {
    let principal = named(h, explicit).unwrap_or(own(h));
    let role = role
        .map(str::trim)
        .filter(|role| !role.is_empty())
        .unwrap_or("merchant");
    if principal != own(h) || role != "merchant" {
        if is_personal(verb) {
            return Err(Error(
                StatusCode::FORBIDDEN,
                format!("A merchant credential uses '{verb}' only as itself"),
            ));
        }
        permit(
            h,
            if reads(verb) {
                "orders.read"
            } else {
                "settings.write"
            },
        )?;
    }
    Ok(Actor {
        principal: principal.into(),
        role: role.into(),
    })
}

/// A storefront caller: a signed-in customer or their linked agent as their own principal, a merchant server that may act for a customer, or a visitor as the shared guest principal.
pub(crate) async fn storefront(
    a: &App,
    h: &RequestContext,
    explicit: Option<&str>,
    verb: &str,
) -> Result<Actor> {
    let named = named(h, explicit);
    let account = customer(a, h, Some(verb)).await?;
    if let Some(account) = &account {
        let own = kernel_principal(a, h, account)
            .await?
            .unwrap_or_else(|| format!("principal:{account}"));
        if named.is_none_or(|name| name == own) {
            return Ok(Actor {
                principal: own,
                role: BUYER.into(),
            });
        }
    }
    if veyndo_identity::merchant(h).is_ok() && (named.is_some() || allowed(h, permission(verb))) {
        permit(h, permission(verb))?;
        if is_personal(verb) {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "Only the customer's own login answers a proposal for the customer".into(),
            ));
        }
        return Ok(Actor {
            role: BUYER.into(),
            ..merchant(h, explicit, None, verb)?
        });
    }
    if account.is_some() {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "A customer acts only as their own principal".into(),
        ));
    }
    if named.is_some() {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Naming a principal needs a signed-in customer or a merchant credential".into(),
        ));
    }
    Ok(Actor {
        principal: GUEST_PRINCIPAL.into(),
        role: GUEST.into(),
    })
}

/// The verbs an MCP client without merchant credential is offered: a customer once the shop knows their principal, a visitor once the shop gave the guest principal a mandate. The call itself decides again.
pub(crate) async fn offered_verbs(a: &App, h: &RequestContext) -> Result<Vec<&'static str>> {
    if named(h, None).is_some() {
        return Ok(BUYER_VERBS.to_vec());
    }
    match customer(a, h, None).await {
        Ok(Some(account)) => match kernel_principal(a, h, &account).await {
            Ok(Some(_)) => Ok(BUYER_VERBS
                .into_iter()
                .filter(|verb| h.agent_link.is_none() || link_may(h, verb).is_ok())
                .collect()),
            Ok(None) => Ok(Vec::new()),
            // The shop gave this account's principal to another party: no kernel verbs, every other tool stays.
            Err(error) if error.0 == StatusCode::FORBIDDEN => Ok(Vec::new()),
            Err(error) => Err(error),
        },
        Ok(None) => {
            let mandates = crate::modular_commerce::kernel_store_for_app(a)
                .list_mandates(&tenant(h)?, Some(GUEST_PRINCIPAL))
                .await
                .map_err(crate::modular_commerce::map_kernel_err)?;
            Ok(if mandates.iter().any(|mandate| mandate.active) {
                GUEST_VERBS.to_vec()
            } else {
                Vec::new()
            })
        }
        Err(error) if error.0 == StatusCode::UNAUTHORIZED => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

async fn kernel_principal(a: &App, h: &RequestContext, account: &str) -> Result<Option<String>> {
    crate::modular_commerce::kernel_store_for_app(a)
        .principal_of_party(&tenant(h)?, account)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)
}

/// The stable account ID of the signed-in customer, or of the shopper whose linked agent calls; `None` without such a credential, an error for an expired one.
async fn customer(a: &App, h: &RequestContext, verb: Option<&str>) -> Result<Option<String>> {
    if let Some(link) = &h.agent_link {
        if let Some(verb) = verb {
            link_may(h, verb)?;
        }
        return Ok(Some(link.customer_id.clone()));
    }
    if h.checkout_buyer.is_none() && token(h, "x-customer-token").is_none() {
        return Ok(None);
    }
    let (t, email) = crate::accounts::identity(a, h).await?;
    veyndo_customers::store::purchase_customers::id_by_email(&a.db, &t, &email)
        .await?
        .map(Some)
        .ok_or(Error(
            StatusCode::UNAUTHORIZED,
            "Customer login required".into(),
        ))
}

/// A linked agent uses EIS within its granted scopes. It never commits or attests: purchases under a link run through `checkout.complete`, which applies the shopper's spending limits.
fn link_may(h: &RequestContext, verb: &str) -> Result<()> {
    let scope = match verb {
        "discover_offers" => "catalog",
        "reserve_allocation" | "request_quote" => "cart",
        "inspect_action_space" | "read_ledger_statement" => "orders",
        _ => {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "A linked agent completes purchases with checkout.complete".into(),
            ));
        }
    };
    if h.agent_link.as_ref().is_some_and(|link| link.grants(scope)) {
        return Ok(());
    }
    Err(Error(
        StatusCode::FORBIDDEN,
        format!("agent_scope_required: {scope}"),
    ))
}

fn token<'a>(h: &'a RequestContext, name: &str) -> Option<&'a str> {
    header(h, name).filter(|value| !value.trim().is_empty())
}

/// What a path value names once the caller has proven it.
enum Proven {
    Holder,
    Cart,
    Order,
}

/// The entitlements behind `id` that the caller may read: a merchant with `orders.read` any holder's; a cart or order proven by its cart token; a signed-in customer their own and those of their orders. Anything else is answered like an unknown ID.
pub(crate) async fn entitlements(
    a: &App,
    h: &RequestContext,
    id: &str,
) -> Result<Vec<StoredEntitlement>> {
    let t = tenant(h)?;
    let proven = proven(a, h, &t, id).await?.ok_or(Error(
        StatusCode::NOT_FOUND,
        "Entitlements not found".into(),
    ))?;
    let mut tx = a.core.db.begin().await?;
    match proven {
        Proven::Holder => commerce_models::list_entitlements_for_holder(&mut tx, &t, id).await,
        Proven::Cart => commerce_models::list_entitlements_for_cart(&mut tx, &t, id).await,
        Proven::Order => commerce_models::list_entitlements_for_order(&mut tx, &t, id).await,
    }
}

async fn proven(a: &App, h: &RequestContext, t: &str, id: &str) -> Result<Option<Proven>> {
    let merchant = veyndo_identity::merchant(h).is_ok();
    if merchant && allowed(h, "orders.read") {
        return Ok(Some(Proven::Holder));
    }
    let proof = token(h, "sw-context-token");
    if let Some(proof) = proof {
        if proves(a, t, id, proof).await? {
            return Ok(Some(Proven::Cart));
        }
        if let Some(cart) = order_cart_id(&a.db, t, id).await?
            && proves(a, t, &cart, proof).await?
        {
            return Ok(Some(Proven::Order));
        }
    }
    let Some(account) = customer(a, h, None).await? else {
        if merchant {
            permit(h, "orders.read")?;
        }
        return if proof.is_some() {
            Ok(None)
        } else {
            Err(Error(
                StatusCode::UNAUTHORIZED,
                "Reading entitlements needs a customer login, a cart token or a merchant credential"
                    .into(),
            ))
        };
    };
    if account == id {
        return Ok(Some(Proven::Holder));
    }
    let (_, email) = crate::accounts::identity(a, h).await?;
    let orders = veyndo_orders::store::account_orders::owned(a, t, &email, Some(id), None).await?;
    Ok((!orders.is_empty()).then_some(Proven::Order))
}

/// Whether the token is the storefront cart's own; carts of merchant and point-of-sale sessions prove nothing.
async fn proves(a: &App, t: &str, cart: &str, token: &str) -> Result<bool> {
    veyndo_checkout::store::order_snapshot::is_storefront_guest_token(a, t, cart, token).await
}
