//! Account-level provider calls (payouts, balances, card readers): the shop's ready provider accounts whose installed contract declares a capability, and one identity-checked call to that account's pinned service.
use crate::ports::Gateway;
use crate::store::provider_accounts::{self, Account, ProviderPackage};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_model::payment_provider::ProviderContract;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, Result, State, StatusCode, bad};

/// A ready provider account of one sales channel and the package version it was connected with.
#[derive(Clone, Debug)]
pub struct Bound {
    pub app: String,
    pub version: String,
    pub channel: String,
    pub account_ref: String,
    pub environment: String,
}

/// The shop's ready accounts whose active package declares `capability` on a method, optionally narrowed to one app and channel.
pub async fn resolve(
    a: &State,
    tenant: &str,
    capability: &str,
    app: Option<&str>,
    channel: Option<&str>,
) -> Result<Vec<Bound>> {
    let packages = provider_accounts::packages(&a.db, tenant).await?;
    let accounts = provider_accounts::accounts(&a.db, tenant).await?;
    Ok(offering(&packages, accounts, capability, app, channel))
}

/// Whether a method of the package's provider contract declares `capability`.
pub(crate) fn declares(package: &ProviderPackage, capability: &str) -> bool {
    package
        .contract
        .clone()
        .and_then(|c| serde_json::from_value::<ProviderContract>(c).ok())
        .is_some_and(|c| {
            c.methods
                .iter()
                .any(|m| m.capabilities.iter().any(|v| v == capability))
        })
}

/// The ready accounts whose package is active and declares `capability`.
fn offering(
    packages: &[ProviderPackage],
    accounts: Vec<Account>,
    capability: &str,
    app: Option<&str>,
    channel: Option<&str>,
) -> Vec<Bound> {
    let mut bound = Vec::new();
    for account in accounts {
        if !account.ready
            || app.is_some_and(|v| v != account.app)
            || channel.is_some_and(|v| v != account.channel)
        {
            continue;
        }
        let Some(package) = packages.iter().find(|p| p.id == account.app && p.active) else {
            continue;
        };
        if declares(package, capability) {
            bound.push(Bound {
                app: account.app,
                version: package.version.clone(),
                channel: account.channel,
                account_ref: account.account_ref,
                environment: account.environment,
            });
        }
    }
    bound
}

/// Exactly one account for `capability`, or a clear error naming the missing choice.
pub async fn one(
    a: &State,
    tenant: &str,
    capability: &str,
    app: Option<&str>,
    channel: Option<&str>,
) -> Result<Bound> {
    let mut found = resolve(a, tenant, capability, app, channel).await?;
    match found.len() {
        0 => Err(Error(
            StatusCode::NOT_FOUND,
            "No connected provider account offers this capability".into(),
        )),
        1 => Ok(found.remove(0)),
        _ => Err(bad(
            "Several provider accounts match; choose provider and channel",
        )),
    }
}

/// The identity a provider account answer must echo.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Echo {
    #[serde(deserialize_with = "lenient")]
    api_version: Option<String>,
    #[serde(deserialize_with = "lenient")]
    provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    adapter_version: Option<String>,
    #[serde(deserialize_with = "lenient")]
    tenant: Option<String>,
    #[serde(deserialize_with = "lenient")]
    environment: Option<String>,
    #[serde(deserialize_with = "lenient")]
    account_ref: Option<String>,
}

/// The request body of an account-level call.
pub fn body(tenant: &str, b: &Bound, operation: &str, key: &str, input: &Value) -> Value {
    json!({"apiVersion":"1","provider":b.app,"adapterVersion":b.version,"tenant":tenant,"channel":b.channel,"environment":b.environment,"accountRef":b.account_ref,"operation":operation,"requestKey":key,"input":input})
}

/// The answer names exactly the account it was asked for.
pub fn echoes(tenant: &str, b: &Bound, answer: &Value) -> Result<()> {
    let e: Echo = view(answer);
    let same = |v: &Option<String>, expected: &str| v.as_deref() == Some(expected);
    if !same(&e.api_version, "1")
        || !same(&e.provider, &b.app)
        || !same(&e.adapter_version, &b.version)
        || !same(&e.tenant, tenant)
        || !same(&e.environment, &b.environment)
        || !same(&e.account_ref, &b.account_ref)
    {
        return Err(bad("Provider account identity mismatch"));
    }
    Ok(())
}

/// One call to the account's pinned service at `path` (`payments/account` or `terminal`).
pub async fn call(
    gateway: &dyn Gateway,
    tenant: &str,
    b: &Bound,
    path: &str,
    operation: &str,
    key: &str,
    input: &Value,
) -> Result<Value> {
    let answer = gateway
        .call(
            tenant,
            &b.app,
            &b.version,
            &b.environment,
            path,
            &body(tenant, b, operation, key, input),
        )
        .await?;
    echoes(tenant, b, &answer)?;
    Ok(answer)
}

/// The public description of an account in merchant views; never the service URL or credential.
pub fn describe(b: &Bound) -> Value {
    json!({"provider":b.app,"channel":b.channel,"environment":b.environment,"accountRef":b.account_ref})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_must_echo_the_account_they_were_asked_for() {
        let b = Bound {
            app: "example".into(),
            version: "1.0.0".into(),
            channel: "default".into(),
            account_ref: "acct".into(),
            environment: "sandbox".into(),
        };
        let ok = json!({"apiVersion":"1","provider":"example","adapterVersion":"1.0.0","tenant":"shop","environment":"sandbox","accountRef":"acct"});
        assert!(echoes("shop", &b, &ok).is_ok());
        for key in [
            "apiVersion",
            "provider",
            "adapterVersion",
            "tenant",
            "environment",
            "accountRef",
        ] {
            let mut wrong = ok.clone();
            wrong[key] = json!("foreign");
            assert!(echoes("shop", &b, &wrong).is_err(), "{key}");
        }
        assert_eq!(
            body("shop", &b, "balances", "k", &json!({}))["channel"],
            "default"
        );
    }
}
