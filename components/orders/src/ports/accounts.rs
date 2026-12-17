//! Account facts needed by this component. Only requests with account context need an installed directory.

use std::sync::OnceLock;
use veyndo_core::{PortFuture, Result, State, conflict};
pub struct RedactedBuyer {
    pub id: String,
    pub active: bool,
    pub group_name: String,
    pub created: Option<String>,
}
pub trait OrderAccounts: Send + Sync {
    fn identify<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, String>;
    fn id_by_email<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<String>>;
    fn redacted<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<RedactedBuyer>>;
}
static ACCOUNTS: OnceLock<Box<dyn OrderAccounts>> = OnceLock::new();
pub fn install_accounts(provider: Box<dyn OrderAccounts>) {
    let _ = ACCOUNTS.set(provider);
}
pub(crate) fn accounts() -> Result<&'static dyn OrderAccounts> {
    ACCOUNTS
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| conflict("Customer accounts are unavailable"))
}
#[cfg(test)]
mod tests {
    #[test]
    fn account_access_without_directory_is_refused() {
        assert!(super::accounts().is_err());
    }
}
