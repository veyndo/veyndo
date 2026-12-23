//! Erasure of a customer: the account becomes an empty shell that keeps its ID, so orders, agreements and balances that refer to it stay valid while nothing in the account says who it was. A guest has no account; the shop erases them by their address, and they erase themselves with the link sent to it.
use crate::ports::Erased;
use crate::store::purchase_customers;
use crate::types::events::{CustomerErased, GuestErased};
use serde_json::{Value, json};
use veyndo_core::shop_scope::header;
use veyndo_core::{RequestContext, Result, State, conflict, store::history_context};
use veyndo_shop::store::consumer_requests;

/// The address of an erased account: unique per account, and no mailbox can exist under `.invalid`.
fn no_address(id: &str) -> String {
    format!("erased-{id}@erased.invalid")
}

/// Removes the person behind an account at the expected revision, together with their carts, memberships, saved
/// payment methods and change history. Orders and issued documents stay as the shop's business records.
pub async fn erase(
    a: &State,
    h: &RequestContext,
    t: &str,
    email: &str,
    revision: i64,
) -> Result<Value> {
    let mut tx = a.db.begin().await?;
    history_context::context(&mut tx, h, "erasure").await?;
    let changed = || conflict("Customer changed or unavailable");
    let id = purchase_customers::id_by_email(&mut *tx, t, email)
        .await?
        .ok_or_else(changed)?;
    let person = Erased { id: &id, email };
    crate::ports::purchases()?
        .hold_carts(&mut tx, t, person)
        .await?;
    let row = sqlx::query!(
        "SELECT id,revision FROM customers WHERE tenant=$1 AND email=$2 FOR UPDATE",
        t,
        email
    )
    .fetch_optional(&mut *tx)
    .await?
    .filter(|row| row.revision == revision && row.id == id)
    .ok_or_else(changed)?;
    sqlx::query!(
        "DELETE FROM customer_sessions WHERE tenant=$1 AND email=$2",
        t,
        email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM customer_addresses WHERE tenant=$1 AND email=$2",
        t,
        email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM agent_links WHERE tenant=$1 AND customer_id=$2",
        t,
        row.id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE customers SET email=$1,password_hash='!',profile='{}',company=NULL,automation='{}',custom=NULL,active=false,first_login=NULL,last_login=NULL,last_payment_method_id=NULL,revision=revision+1 WHERE tenant=$2 AND id=$3",
        no_address(&row.id),
        t,
        row.id
    )
    .execute(&mut *tx)
    .await?;
    crate::ports::purchases()?
        .forget(&mut tx, t, person)
        .await?;
    consumer_requests::forget(&mut tx, t, email).await?;
    let event = CustomerErased {
        customer_id: &row.id,
        actor: header(h, "x-rac-user"),
    };
    veyndo_core::events::emit(&mut *tx, t, &event).await?;
    tx.commit().await?;
    Ok(json!({"erased":true,"customerId":row.id}))
}

/// Removes a guest from everything but their orders and issued documents, and announces it by the IDs of those orders.
async fn forget_guest(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    email: &str,
    actor: Option<&str>,
) -> Result<crate::ports::Forgotten> {
    let found = crate::ports::purchases()?
        .forget_guest(&mut *tx, t, email)
        .await?;
    let event = GuestErased {
        order_ids: &found.orders,
        actor,
    };
    veyndo_core::events::emit(&mut **tx, t, &event).await?;
    Ok(found)
}

/// Erases the guest of an address on request of the shop. An account with the same address stays.
pub async fn erase_guest(a: &State, h: &RequestContext, t: &str, email: &str) -> Result<Value> {
    let email = email.trim().to_lowercase();
    let mut tx = a.db.begin().await?;
    history_context::context(&mut tx, h, "erasure").await?;
    let found = forget_guest(&mut tx, t, &email, header(h, "x-rac-user")).await?;
    if found.orders.is_empty() && found.carts == 0 {
        return Err(conflict("Customer changed or unavailable"));
    }
    if purchase_customers::id_by_email(&mut *tx, t, &email)
        .await?
        .is_none()
    {
        consumer_requests::forget(&mut tx, t, &email).await?;
    }
    tx.commit().await?;
    Ok(json!({"erased":true,"orders":found.orders}))
}

/// Erases the guest who opened the link sent to their address. An account with that address is a matter of the shop,
/// which finds the request with a proven address.
pub async fn erase_confirmed(
    a: &State,
    h: &RequestContext,
    t: &str,
    (request, confirmation): (&str, &str),
) -> Result<Value> {
    let mut tx = a.db.begin().await?;
    history_context::context(&mut tx, h, "erasure").await?;
    let email = consumer_requests::confirm(&mut tx, t, request, confirmation).await?;
    forget_guest(&mut tx, t, &email, None).await?;
    let account = purchase_customers::id_by_email(&mut *tx, t, &email)
        .await?
        .is_some();
    if !account {
        consumer_requests::complete(&mut tx, t, request).await?;
        consumer_requests::forget(&mut tx, t, &email).await?;
    }
    tx.commit().await?;
    Ok(json!({"erased":true,"accountRemains":account}))
}
