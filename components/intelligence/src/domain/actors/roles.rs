//! The roles of a simulated business, the businesses they form, the rights each role holds and the operations it knows.
use serde::{Deserialize, Serialize};

/// Someone who takes part in a simulated business.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Buys in the storefront with a customer account.
    Customer,
    /// Runs the shop: offers, capacity, approvals and company accounts.
    Merchant,
    /// Hands goods over, takes them back and ships.
    Employee,
    /// Settles payments, splits, payouts and refunds, and closes the books.
    Accounting,
    /// Sells through somebody else's marketplace.
    Partner,
    /// Answers purchase requests and delivers.
    Supplier,
    /// Buys for a company under its purchasing policy.
    Procurement,
}

impl Role {
    /// Every role, in the order reports show them.
    pub const ALL: [Self; 7] = [
        Self::Customer,
        Self::Merchant,
        Self::Employee,
        Self::Accounting,
        Self::Partner,
        Self::Supplier,
        Self::Procurement,
    ];

    /// The stable name of the role in requests and records.
    pub fn name(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Merchant => "merchant",
            Self::Employee => "employee",
            Self::Accounting => "accounting",
            Self::Partner => "partner",
            Self::Supplier => "supplier",
            Self::Procurement => "procurement",
        }
    }

    /// The role with this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.name() == name)
    }

    /// The rights of a staff role. A buyer has none: it signs in to a customer account of the storefront.
    pub fn rights(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Customer | Self::Procurement => None,
            Self::Merchant => Some(&[
                "catalog.read",
                "catalog.write",
                "settings.read",
                "settings.write",
                "orders.read",
                "customers.read",
                "customers.write",
                "b2b.read",
                "b2b.manage",
            ]),
            Self::Employee => Some(&[
                "catalog.read",
                "orders.read",
                "orders.write",
                "customers.pii",
            ]),
            Self::Accounting => Some(&[
                "orders.read",
                "orders.write",
                "payments.read",
                "payments.manage",
                "customers.pii",
            ]),
            Self::Partner => Some(&[
                "catalog.read",
                "catalog.write",
                "orders.read",
                "orders.write",
                "customers.pii",
            ]),
            Self::Supplier => Some(&[
                "catalog.read",
                "orders.read",
                "orders.write",
                "b2b.read",
                "b2b.manage",
                "customers.pii",
            ]),
        }
    }

    /// An operation of another role that the shop has to refuse to this one.
    pub fn forbidden(self) -> Operation {
        match self {
            Self::Customer | Self::Employee | Self::Accounting => Operation::OfferCreate,
            Self::Merchant | Self::Supplier => Operation::PayoutRelease,
            Self::Partner => Operation::SplitRecord,
            Self::Procurement => Operation::CompanyOpen,
        }
    }
}

/// The business a simulation runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Business {
    /// Things are booked for a time, handed over against a deposit and returned.
    Rental,
    /// Partners sell, the marketplace keeps a commission and pays out.
    Marketplace,
    /// A company asks for a quote and buys under its own policy.
    Supply,
}

impl Business {
    /// Every business.
    pub const ALL: [Self; 3] = [Self::Rental, Self::Marketplace, Self::Supply];

    /// The stable name of the business in requests and records.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rental => "rental",
            Self::Marketplace => "marketplace",
            Self::Supply => "supply",
        }
    }

    /// The business with this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|business| business.name() == name)
    }

    /// The four roles of the business.
    pub fn roles(self) -> [Role; 4] {
        let (buyer, helper) = match self {
            Self::Rental => (Role::Customer, Role::Employee),
            Self::Marketplace => (Role::Customer, Role::Partner),
            Self::Supply => (Role::Procurement, Role::Supplier),
        };
        [Role::Merchant, buyer, helper, Role::Accounting]
    }

    /// Who buys.
    pub fn buyer(self) -> Role {
        self.roles()[1]
    }

    /// The roles without which nothing happens: someone who sells and someone who buys.
    pub fn required(self) -> [Role; 2] {
        [Role::Merchant, self.buyer()]
    }
}

