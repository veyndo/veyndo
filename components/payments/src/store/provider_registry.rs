//! Installed payment providers: method registration from app manifests, provider account snapshots, method availability and the pending payment attempt of an order; no remote calls inside checkout SQL.
use crate::domain::capture_intent::intent;
use crate::domain::service_config::validate_service;
use crate::store::jobs::enqueue_tx;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use veyndo_app_model::manifest::Manifest;
use veyndo_core::document::{Raw, lenient, merge, view};
use veyndo_core::{Result, State, bad, conflict, process_config, uid};
use veyndo_shop::domain::patch::resolve;
use veyndo_shop::domain::validation::validate;
use veyndo_shop::service::read_cache::conditions;
use veyndo_shop::store::settings::{basis_for_update, overrides, replace_basis};
use veyndo_shop::types::cart::StoredCart;
use veyndo_shop::types::settings::{Payment, Settings};

type AvailableMethods = HashMap<(String, String), String>;

/// The methods a provider account enabled for the merchant.
#[derive(Deserialize, Default)]
#[serde(default)]
struct AccountMethods {
    methods: Value,
}

/// The provider account enabled the method.
fn enables(account: &Value, method: &str) -> bool {
    view::<AccountMethods>(account)
        .methods
        .as_array()
        .is_some_and(|ms| ms.iter().any(|v| v == method))
}

/// The pinned adapter service of a provider version and environment, from the operator's payment service map.
pub fn config(provider: &str, version: &str, environment: &str) -> Result<Value> {
    let all = &process_config::get().payment_services;
    // Keep environments side by side so switching a channel to live does not strand sandbox receipts.
    let version = &all[provider][version];
    let c = if version[environment].is_object() {
        version[environment].clone()
    } else {
        version.clone()
    };
    validate_service(&c, environment)?;
    Ok(c)
}

/// Adds the methods of an installed or upgraded provider to the shop settings, refusing an upgrade that would narrow an active method.
pub async fn install_methods(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    m: &Manifest,
) -> Result<()> {
    let previous: Option<Value> = sqlx::query_scalar!(
        "SELECT manifest FROM app_packages WHERE tenant=$1 AND id=$2",
        t,
        m.id
    )
    .fetch_optional(&mut **tx)
    .await?;
    let old = previous
        .map(serde_json::from_value::<Manifest>)
        .transpose()
        .map_err(|_| bad("Invalid installed provider"))?;
    if m.payment_provider.is_none() && old.as_ref().is_none_or(|p| p.payment_provider.is_none()) {
        return Ok(());
    }
    let data = basis_for_update(tx, t).await?;
    let mut s: Settings = serde_json::from_value(data).map_err(|_| bad("Invalid settings"))?;
    // Basis locking serializes channel overrides. Check the actual resolved settings,
    // including an enabled channel method whose shared-basis counterpart is disabled.
    let patches = overrides(tx, t).await?;
    let mut scopes = vec![s.clone()];
    for patch in patches {
        scopes.push(resolve(&s, patch, &conditions)?);
    }
    for scope in scopes {
        for configured in scope
            .payments
            .iter()
            .filter(|p| p.active && p.provider.as_deref() == Some(&m.id))
        {
            let method = m.payment_provider.as_ref().and_then(|p| p.methods.iter()
                .find(|method| Some(&method.id) == configured.provider_method.as_ref()))
                .ok_or(conflict("Upgrade would invalidate an active payment method; update its configuration first"))?;
            intent(configured.capture_mode.as_deref(), method)?;
            let previous = old
                .as_ref()
                .and_then(|p| p.payment_provider.as_ref())
                .and_then(|p| {
                    p.methods
                        .iter()
                        .find(|method| Some(&method.id) == configured.provider_method.as_ref())
                });
            let lost_currency = scope.currencies.enabled.iter().any(|code| {
                previous.is_some_and(|p| p.currencies.contains(code))
                    && !method.currencies.contains(code)
            });
            let lost_country = scope.countries.iter().any(|code| {
                (!configured.restricted_countries || configured.countries.contains(code))
                    && previous
                        .is_some_and(|p| p.countries.is_empty() || p.countries.contains(code))
                    && !method.countries.is_empty()
                    && !method.countries.contains(code)
            });
            if lost_currency || lost_country {
                return Err(conflict(
                    "Upgrade would narrow an active payment method; update its configuration first",
                ));
            }
        }
    }
    let Some(p) = &m.payment_provider else {
        return Ok(());
    };
    for method in &p.methods {
        let id = format!("{}-{}", m.id.replace('_', "-"), method.id.replace('_', "-"));
        if id.len() > 50 {
            return Err(bad("Provider payment method ID exceeds limit"));
        }
        if let Some(old) = s.payments.iter().find(|v| v.id == id) {
            if old.provider.as_deref() != Some(&m.id)
                || old.provider_method.as_deref() != Some(&method.id)
            {
                return Err(conflict("Payment method ID already owned"));
            }
            continue;
        }
        s.payments.push(Payment {
            id,
            name: method
                .name
                .get("en")
                .or_else(|| method.name.values().next())
                .cloned()
                .unwrap_or_default(),
            translations: method
                .name
                .iter()
                .map(|(l, n)| {
                    (
                        l.clone(),
                        serde_json::from_value(json!({"name":n})).unwrap(),
                    )
                })
                .collect(),
            countries: method
                .countries
                .iter()
                .filter(|c| s.countries.contains(c))
                .cloned()
                .collect(),
            restricted_countries: !method.countries.is_empty(),
            active: false,
            business_only: false,
            mode: "app".into(),
            provider: Some(m.id.clone()),
            provider_method: Some(method.id.clone()),
            capture_mode: None,
            net_days: None,
        });
    }
    validate(&s, &conditions)?;
    replace_basis(tx, t, &json!(s)).await
}
/// Records the pending provider payment attempt of an order with its reservations and enqueues its creation.
/// The placed order facts a provider payment is prepared from.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PlacedOrder {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    cart: PlacedCart,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PlacedCart {
    #[serde(deserialize_with = "lenient")]
    payment_method: Raw<SelectedMethod>,
    #[serde(deserialize_with = "lenient")]
    price: PlacedPrice,
    #[serde(deserialize_with = "lenient")]
    checkout: PlacedCheckout,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SelectedMethod {
    #[serde(deserialize_with = "lenient")]
    provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    capture_mode: Option<String>,
    #[serde(deserialize_with = "lenient")]
    provider_method: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PlacedPrice {
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    currency_scale: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PlacedCheckout {
    #[serde(deserialize_with = "lenient")]
    country: Option<String>,
}

/// The pending provider payment an order names.
#[derive(Serialize)]
struct PendingPayment<'a> {
    payment: ProviderPayment<'a>,
}

/// The selected method, provider, attempt and environment of a pending provider payment; no money is charged yet.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProviderPayment<'a> {
    method: &'a Value,
    provider: &'a str,
    state: &'a str,
    attempt_id: &'a str,
    environment: &'a str,
    real_money_charged: bool,
}

