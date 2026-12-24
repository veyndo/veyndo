//! Buyer sign-in: credential verification, binding the carts of the browser to the account and context rotation.
use crate::ports::{SignIn, purchases};
use crate::service::address_entries::address_get;
use crate::service::{sessions, waiting_carts};
use crate::store::sign_in as store;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::shop_scope::{tenant, token};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, uid};
use veyndo_identity::domain::credentials::verify_password;
use veyndo_marketing::service::conditions::validate_condition;
use veyndo_shop::domain::checkout_selection::resolve_selection;
use veyndo_shop::store::settings::scoped_locked;
use veyndo_shop::types::cart::{StoredCart, selection};

/// The JSON fields `login` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct LoginInput {
    #[serde(deserialize_with = "lenient")]
    email: Option<String>,
    #[serde(deserialize_with = "lenient")]
    password: Option<String>,
}

/// The stored profile fields a sign-in applies to the cart.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ProfileDefaults {
    #[serde(deserialize_with = "lenient")]
    default_payment_method_id: Option<String>,
}

/// Gives the cart the account with its default addresses and payment method, and a new token: the context rotates with the authentication.
async fn bind(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    email: &str,
    account: &store::Account,
    c: &mut StoredCart,
) -> Result<()> {
    c.data.email = Some(email.into());
    c.data.customer_id = Some(account.id.clone());
    let mut selected = selection(&c.data);
    selected.customer_email = Some(email.into());
    selected.billing_address_id = account.default_billing_address_id.clone();
    selected.shipping_address_id = account.default_shipping_address_id.clone();
    if let Some(id) = &selected.billing_address_id {
        selected.billing_address = Some(address_get(&mut *tx, t, email, id).await?);
    }
    if let Some(id) = &selected.shipping_address_id {
        let address = address_get(&mut *tx, t, email, id).await?;
        selected.country = address.country.clone();
        selected.address = Some(address);
    }
    let profile: ProfileDefaults = view(&account.profile);
    if let Some(id) = profile.default_payment_method_id {
        selected.payment_method_id = id;
    }
    let (settings, _) = scoped_locked(&mut *tx, t, "default", &validate_condition).await?;
    c.data.checkout = Some(resolve_selection(selected, &account.group_name, &settings));
    c.data.group = account.group_name.clone();
    c.data.company = account.company.clone();
    let token = uid();
    purchases()?
        .bind_cart(tx, &c.id, &json!(c.data), &token)
        .await?;
    c.token = token;
    c.revision += 1;
    Ok(())
}

/// Whether a waiting cart follows this buyer: an open one that belongs to nobody or already to this account.
fn follows(
    host: &dyn SignIn,
    h: &RequestContext,
    account: &store::Account,
    c: &StoredCart,
) -> bool {
    let owner = c.data.customer_id.as_ref();
    c.status == "open"
        && c.data.b2b.is_none()
        && owner.is_none_or(|owner| *owner == account.id)
        && host.cashier(h, c).is_ok()
}

/// Verifies the buyer's credentials, binds the open cart and the waiting carts of the browser to the account, and rotates their tokens; returns the priced open cart, the new tokens of the waiting carts and a customer session.
pub async fn login(host: &dyn SignIn, a: &State, h: &RequestContext, v: &Value) -> Result<Value> {
    let input: LoginInput = view(v);
    let t = tenant(h)?;
    let email = input.email.as_deref().unwrap_or("");
    let password = input.password.as_deref().unwrap_or("");
    let r = store::active_account(a, &t, email).await?.ok_or(Error(
        StatusCode::UNAUTHORIZED,
        "Invalid credentials".into(),
    ))?;
    if !verify_password(password.to_owned(), r.password_hash.clone()).await? {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Invalid credentials".into(),
        ));
    }
    let open = token(h)?;
    let waiting = waiting_carts::named(v, Some(open))?;
    let mut tx = a.db.begin().await?;
    // Two requests with the same carts lock them in the same order, and every sign-in locks its carts before the account.
    let mut carts = BTreeMap::new();
    let named: BTreeSet<&str> = waiting.iter().map(String::as_str).chain([open]).collect();
    for token in named {
        match purchases()?.lock_cart(&mut tx, &t, token).await {
            Ok(cart) => _ = carts.insert(token, cart),
            Err(error) if token != open && error.0 == StatusCode::NOT_FOUND => {}
            Err(error) => return Err(error),
        }
    }
    let mut c = carts
        .remove(open)
        .ok_or(Error(StatusCode::NOT_FOUND, "Cart not found".into()))?;
    host.cashier(h, &c)?;
    if c.data.b2b.is_some() {
        return Err(bad(
            "Sign out before changing the employee of a company cart",
        ));
    }
    if c.status != "open" {
        return Err(conflict("Cart is terminal"));
    }
    // The password check takes a while; the account must still be there when the cart takes on its data.
    if !store::record_login(&mut tx, &t, email).await? {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Invalid credentials".into(),
        ));
    }
    bind(&mut tx, &t, email, &r, &mut c).await?;
    let mut followed = Vec::new();
    for token in &waiting {
        if let Some(mut cart) = carts.remove(token.as_str())
            && follows(host, h, &r, &cart)
        {
            bind(&mut tx, &t, email, &r, &mut cart).await?;
            followed.push(cart.token);
        }
    }
    tx.commit().await?;
    let mut result = host.view(&c).await?;
    merge(
        &mut result,
        json!({"customerToken": sessions::open(a, &t, email).await?, "waitingCarts": followed}),
    )?;
    Ok(result)
}
