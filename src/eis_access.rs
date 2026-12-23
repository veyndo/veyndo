//! Who calls: resolves merchant credentials, customer sessions, employees of a company, linked agents and visitors to the kernel principal, role and proven agreement the EIS dispatcher enforces, and decides whose entitlements a storefront caller reads.
mod company;
mod own_orders;

use crate::auth::{allowed, permit};
use crate::foundation::App;
pub(crate) use company::Employee;
use company::Seats;
pub(crate) use own_orders::agreement_of;
use veyndo_core::party::PartyRef;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{header, tenant};
use veyndo_core::{Error, Result, StatusCode};
use veyndo_kernel::eis::buyer::{
    BUYER, BUYER_VERBS, EMPLOYEE, GUEST, GUEST_ORDER_VERBS, GUEST_PRINCIPAL, GUEST_VERBS,
};
use veyndo_kernel::eis::normalize_eis_verb_name;
use veyndo_kernel::traits::RequestScope;
use veyndo_orders::store::commerce_models::{self, StoredEntitlement};
use veyndo_orders::store::payment_ledger::order_cart_id;

/// The kernel principal and role a request acts with, and the agreement proven to be the caller's although that principal is no party of it.
pub(crate) struct Actor {
    pub(crate) principal: String,
    pub(crate) role: String,
    pub(crate) agreement: Option<String>,
    /// Who acts, where the principal stands for several people.
    pub(crate) person: Option<Employee>,
}

impl Actor {
    /// The scope the dispatcher runs a request of this actor in.
    pub(crate) fn scope(self, tenant: String) -> RequestScope {
        RequestScope {
            tenant,
            principal_id: self.principal,
            role: self.role,
            agreement: self.agreement,
        }
    }
}

/// What a storefront request names: the principal it wants to act as, the verb, and the agreement the verb concerns.
pub(crate) struct Claim<'a> {
    pub(crate) principal: Option<&'a str>,
    pub(crate) verb: &'a str,
    pub(crate) agreement: Option<String>,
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
        agreement: None,
        person: None,
    })
}

/// A storefront caller: a signed-in customer or their linked agent as their own principal, an employee as the principal of their company, a merchant server that may act for a customer, or a visitor as the shared guest principal.
pub(crate) async fn storefront(a: &App, h: &RequestContext, claim: &Claim<'_>) -> Result<Actor> {
    let verb = claim.verb;
    let named = named(h, claim.principal);
    let account = customer(a, h, Some(verb)).await?;
    if let Some(account) = &account
        && let Some(actor) = signed_in(a, h, account, named, claim).await?
    {
        return Ok(actor);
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
            ..merchant(h, claim.principal, None, verb)?
        });
    }
    if account.is_some() {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "A customer acts only as their own principal, an employee also as their company's"
                .into(),
        ));
    }
    if named.is_some() {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Naming a principal needs a signed-in customer or a merchant credential".into(),
        ));
    }
    let agreement = match &claim.agreement {
        Some(agreement) => own_orders::of_visitor(a, h, &tenant(h)?, agreement)
            .await?
            .map(|_| agreement.clone()),
        None => None,
    };
    Ok(Actor {
        principal: GUEST_PRINCIPAL.into(),
        role: GUEST.into(),
        agreement,
        person: None,
    })
}

