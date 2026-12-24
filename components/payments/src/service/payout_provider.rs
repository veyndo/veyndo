//! Whether the shop can pay money out to others. A connected provider account decides that, never a caller: it has to be ready, belong to an active package and be paid out by its provider. A private sandbox moves no money, so it records payouts without one.
use super::account_rpc::declares;
use crate::store::provider_accounts::{
    Account, ProviderPackage, accounts, packages, share_package_active, share_ready,
};
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::store::previews::is_private_sandbox;

/// The capability of a provider contract that stands in for an account whose provider does not say whether it pays out.
const CAPABILITY: &str = "payouts";

/// The package behind an account that can pay out now.
fn verified<'a>(packages: &'a [ProviderPackage], account: &Account) -> Option<&'a ProviderPackage> {
    let package = packages.iter().find(|p| p.id == account.app && p.active)?;
    let pays_out = account
        .pays_out
        .unwrap_or_else(|| declares(package, CAPABILITY));
    (account.ready && pays_out).then_some(package)
}

/// Whether a verified payout provider is connected now, or the shop is a private sandbox.
pub async fn connected(conn: &mut PgConnection, tenant: &str) -> Result<bool> {
    if is_private_sandbox(&mut *conn, tenant).await? {
        return Ok(true);
    }
    let packages = packages(&mut *conn, tenant).await?;
    let accounts = accounts(conn, tenant).await?;
    Ok(accounts
        .iter()
        .any(|account| verified(&packages, account).is_some()))
}

/// The same answer for the caller's transaction: the provider cannot be disconnected or uninstalled before it ends.
pub async fn hold(tx: &mut PgConnection, tenant: &str) -> Result<bool> {
    if is_private_sandbox(&mut *tx, tenant).await? {
        return Ok(true);
    }
    let packages = packages(&mut *tx, tenant).await?;
    for account in accounts(&mut *tx, tenant).await? {
        let Some(package) = verified(&packages, &account) else {
            continue;
        };
        let (app, channel) = (&account.app, &account.channel);
        if share_package_active(&mut *tx, tenant, app, &package.version).await?
            && share_ready(&mut *tx, tenant, app, channel, account.pays_out).await?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_account_decides_and_the_contract_only_where_it_is_silent() {
        let package = |id: &str, active, capability: &str| ProviderPackage {
            id: id.into(),
            version: "1.0.0".into(),
            active,
            contract: Some(json!({"apiVersion": "1", "methods": [{
                "id": "card", "name": {}, "currencies": [], "countries": [],
                "capabilities": [capability], "checkout": "redirect", "intent": "capture",
            }]})),
        };
        let packages = [
            package("plain", true, "capture"),
            package("declares", true, "payouts"),
            package("removed", false, "payouts"),
        ];
        for (app, ready, pays_out, expected) in [
            ("plain", true, Some(true), true),
            ("plain", true, None, false),
            ("plain", false, Some(true), false),
            ("declares", true, None, true),
            ("declares", true, Some(false), false),
            ("removed", true, Some(true), false),
            ("unknown", true, Some(true), false),
        ] {
            let account = Account {
                app: app.into(),
                channel: "default".into(),
                account_ref: "acct".into(),
                environment: "sandbox".into(),
                ready,
                updated_at: String::new(),
                pays_out,
            };
            assert_eq!(
                verified(&packages, &account).is_some(),
                expected,
                "{app} ready={ready} pays_out={pays_out:?}"
            );
        }
    }
}
