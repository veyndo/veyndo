//! Merchant CRM writes: customer creation and the address book, with the same ownership and revision checks as the Store API.
use crate::service::address_entries::{address_delete, address_list, address_save};
use crate::store::{crm, erasure};
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};
use veyndo_core::{RequestContext, Result, State, bad};
use veyndo_identity::{merchant, permit};
use veyndo_marketing::service::conditions::validate_condition;

/// Creates a customer from the merchant CRM; it never issues credentials.
pub async fn create(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    create_inner(a, h, v, None, None).await
}
/// Creates an imported customer with a stable ID and its provenance.
pub async fn import(
    a: &State,
    h: &RequestContext,
    id: &str,
    v: Value,
    source: &Value,
) -> Result<Json<Value>> {
    create_inner(a.clone(), h.clone(), v, Some(id), Some(source)).await
}
/// The shared merchant creation path.
async fn create_inner(
    a: State,
    h: RequestContext,
    v: Value,
    stable_id: Option<&str>,
    source: Option<&Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "customers.write")?;
    permit(&h, "customers.pii")?;
    Ok(Json(
        crm::create(&a, &h, &t, v, stable_id, source, &validate_condition).await?,
    ))
}

/// The addresses of a customer.
pub async fn addresses(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(email): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "customers.read")?;
    permit(&h, "customers.pii")?;
    Ok(Json(address_list(&a, &t, &email).await?))
}
/// Adds an address to a customer.
pub async fn create_address(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(email): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "customers.write")?;
    permit(&h, "customers.pii")?;
    Ok(Json(address_save(&a, &t, &email, None, &v, &h).await?))
}
/// Saves a customer address at its revision.
pub async fn save_address(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path((email, id)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "customers.write")?;
    permit(&h, "customers.pii")?;
    Ok(Json(address_save(&a, &t, &email, Some(&id), &v, &h).await?))
}
/// The revision a removal was decided on; a guest has none.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Removal {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    guest: bool,
}

/// Erases the person behind a customer account at its revision; the account ID stays for the orders that refer to it.
/// With `guest` it erases the guest of an address, and an account with that address stays.
pub async fn erase(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(email): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: Removal = view(&v);
    let t = merchant(&h)?;
    permit(&h, "customers.write")?;
    permit(&h, "customers.pii")?;
    if input.guest {
        return Ok(Json(erasure::erase_guest(&a, &h, &t, &email).await?));
    }
    let revision = input.revision.ok_or(bad("revision required"))?;
    Ok(Json(erasure::erase(&a, &h, &t, &email, revision).await?))
}

/// What the link in the mail about an erasure request carries.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Confirmation {
    request: String,
    confirmation: String,
}

/// `POST /store-api/account/erasure`: erases the guest who proves their address with the link sent to it.
pub async fn confirm_erasure(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(v): Json<Confirmation>,
) -> Result<Json<Value>> {
    let t = veyndo_core::shop_scope::tenant(&h)?;
    Ok(Json(
        erasure::erase_confirmed(&a, &h, &t, (&v.request, &v.confirmation)).await?,
    ))
}

/// Deletes a customer address at its revision.
pub async fn remove_address(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path((email, id)): Path<(String, String)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: Removal = view(&v);
    let t = merchant(&h)?;
    permit(&h, "customers.write")?;
    permit(&h, "customers.pii")?;
    Ok(Json(
        address_delete(
            &a,
            &t,
            &email,
            &id,
            input.revision.ok_or(bad("revision required"))?,
            &h,
        )
        .await?,
    ))
}
