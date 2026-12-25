//! The server's implementations of component ports whose owners the declaring component may not depend on; one file per declaring component.
use crate::foundation::App;

mod accounts;
pub(crate) mod apps;
#[cfg(feature = "b2b")]
mod b2b;
mod catalog;
pub(crate) mod checkout;
mod checkout_policy;
mod customers;
mod goals;
mod identity;
pub(crate) mod inference;
pub(crate) mod inventory;
mod marketing;
pub(crate) mod orders_kernel;
mod payments;
mod pricing;
mod procurement;
mod purchase_payments;
mod shipping;
mod shop;

/// Registers the ports that lower components look up at run time instead of receiving them from their caller.
pub(crate) fn register(a: &App) {
    catalog::register(a);
    customers::register(a);
    shop::register(a);
    crate::glass_ops_psp::install(a);
}

/// Registers every process-wide port implementation; repeated calls keep the first registration.
pub(crate) fn install() {
    veyndo_cognition::ports::install(Box::new(inference::Host));
    veyndo_identity::ports::install_scope(Box::new(identity::Scope));
    veyndo_app_platform::ports::install_directory(Box::new(apps::Directory));
    veyndo_catalog::ports::install_stock_books(Box::new(inventory::Books));
    veyndo_orders::ports::install_reservations(Box::new(inventory::Inventory));
    veyndo_payments::ports::install_reservations(Box::new(inventory::Inventory));
    if crate::project::process_includes("shipping") {
        veyndo_checkout::ports::install_calendar(Box::new(shipping::Shipping));
        veyndo_orders::ports::install_allocation(Box::new(shipping::Shipping));
        veyndo_app_platform::ports::install_booking(Box::new(shipping::Shipping));
    }
    if crate::project::process_includes("customers") {
        veyndo_checkout::ports::install_sessions(Box::new(checkout::Sessions));
        veyndo_checkout::ports::install_accounts(Box::new(accounts::Accounts));
        veyndo_orders::ports::install_accounts(Box::new(accounts::Accounts));
    }
    veyndo_orders::ports::install_carts(Box::new(checkout::OrderCartAdapter));
    veyndo_orders::ports::install_kernel(Box::new(orders_kernel::KernelOrderAdapter));
    veyndo_orders::ports::install_offers(Box::new(checkout_policy::Policy));
    veyndo_payments::ports::install_carts(Box::new(payments::PaymentCartAdapter));
    veyndo_studio::ports::install_business_records(Box::new(
        crate::modular_commerce::figures::Records,
    ));
    if crate::project::process_includes("marketing") {
        veyndo_checkout::ports::install_policy(Box::new(checkout_policy::Policy));
    }
    if crate::project::process_includes("intelligence") {
        veyndo_intelligence::ports::install_budgets(Box::new(goals::Goals));
    }
    veyndo_marketing::ports::install_company_catalog(Box::new(procurement::Companies));
    #[cfg(feature = "b2b")]
    if crate::project::process_includes("b2b") {
        veyndo_orders::ports::install_budgets(Box::new(procurement::Companies));
        veyndo_checkout::ports::install_procurement(Box::new(procurement::Companies));
    }
    #[cfg(feature = "b2b")]
    veyndo_b2b::ports::install(Box::new(b2b::ProcurementRecords));
    veyndo_marketing::ports::install(Box::new(marketing::AutomationRecords));
}