/// A signed-in customer as the principal they name: their own, also when they name none, or their company's. On an order bought for a company they act as the company without naming it. `None` for anyone else's principal.
async fn signed_in(
    a: &App,
    h: &RequestContext,
    account: &str,
    named: Option<&str>,
    claim: &Claim<'_>,
) -> Result<Option<Actor>> {
    let t = tenant(h)?;
    let own = match kernel_principal(a, h, account).await {
        Ok(known) => known.unwrap_or_else(|| format!("principal:{account}")),
        // The shop gave this account's name to someone else; the customer can still act for their company.
        Err(taken) if taken.0 == StatusCode::FORBIDDEN && named.is_some() => String::new(),
        Err(failed) => return Err(failed),
    };
    let named = named.filter(|name| *name != own);
    // An agent acts for the shopper who linked it, not for the shopper's employer.
    let employee = h.agent_link.is_none();
    if (named.is_some() && !employee) || (named.is_none() && claim.agreement.is_none()) {
        return Ok(named.is_none().then(|| Actor {
            principal: own,
            role: BUYER.into(),
            agreement: None,
            person: None,
        }));
    }
    let seats = Seats::load(a, &t, account).await?;
    let represented = match named {
        Some(name) => match company_named(a, &t, name).await? {
            Some(company) if seats.of(&company) => Some(company),
            _ => return Ok(None),
        },
        None => None,
    };
    let proven = match &claim.agreement {
        Some(agreement) => own_orders::of_customer(a, h, &t, (account, &seats), agreement).await?,
        None => None,
    };
    let bought_for = proven.as_ref().and_then(|order| order.company.clone());
    let company = represented.or_else(|| bought_for.clone().filter(|_| employee));
    let Some(company) = company else {
        return Ok(Some(Actor {
            principal: own,
            role: BUYER.into(),
            agreement: claim.agreement.clone().filter(|_| proven.is_some()),
            person: None,
        }));
    };
    if !reads(claim.verb) && !seats.buys(&company) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Company permission required: buy".into(),
        ));
    }
    let principal = kernel_principal(a, h, &company_party(&t, &company))
        .await?
        .unwrap_or_else(|| format!("principal:{}", company_party(&t, &company)));
    let open = match (&claim.agreement, proven) {
        (Some(_), Some(_)) => bought_for.as_deref() == Some(company.as_str()),
        // An agreement without an order belongs to no unit: whoever buys for the company sees it.
        (Some(agreement), None) => {
            seats.buys(&company) && own_orders::bound_directly(a, &t, agreement, &principal).await?
        }
        (None, _) => false,
    };
    Ok(Some(Actor {
        principal,
        role: EMPLOYEE.into(),
        agreement: claim.agreement.clone().filter(|_| open),
        person: Seats::employee(&t, &company, account),
    }))
}

/// How the checkout names a company as a party.
fn company_party(t: &str, company: &str) -> String {
    PartyRef::company(t, company).reference()
}

/// The company a principal stands for, whether the shop gave it that principal or the checkout named it.
async fn company_named(a: &App, t: &str, principal: &str) -> Result<Option<String>> {
    let party = crate::modular_commerce::kernel_store_for_app(a)
        .principal_party(t, principal)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let party = party
        .as_deref()
        .or_else(|| principal.strip_prefix("principal:"));
    Ok(party
        .and_then(|party| party.strip_prefix("company:"))
        .map(str::to_owned))
}

/// The verbs an MCP client without merchant credential is offered: a customer once the shop knows their principal, a visitor once the shop gave the guest principal a mandate, and with the token of an ordered cart also those on its agreement. The call itself decides again.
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
            let t = tenant(h)?;
            let mandates = crate::modular_commerce::kernel_store_for_app(a)
                .list_mandates(&t, Some(GUEST_PRINCIPAL))
                .await
                .map_err(crate::modular_commerce::map_kernel_err)?;
            let mandated = mandates.iter().any(|mandate| mandate.active);
            Ok(if own_orders::has_ordered(a, h, &t).await? {
                GUEST_ORDER_VERBS
                    .into_iter()
                    .filter(|verb| mandated || reads(verb))
                    .collect()
            } else if mandated {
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
    let orders =
        veyndo_orders::store::account_orders::of_account(&a.core, t, &account, Some(id), None)
            .await?;
    Ok((!orders.is_empty()).then_some(Proven::Order))
}

/// Whether the token is the storefront cart's own; carts of merchant and point-of-sale sessions prove nothing.
async fn proves(a: &App, t: &str, cart: &str, token: &str) -> Result<bool> {
    veyndo_checkout::store::order_snapshot::is_storefront_guest_token(a, t, cart, token).await
}