/// What a role can do. Every operation runs through a published interface of the shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operation {
    /// List a product.
    #[serde(rename = "offer.create")]
    OfferCreate,
    /// Hand in a product for approval.
    #[serde(rename = "offer.submit")]
    OfferSubmit,
    /// Publish a product a partner handed in.
    #[serde(rename = "offer.approve")]
    OfferApprove,
    /// Open the calendar of a rental product.
    #[serde(rename = "capacity.open")]
    CapacityOpen,
    /// Open a company account for a buyer.
    #[serde(rename = "company.open")]
    CompanyOpen,
    /// Create a customer account.
    #[serde(rename = "account.register")]
    AccountRegister,
    /// Ask for a company price.
    #[serde(rename = "quote.request")]
    QuoteRequest,
    /// Offer a company price.
    #[serde(rename = "quote.offer")]
    QuoteOffer,
    /// Accept a company price.
    #[serde(rename = "quote.accept")]
    QuoteAccept,
    /// Place an order.
    #[serde(rename = "order.place")]
    OrderPlace,
    /// Read an own order.
    #[serde(rename = "order.view")]
    OrderView,
    /// Record that the parcel left.
    #[serde(rename = "order.ship")]
    OrderShip,
    /// Record that the parcel arrived.
    #[serde(rename = "delivery.confirm")]
    DeliveryConfirm,
    /// Start a rental against a deposit.
    #[serde(rename = "rental.open")]
    RentalOpen,
    /// Hand the rented thing over.
    #[serde(rename = "rental.hand_over")]
    RentalHandOver,
    /// Record that the booked time was provided.
    #[serde(rename = "window.provide")]
    WindowProvide,
    /// Take the rented thing back.
    #[serde(rename = "rental.take_back")]
    RentalTakeBack,
    /// Claim damage from the deposit.
    #[serde(rename = "rental.claim_damage")]
    RentalClaimDamage,
    /// Close the rental and release what is left of the deposit.
    #[serde(rename = "rental.close")]
    RentalClose,
    /// Record that the payment arrived.
    #[serde(rename = "payment.settle")]
    PaymentSettle,
    /// Divide an order's money between partner and marketplace.
    #[serde(rename = "split.record")]
    SplitRecord,
    /// Pay a share out.
    #[serde(rename = "payout.release")]
    PayoutRelease,
    /// Refund part of a divided order.
    #[serde(rename = "split.refund")]
    SplitRefund,
    /// Compare open obligations and money of an order.
    #[serde(rename = "books.reconcile")]
    BooksReconcile,
    /// Read the ledger statement of an order.
    #[serde(rename = "statement.read")]
    StatementRead,
    /// Do nothing this turn.
    #[serde(rename = "wait")]
    Wait,
}

impl Operation {
    /// The stable name of the operation in records.
    pub fn name(self) -> &'static str {
        match self {
            Self::OfferCreate => "offer.create",
            Self::OfferSubmit => "offer.submit",
            Self::OfferApprove => "offer.approve",
            Self::CapacityOpen => "capacity.open",
            Self::CompanyOpen => "company.open",
            Self::AccountRegister => "account.register",
            Self::QuoteRequest => "quote.request",
            Self::QuoteOffer => "quote.offer",
            Self::QuoteAccept => "quote.accept",
            Self::OrderPlace => "order.place",
            Self::OrderView => "order.view",
            Self::OrderShip => "order.ship",
            Self::DeliveryConfirm => "delivery.confirm",
            Self::RentalOpen => "rental.open",
            Self::RentalHandOver => "rental.hand_over",
            Self::WindowProvide => "window.provide",
            Self::RentalTakeBack => "rental.take_back",
            Self::RentalClaimDamage => "rental.claim_damage",
            Self::RentalClose => "rental.close",
            Self::PaymentSettle => "payment.settle",
            Self::SplitRecord => "split.record",
            Self::PayoutRelease => "payout.release",
            Self::SplitRefund => "split.refund",
            Self::BooksReconcile => "books.reconcile",
            Self::StatementRead => "statement.read",
            Self::Wait => "wait",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_role_belongs_to_a_business_and_every_name_reads_back() {
        for role in Role::ALL {
            assert_eq!(Role::named(role.name()), Some(role));
            assert_eq!(json!(role), json!(role.name()));
            assert!(
                Business::ALL.iter().any(|b| b.roles().contains(&role)),
                "{role:?} takes part in no business"
            );
        }
        assert_eq!(Role::named("development_agent"), None);
        for business in Business::ALL {
            assert_eq!(Business::named(business.name()), Some(business));
            assert_eq!(json!(business), json!(business.name()));
            assert!(
                business
                    .required()
                    .iter()
                    .all(|r| business.roles().contains(r))
            );
            assert_eq!(business.buyer().rights(), None);
        }
    }

    #[test]
    fn a_forbidden_operation_needs_a_right_the_role_does_not_hold() {
        // What the shop demands for each of these operations.
        let needs = |operation| match operation {
            Operation::OfferCreate => "catalog.write",
            Operation::PayoutRelease | Operation::SplitRecord => "payments.manage",
            Operation::CompanyOpen => "b2b.manage",
            other => panic!("{other:?} is no boundary check"),
        };
        for role in Role::ALL {
            let right = needs(role.forbidden());
            assert!(!role.rights().unwrap_or(&[]).contains(&right), "{role:?}");
        }
    }

    #[test]
    fn an_operation_is_stored_under_its_name() {
        for operation in [
            Operation::OfferCreate,
            Operation::RentalClaimDamage,
            Operation::WindowProvide,
            Operation::Wait,
        ] {
            assert_eq!(json!(operation), json!(operation.name()));
        }
    }
}
