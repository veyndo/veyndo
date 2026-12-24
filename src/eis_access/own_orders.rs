//! Which order a storefront caller has proven as their own, and the kernel agreement that belongs to it: by the account it was placed with, by the token of a visitor's cart, or by a seat in the company it was bought for.
use super::{company, proves, token};
use crate::foundation::App;
use crate::modular_commerce::{kernel_store_for_app, map_kernel_err};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, StatusCode};
use veyndo_kernel::traits::KernelError;
use veyndo_orders::ports::{agreement_key, checkout_order_of};
use veyndo_orders::store::{account_orders, payment_ledger};

/// Who an order was placed by and for.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Placed {
    #[serde(deserialize_with = "lenient")]
    order_customer: Customer,
    #[serde(deserialize_with = "lenient")]
    b2b: Company,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Customer {
    #[serde(deserialize_with = "lenient")]
    customer_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Company {
    #[serde(deserialize_with = "lenient")]
    company_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    unit_id: Option<String>,
}

/// The agreement an order opened. An order without one is named by its own ID, which no agreement has, so it is answered like an order of someone else.
pub(crate) async fn agreement_of(a: &App, t: &str, order: &str) -> Result<String> {
    Ok(kernel_store_for_app(a)
        .find_agreement_by_idempotency(t, &agreement_key(order))
        .await
        .map_err(map_kernel_err)?
        .map_or_else(|| order.to_owned(), |agreement| agreement.id))
}

/// The order an agreement was made for; `None` for an unknown agreement and for one bound without an order.
async fn order_of(a: &App, t: &str, agreement: &str) -> Result<Option<String>> {
    match kernel_store_for_app(a).get_agreement(t, agreement).await {
        Ok(agreement) => Ok(checkout_order_of(&agreement).map(str::to_owned)),
        Err(KernelError { code, .. }) if code == "validation_error" => Ok(None),
        Err(failed) => Err(map_kernel_err(failed)),
    }
}

/// An order the caller has proven, with the company it was bought for.
pub(super) struct Proven {
    pub(super) company: Option<String>,
}

/// Proves the order behind an agreement to a visitor by the token of the cart it was placed with. An order of an account or a company needs that account's session.
pub(super) async fn of_visitor(
    a: &App,
    h: &RequestContext,
    t: &str,
    agreement: &str,
) -> Result<Option<Proven>> {
    let Some(proof) = token(h, "sw-context-token") else {
        return Ok(None);
    };
    let Some(order) = order_of(a, t, agreement).await? else {
        return Ok(None);
    };
    let Some(cart) = payment_ledger::order_cart_id(&a.db, t, &order).await? else {
        return Ok(None);
    };
    if !proves(a, t, &cart, proof).await? {
        return Ok(None);
    }
    let Some(data) = payment_ledger::order_for_cart(&a.db, t, &order, &cart).await? else {
        return Ok(None);
    };
    let placed: Placed = view(&data);
    Ok(
        (placed.order_customer.customer_id.is_none() && placed.b2b.company_id.is_none())
            .then_some(Proven { company: None }),
    )
}

/// Proves the order behind an agreement to a signed-in customer: one of their account, one they placed as a visitor and send the cart token of, or one of a company unit whose orders they may see. An order bought for a company stays with its current employees, and a linked agent sees only what the shopper it acts for ordered. `None` is an agreement without an order, whose parties the kernel knows; for one with an order the order alone decides, whatever its agreement calls the buyer.
pub(super) async fn of_customer(
    a: &App,
    h: &RequestContext,
    t: &str,
    (account, seats): (&str, &company::Seats),
    agreement: &str,
) -> Result<Option<Proven>> {
    let Some(order) = order_of(a, t, agreement).await? else {
        return Ok(None);
    };
    let own = account_orders::of_account(&a.core, t, account, Some(&order), None).await?;
    let proven = if let Some((data, _)) = own.first() {
        seen(data, |placed| {
            placed
                .company_id
                .as_deref()
                .is_none_or(|company| seats.of(company))
        })
    } else if h.agent_link.is_none()
        && let Some(data) = seats.unit_order(a, t, &order).await?
    {
        seen(&data, |placed| {
            placed
                .company_id
                .as_deref()
                .zip(placed.unit_id.as_deref())
                .is_some_and(|(company, unit)| seats.reads_orders(company, unit))
        })
    } else {
        of_visitor(a, h, t, agreement).await?
    };
    proven
        .map(Some)
        .ok_or(Error(StatusCode::NOT_FOUND, "Agreement not found".into()))
}

/// Whether the principal is a party of an agreement no order opened.
pub(super) async fn bound_directly(
    a: &App,
    t: &str,
    agreement: &str,
    principal: &str,
) -> Result<bool> {
    match kernel_store_for_app(a).get_agreement(t, agreement).await {
        Ok(agreement) => Ok(checkout_order_of(&agreement).is_none()
            && agreement.parties.iter().any(|party| party == principal)),
        Err(KernelError { code, .. }) if code == "validation_error" => Ok(false),
        Err(failed) => Err(map_kernel_err(failed)),
    }
}

fn seen(order: &Value, admits: impl FnOnce(&Company) -> bool) -> Option<Proven> {
    let placed: Placed = view(order);
    admits(&placed.b2b).then_some(Proven {
        company: placed.b2b.company_id,
    })
}

/// Whether the caller sends the token of a visitor's cart that has become an order.
pub(super) async fn has_ordered(a: &App, h: &RequestContext, t: &str) -> Result<bool> {
    let Some(proof) = token(h, "sw-context-token") else {
        return Ok(false);
    };
    let Some(cart) = veyndo_checkout::store::procurement_carts::by_token(&a.core, t, proof).await?
    else {
        return Ok(false);
    };
    Ok(cart.status == "completed" && proves(a, t, &cart.id, proof).await?)
}
