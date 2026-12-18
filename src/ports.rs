//! The server's implementations of component ports whose owners the declaring component may not depend on; one file per declaring component.
use crate::foundation::App;
use crate::project::process_includes;

mod accounts;
pub(crate) mod apps;
#[cfg(feature = "b2b")]
mod b2b;
mod catalog;
pub(crate) mod checkout;
mod checkout_policy;
mod customers;
pub(crate) mod inference;
mod inventory;
mod marketing;
mod payments;
mod pricing;
mod procurement;
mod purchase_payments;
mod shipping;
mod shop;

/// Registers the ports that lower components look up at run time instead of receiving them from their caller.
pub(crate) fn register(a: &App) {
    if process_includes("catalog") {
        catalog::register(a);
    }
    if process_includes("customers") {
        customers::register(a);
    }
    if process_includes("shop") {
        shop::register(a);
    }
}

/// Registers every process-wide port implementation; repeated calls keep the first registration.
pub(crate) fn install() {
    veyndo_identity::store::credentials::install_providers(
        process_includes("shop"),
        process_includes("apps"),
    );
    if process_includes("inference") {
        veyndo_cognition::ports::install(Box::new(inference::Host));
    }
    if process_includes("apps") {
        veyndo_app_platform::ports::install_directory(Box::new(apps::Directory));
    }
    if process_includes("inventory") {
        veyndo_orders::ports::install_reservations(Box::new(inventory::Inventory));
        veyndo_payments::ports::install_reservations(Box::new(inventory::Inventory));
    }
    if process_includes("shipping") {
        veyndo_orders::ports::install_allocation(Box::new(shipping::Shipping));
        veyndo_app_platform::ports::install_booking(Box::new(shipping::Shipping));
    }
    if process_includes("customers") {
        veyndo_checkout::ports::install_sessions(Box::new(checkout::Sessions));
        veyndo_checkout::ports::install_accounts(Box::new(accounts::Accounts));
        veyndo_orders::ports::install_accounts(Box::new(accounts::Accounts));
    }
    // Channel admission is required for every checkout, including shops without campaigns.
    if process_includes("checkout") {
        // The date window uses only the transaction clock. It neither allocates nor books shipping.
        veyndo_checkout::ports::install_calendar(Box::new(shipping::Shipping));
        veyndo_checkout::ports::install_policy(Box::new(checkout_policy::Policy));
    }
    if process_includes("shop") {
        veyndo_marketing::ports::install_company_catalog(Box::new(procurement::Companies));
    }
    #[cfg(feature = "b2b")]
    if process_includes("b2b") {
        veyndo_orders::ports::install_budgets(Box::new(procurement::Companies));
        veyndo_checkout::ports::install_procurement(Box::new(procurement::Companies));
        veyndo_b2b::ports::install(Box::new(b2b::ProcurementRecords));
    }
    if process_includes("marketing") {
        veyndo_marketing::ports::install(Box::new(marketing::AutomationRecords));
    }
}