/// The agent credential kinds the attempt's method accepts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CredentialKinds<'a> {
    credential_kinds: &'a [String],
}

pub async fn prepare_remote(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    c: &StoredCart,
    o: &mut Value,
    minor: i64,
    return_origin: Option<&str>,
) -> Result<()> {
    let order: PlacedOrder = view(o);
    let selected = &order.cart.payment_method;
    let provider = selected
        .provider
        .as_deref()
        .ok_or(bad("Provider required"))?;
    let row = sqlx::query!(
        "SELECT manifest FROM app_packages WHERE tenant=$1 AND id=$2 AND active FOR SHARE",
        c.tenant,
        provider
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(conflict("Payment app is inactive"))?;
    let m: Manifest =
        serde_json::from_value(row.manifest).map_err(|_| bad("Invalid payment manifest"))?;
    let contract = m
        .payment_provider
        .as_ref()
        .ok_or(bad("Payment provider contract missing"))?;
    let configured_intent = selected.capture_mode.as_deref();
    let method = contract
        .methods
        .iter()
        .find(|v| Some(v.id.as_str()) == selected.provider_method.as_deref())
        .ok_or(bad("Unknown provider method"))?;
    let currency = order
        .cart
        .price
        .currency
        .clone()
        .unwrap_or_else(|| "EUR".into());
    if !method.currencies.iter().any(|c| c == &currency)
        || (!method.countries.is_empty()
            && !method
                .countries
                .iter()
                .any(|v| Some(v.as_str()) == order.cart.checkout.country.as_deref()))
    {
        return Err(bad("Provider method unavailable for currency or country"));
    }
    let intent = intent(configured_intent, method)?;
    let channel = c.data.sales_channel.as_str();
    let r=sqlx::query!("SELECT account_ref,environment,ready,data FROM payment_provider_accounts WHERE tenant=$1 AND app=$2 AND channel IN ($3,'default') ORDER BY (channel=$3) DESC LIMIT 1 FOR SHARE", c.tenant, provider, channel).fetch_optional(&mut **tx).await?.ok_or(conflict("Complete payment provider onboarding first"))?;
    if !r.ready {
        return Err(conflict("Payment account is not ready"));
    }
    if !enables(&r.data, &method.id) {
        return Err(conflict(
            "Provider has not enabled this method for the merchant",
        ));
    }
    let environment: String = r.environment;
    config(provider, &m.version, &environment)?;
    let mut context = json!({"apiVersion":"1","accountRef":r.account_ref,"method":method.id,"capabilities":method.capabilities,"checkout":method.checkout,"intent":intent,"channel":channel,"returnOrigin":return_origin,"currencyScale":order.cart.price.currency_scale});
    let kinds = method.credential_kinds();
    if !kinds.is_empty() {
        merge(
            &mut context,
            CredentialKinds {
                credential_kinds: &kinds,
            },
        )?;
    }
    let id = uid();
    merge(
        o,
        PendingPayment {
            payment: ProviderPayment {
                method: &selected.raw,
                provider,
                state: "pending",
                attempt_id: &id,
                environment: &environment,
                real_money_charged: false,
            },
        },
    )?;
    sqlx::query!("INSERT INTO payment_attempts(id,tenant,order_id,provider,adapter_version,amount_minor,currency,environment,bn_code,provider_context,currency_scale) VALUES($1,$2,$3,$4,$5,$6,$9,$7,'',$8,$10)", id, c.tenant, order.id.as_deref().ok_or(bad("Order ID required"))?, provider, m.version, minor, environment, context, currency, order.cart.price.currency_scale.as_i64().unwrap_or(2) as i16).execute(&mut **tx).await?;
    for item in (c.data.items.iter()).filter(|item| item.requires_stock_reservation()) {
        crate::ports::reservations()?
            .reserve(tx, &c.tenant, &id, &item.id, item.quantity as i32)
            .await?;
    }
    enqueue_tx(
        tx,
        &c.tenant,
        &id,
        "create",
        &format!("{id}:create"),
        &json!({}),
    )
    .await?;
    Ok(())
}

/// One bounded registry query hides disconnected/uninstalled provider methods from storefront discovery.
pub async fn available(
    a: &State,
    t: &str,
    channel: &str,
    currency: &str,
) -> Result<HashSet<(String, String)>> {
    Ok(available_environments(a, t, channel, currency)
        .await?
        .into_keys()
        .collect())
}

async fn available_environments(
    a: &State,
    t: &str,
    channel: &str,
    currency: &str,
) -> Result<AvailableMethods> {
    let rows = sqlx::query_as!(ProviderRow, r#"SELECT DISTINCT ON (p.id) p.id,p.version,p.manifest,a.ready,a.data,a.environment,coalesce((SELECT s.data->>'kind' FROM sales_channels s WHERE s.tenant=p.tenant AND s.id=$2)='pos',false) AS "pos!" FROM app_packages p JOIN payment_provider_accounts a ON a.tenant=p.tenant AND a.app=p.id WHERE p.tenant=$1 AND p.active AND a.channel IN ($2,'default') ORDER BY p.id,(a.channel=$2) DESC"#, t, channel).fetch_all(&a.db).await?;
    enabled_rows(rows, currency)
}
/// An active payment package with the account of the requested (or default) channel.
struct ProviderRow {
    id: String,
    version: String,
    manifest: Value,
    ready: bool,
    data: Value,
    environment: String,
    pos: bool,
}

fn enabled_rows(rows: Vec<ProviderRow>, currency: &str) -> Result<AvailableMethods> {
    let mut enabled = HashMap::new();
    for row in rows {
        let id: String = row.id;
        let environment: String = row.environment;
        if !row.ready || config(&id, &row.version, &environment).is_err() {
            continue;
        }
        let manifest: Manifest =
            serde_json::from_value(row.manifest).map_err(|_| bad("Invalid installed provider"))?;
        let account: Value = row.data;
        if let Some(provider) = manifest.payment_provider {
            for method in provider.methods {
                // A card-present terminal method is offered only at a POS register.
                if method.currencies.iter().any(|c| c == currency)
                    && enables(&account, &method.id)
                    && (method.checkout != "terminal" || row.pos)
                {
                    enabled.insert((id.clone(), method.id), environment.clone());
                }
            }
        }
    }
    Ok(enabled)
}

/// A ready, enabled provider method that charges agent-supplied credentials.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CredentialMethod {
    pub provider: String,
    pub method: String,
    pub version: String,
    pub environment: String,
    pub credential_kinds: Vec<String>,
}

/// The ready methods of the channel's accounts that declare `delegated_credential`, for UCP handlers and ACP method choice.
pub async fn credential_methods(
    a: &State,
    t: &str,
    channel: &str,
) -> Result<Vec<CredentialMethod>> {
    let rows = sqlx::query_as!(ProviderRow, r#"SELECT DISTINCT ON (p.id) p.id,p.version,p.manifest,a.ready,a.data,a.environment,coalesce((SELECT s.data->>'kind' FROM sales_channels s WHERE s.tenant=p.tenant AND s.id=$2)='pos',false) AS "pos!" FROM app_packages p JOIN payment_provider_accounts a ON a.tenant=p.tenant AND a.app=p.id WHERE p.tenant=$1 AND p.active AND a.channel IN ($2,'default') ORDER BY p.id,(a.channel=$2) DESC"#, t, channel).fetch_all(&a.db).await?;
    let mut out = vec![];
    for row in rows {
        if !row.ready || config(&row.id, &row.version, &row.environment).is_err() {
            continue;
        }
        let manifest: Manifest =
            serde_json::from_value(row.manifest).map_err(|_| bad("Invalid installed provider"))?;
        for method in manifest
            .payment_provider
            .map(|p| p.methods)
            .unwrap_or_default()
        {
            let kinds = method.credential_kinds();
            if !kinds.is_empty() && enables(&row.data, &method.id) {
                out.push(CredentialMethod {
                    provider: row.id.clone(),
                    method: method.id,
                    version: row.version.clone(),
                    environment: row.environment.clone(),
                    credential_kinds: kinds,
                });
            }
        }
    }
    Ok(out)
}

/// Provider declarations constrain quote discovery; authoritative preparation rechecks under locks.
pub async fn currency_methods(
    a: &State,
    t: &str,
    channel: &str,
    code: &str,
    s: Settings,
) -> Result<(Settings, Option<String>)> {
    let mut enabled = available_environments(a, t, channel, code).await?;
    let settings = filter_methods(&enabled, code, s);
    Ok((
        settings,
        enabled.remove(&("shopware_payments".into(), "paypal".into())),
    ))
}
fn filter_methods(enabled: &AvailableMethods, code: &str, mut s: Settings) -> Settings {
    for method in &mut s.payments {
        if let Some(provider) = &method.provider {
            method.active &= method
                .provider_method
                .as_ref()
                .is_some_and(|m| enabled.contains_key(&(provider.clone(), m.clone())));
        }
        if ["paypal-sandbox", "paypal-live"].contains(&method.id.as_str()) {
            method.active &= "AUD BRL CAD CNY CZK DKK EUR HKD HUF ILS JPY MYR MXN TWD NZD NOK PHP PLN GBP SGD SEK CHF THB USD".split(' ').any(|c|c==code);
        }
    }
    s
}

/// Checkout reads the provider registry on its existing transaction: never borrow another pooled backend under locks.
pub async fn currency_methods_conn(
    conn: &mut sqlx::PgConnection,
    t: &str,
    channel: &str,
    code: &str,
    s: Settings,
) -> Result<Settings> {
    let rows=sqlx::query_as!(ProviderRow, r#"SELECT DISTINCT ON (p.id) p.id,p.version,p.manifest,a.ready,a.data,a.environment,coalesce((SELECT s.data->>'kind' FROM sales_channels s WHERE s.tenant=p.tenant AND s.id=$2)='pos',false) AS "pos!" FROM app_packages p JOIN payment_provider_accounts a ON a.tenant=p.tenant AND a.app=p.id WHERE p.tenant=$1 AND p.active AND a.channel IN ($2,'default') ORDER BY p.id,(a.channel=$2) DESC"#, t, channel).fetch_all(conn).await?;
    Ok(filter_methods(&enabled_rows(rows, code)?, code, s))
}

#[cfg(test)]
mod tests {
    use super::{PendingPayment, ProviderPayment};
    use serde_json::json;
    use veyndo_core::document::merge;

    /// The typed pending payment writes exactly the order document the indexed assignment wrote.
    #[test]
    fn the_typed_pending_payment_matches_the_indexed_write() {
        let method = json!({"id":"paypal","mode":"app"});
        let base =
            json!({"id":"o1","payment":{"method":"old","provider":"manual","state":"pending"}});
        let mut indexed = base.clone();
        indexed["payment"] = json!({"method":method,"provider":"paypal","state":"pending","attemptId":"a1","environment":"sandbox","realMoneyCharged":false});
        let mut typed = base.clone();
        merge(
            &mut typed,
            PendingPayment {
                payment: ProviderPayment {
                    method: &method,
                    provider: "paypal",
                    state: "pending",
                    attempt_id: "a1",
                    environment: "sandbox",
                    real_money_charged: false,
                },
            },
        )
        .unwrap();
        assert_eq!(typed, indexed);
    }
}
