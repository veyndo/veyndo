//! Account facts needed by this component. Only requests with account context need an installed directory.
use sqlx::PgConnection;
use std::sync::OnceLock;
use veyndo_core::{PortFuture, Result, State, conflict};
use veyndo_pricing::customer::Address;
pub struct SelectedBuyer {
    pub email: String,
    pub group_name: String,
    pub company: Option<String>,
}
pub struct BuyerSnapshot {
    pub customer_number: String,
    pub email: String,
    pub profile: serde_json::Value,
    pub company: Option<String>,
}
pub struct CartDefaults {
    pub id: String,
    pub group_name: String,
    pub company: Option<String>,
    pub default_billing_address_id: Option<String>,
    pub default_shipping_address_id: Option<String>,
    pub profile: serde_json::Value,
}
pub trait BuyerAccounts: Send + Sync {
    fn live_buyer<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, Option<String>>;
    fn identify<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, String>;
    fn address<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        email: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Address>;
    fn lock_id<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Option<String>>;
    fn share_selected<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Option<SelectedBuyer>>;
    fn share_snapshot<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Option<BuyerSnapshot>>;
    /// The defaults of an account, held for the transaction that writes them into a cart; `None` when it is gone.
    fn cart_defaults<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<CartDefaults>>;
}
static ACCOUNTS: OnceLock<Box<dyn BuyerAccounts>> = OnceLock::new();
pub fn install_accounts(provider: Box<dyn BuyerAccounts>) {
    let _ = ACCOUNTS.set(provider);
}
pub(crate) fn accounts() -> Result<&'static dyn BuyerAccounts> {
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
