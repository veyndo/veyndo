//! What a simulated business has come to so far and what each role can do next. Every fact in here was
//! answered by the shop: the run writes it down after each step and never decides it itself.
use super::roles::{Business, Operation, Role};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The state of an obligation that can be met now.
const READY: &str = "ready";
/// The state of an obligation that waits for an earlier one.
const PENDING: &str = "pending";
/// The obligation to pay.
pub const PAY: &str = "capture_payment";
/// The obligation to send the parcel.
pub const SHIP: &str = "ship_parcel";
/// The obligation to deliver the parcel.
pub const DELIVER: &str = "attest_delivery";
/// The obligation to provide the booked time.
pub const PROVIDE: &str = "capacity_1_provide";
/// The party that sells in a marketplace.
pub const SELLER: &str = "partner";
/// The marketplace as a party of its own split.
pub const PLATFORM: &str = "marketplace";

/// What an amount counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// Smallest unit of the shop's currency.
    Minor,
    /// Pieces of a product.
    Pieces,
}

/// The most a company spends on one purchase, at list prices. The approval policy a shop starts with
/// refuses company purchases above 100,000 minor units.
const PURCHASE_MINOR: i64 = 90_000;

/// The amounts a move allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Amount {
    /// What is counted.
    pub unit: Unit,
    /// The smallest amount.
    pub min: i64,
    /// The largest amount.
    pub max: i64,
    /// The distance between two amounts.
    pub step: i64,
}

impl Amount {
    fn minor(min: i64, max: i64, step: i64) -> Self {
        Self::new(Unit::Minor, min, max, step)
    }

    fn pieces(min: i64, max: i64) -> Self {
        Self::new(Unit::Pieces, min, max, 1)
    }

    fn new(unit: Unit, min: i64, max: i64, step: i64) -> Self {
        let min = min.max(1);
        Self {
            unit,
            min,
            max: max.max(min),
            step: step.max(1),
        }
    }

    /// How many amounts there are.
    pub fn count(&self) -> u64 {
        ((self.max - self.min) / self.step + 1) as u64
    }

    /// The amount at a position.
    pub fn nth(&self, position: u64) -> i64 {
        self.min + self.step * (position % self.count()) as i64
    }

    /// Whether the amount is one of them.
    pub fn admits(&self, amount: i64) -> bool {
        (self.min..=self.max).contains(&amount) && (amount - self.min) % self.step == 0
    }
}

/// Something a role can do now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    /// What is done.
    pub operation: Operation,
    /// What it is done to, by its name in this run.
    pub target: String,
    /// The amounts to choose from, when the operation needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Amount>,
}

impl Move {
    /// A move without an amount.
    pub fn on(operation: Operation, target: impl Into<String>) -> Self {
        Self {
            operation,
            target: target.into(),
            amount: None,
        }
    }

    /// A move with an amount from a range.
    pub fn with(operation: Operation, target: impl Into<String>, amount: Amount) -> Self {
        Self {
            amount: Some(amount),
            ..Self::on(operation, target)
        }
    }

    fn key(&self) -> String {
        format!("{} {}", self.operation.name(), self.target)
    }
}

/// A listed product.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offer {
    /// Its name in this run.
    pub name: String,
    /// The product.
    pub id: String,
    /// The price of one piece.
    pub price_minor: i64,
    /// Whether customers can see it.
    pub published: bool,
    /// The calendar of a rental product.
    pub calendar: Option<String>,
}

/// How far a purchase request got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuoteState {
    /// Waits for the supplier.
    #[default]
    Asked,
    /// Waits for the buyer.
    Offered,
    /// Can be ordered.
    Accepted,
    /// Has become an order.
    Ordered,
}

/// A purchase request of a company.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quote {
    /// Its name in this run.
    pub name: String,
    /// The request in the shop.
    pub id: String,
    /// The offer it asks for.
    pub offer: String,
    /// How many pieces.
    pub quantity: i64,
    /// The revision the next change names.
    pub revision: i64,
    /// How far it got.
    pub state: QuoteState,
}

/// A rental with a deposit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rental {
    /// The rental in the shop.
    pub id: String,
    /// Reserved, handed over, returned, damaged or closed.
    pub state: String,
    /// The revision the next change names.
    pub revision: i64,
    /// The deposit.
    pub deposit_minor: i64,
}

/// The division of an order's money.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Split {
    /// The revision the next change names.
    pub revision: i64,
    /// Every party's share.
    pub shares: BTreeMap<String, i64>,
    /// The parties already paid.
    pub paid: BTreeSet<String>,
    /// What went back to the buyer.
    pub refunded_minor: i64,
}

/// An order as the shop reported it last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deal {
    /// Its name in this run.
    pub name: String,
    /// The order.
    pub id: String,
    /// Its agreement in the ledger.
    pub agreement: String,
    /// What was ordered: an offer or an accepted quote.
    pub source: String,
    /// The amount the checkout charged.
    pub total_minor: i64,
    /// Every obligation and its state.
    pub obligations: BTreeMap<String, String>,
    /// Every ledger account and its balance.
    pub accounts: BTreeMap<String, i64>,
    /// The calendar the order booked.
    pub calendar: Option<String>,
    /// The rental, once it is open.
    pub rental: Option<Rental>,
    /// The division of the money, once it is recorded.
    pub split: Option<Split>,
    /// Whether the buyer looked at it.
    pub viewed: bool,
    /// Whether the books were compared.
    pub reconciled: bool,
    /// Whether the statement was read.
    pub stated: bool,
}

impl Deal {
    fn is(&self, obligation: &str, state: &str) -> bool {
        self.obligations.get(obligation).is_some_and(|s| s == state)
    }

    fn ready(&self, obligation: &str) -> bool {
        self.is(obligation, READY)
    }

    /// Whether the obligation exists and still has to be met.
    fn open(&self, obligation: &str) -> bool {
        self.ready(obligation) || self.is(obligation, PENDING)
    }

    /// What the buyer still owes.
    pub fn receivable_minor(&self) -> i64 {
        self.accounts
            .iter()
            .filter(|(id, _)| id.starts_with("acct:receivable:"))
            .map(|(_, balance)| balance)
            .sum()
    }
}

/// Everything a run knows about its business.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    /// The business.
    pub business: Business,
    /// Who takes part.
    pub roles: Vec<Role>,
    /// The buyer's customer account.
    pub account: Option<String>,
    /// Whether the buyer may purchase for its company.
    pub company: bool,
    /// The listed products.
    pub offers: Vec<Offer>,
    /// The purchase requests.
    pub quotes: Vec<Quote>,
    /// The orders.
    pub orders: Vec<Deal>,
    /// The last balance of every ledger account. Orders of the same seller share the seller's account.
    pub accounts: BTreeMap<String, i64>,
    /// Moves the shop turned down; nobody tries them again.
    pub declined: BTreeSet<String>,
}

impl World {
    /// A business that has not started yet.
    pub fn new(business: Business, roles: Vec<Role>) -> Self {
        Self {
            business,
            roles,
            account: None,
            company: false,
            offers: Vec::new(),
            quotes: Vec::new(),
            orders: Vec::new(),
            accounts: BTreeMap::new(),
            declined: BTreeSet::new(),
        }
    }

    /// Whether the role takes part.
    pub fn has(&self, role: Role) -> bool {
        self.roles.contains(&role)
    }

    /// The offer of this name.
    pub fn offer(&self, name: &str) -> Option<&Offer> {
        self.offers.iter().find(|offer| offer.name == name)
    }

    /// The quote of this name.
    pub fn quote(&self, name: &str) -> Option<&Quote> {
        self.quotes.iter().find(|quote| quote.name == name)
    }

    /// The order of this name.
    pub fn order(&self, name: &str) -> Option<&Deal> {
        self.orders.iter().find(|deal| deal.name == name)
    }

    /// Remembers a move the shop turned down.
    pub fn decline(&mut self, step: &Move) {
        self.declined.insert(step.key());
    }

    /// How many products the business lists.
    fn assortment(&self) -> usize {
        2
    }

    /// How many orders the business takes.
    fn demand(&self) -> usize {
        match self.business {
            Business::Rental | Business::Marketplace => 3,
            Business::Supply => 2,
        }
    }

    /// What the role can do now, in a fixed order.
    pub fn moves(&self, role: Role) -> Vec<Move> {
        if !self.has(role) {
            return Vec::new();
        }
        let mut moves = match role {
            Role::Merchant => self.merchant(),
            Role::Customer => self.customer(),
            Role::Procurement => self.procurement(),
            Role::Employee => self.employee(),
            Role::Partner => self.partner(),
            Role::Supplier => self.supplier(),
            Role::Accounting => self.accounting(),
        };
        moves.retain(|step| !self.declined.contains(&step.key()));
        moves
    }

    fn listing(&self, operation: Operation) -> Vec<Move> {
        if self.offers.len() >= self.assortment() {
            return Vec::new();
        }
        let name = format!("offer-{}", self.offers.len() + 1);
        vec![Move::with(
            operation,
            name,
            Amount::minor(1_000, 9_000, 100),
        )]
    }

    fn merchant(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        if !self.has(Role::Partner) {
            moves.extend(self.listing(Operation::OfferCreate));
        }
        for offer in &self.offers {
            if !offer.published {
                moves.push(Move::on(Operation::OfferApprove, &offer.name));
            }
            if self.business == Business::Rental && offer.calendar.is_none() {
                moves.push(Move::on(Operation::CapacityOpen, &offer.name));
            }
        }
        if self.business == Business::Supply && self.account.is_some() && !self.company {
            moves.push(Move::on(Operation::CompanyOpen, "company"));
        }
        moves
    }

    /// The products a buyer can order now.
    fn purchasable(&self) -> impl Iterator<Item = &Offer> {
        self.offers.iter().filter(|offer| {
            offer.published && (self.business != Business::Rental || offer.calendar.is_some())
        })
    }

    fn customer(&self) -> Vec<Move> {
        if self.account.is_none() {
            return vec![Move::on(Operation::AccountRegister, "account")];
        }
        let mut moves = self.unread();
        if self.orders.len() < self.demand() {
            for offer in self.purchasable() {
                moves.push(if self.business == Business::Rental {
                    Move::on(Operation::OrderPlace, &offer.name)
                } else {
                    Move::with(Operation::OrderPlace, &offer.name, Amount::pieces(1, 3))
                });
            }
        }
        moves
    }

    /// Orders the buyer has not looked at yet.
    fn unread(&self) -> Vec<Move> {
        self.orders
            .iter()
            .filter(|deal| !deal.viewed)
            .map(|deal| Move::on(Operation::OrderView, &deal.name))
            .collect()
    }

    fn procurement(&self) -> Vec<Move> {
        if self.account.is_none() {
            return vec![Move::on(Operation::AccountRegister, "account")];
        }
        let mut moves = self.unread();
        if !self.company {
            return moves;
        }
        for quote in &self.quotes {
            match quote.state {
                QuoteState::Offered => moves.push(Move::on(Operation::QuoteAccept, &quote.name)),
                QuoteState::Accepted => moves.push(Move::on(Operation::OrderPlace, &quote.name)),
                QuoteState::Asked | QuoteState::Ordered => {}
            }
        }
        let started = self.orders.len()
            + self
                .quotes
                .iter()
                .filter(|quote| quote.state != QuoteState::Ordered)
                .count();
        if started < self.demand() {
            // Without a supplier nobody answers a request, so the company orders at the list price.
            let operation = if self.has(Role::Supplier) {
                Operation::QuoteRequest
            } else {
                Operation::OrderPlace
            };
            moves.extend(self.purchasable().map(|offer| {
                let most = (PURCHASE_MINOR / offer.price_minor.max(1)).clamp(5, 50);
                Move::with(operation, &offer.name, Amount::pieces(5, most))
            }));
        }
        moves
    }

    fn employee(&self) -> Vec<Move> {
        let mut moves = self.shipping();
        for deal in &self.orders {
            let Some(rental) = &deal.rental else {
                if deal.calendar.is_some() {
                    moves.push(Move::with(
                        Operation::RentalOpen,
                        &deal.name,
                        Amount::minor(2_000, 20_000, 500),
                    ));
                }
                continue;
            };
            match rental.state.as_str() {
                "reserved" => moves.push(Move::on(Operation::RentalHandOver, &deal.name)),
                "handed_over" => moves.push(Move::on(Operation::RentalTakeBack, &deal.name)),
                "returned" => {
                    moves.push(Move::with(
                        Operation::RentalClaimDamage,
                        &deal.name,
                        Amount::minor(100, rental.deposit_minor, 100),
                    ));
                    moves.push(Move::on(Operation::RentalClose, &deal.name));
                }
                "damaged" => moves.push(Move::on(Operation::RentalClose, &deal.name)),
                _ => {}
            }
            if rental.state != "reserved" && deal.ready(PROVIDE) {
                moves.push(Move::on(Operation::WindowProvide, &deal.name));
            }
        }
        moves
    }

    fn partner(&self) -> Vec<Move> {
        let mut moves = self.listing(Operation::OfferSubmit);
        moves.extend(self.shipping());
        moves
    }

    fn supplier(&self) -> Vec<Move> {
        let mut moves: Vec<Move> = self
            .quotes
            .iter()
            .filter(|quote| quote.state == QuoteState::Asked)
            .filter_map(|quote| {
                let price = self.offer(&quote.offer)?.price_minor;
                Some(Move::with(
                    Operation::QuoteOffer,
                    &quote.name,
                    Amount::minor(price * 7 / 10, price * 95 / 100, 1),
                ))
            })
            .collect();
        moves.extend(self.shipping());
        moves
    }

    /// Parcels that can leave and parcels that can arrive.
    fn shipping(&self) -> Vec<Move> {
        self.orders
            .iter()
            .flat_map(|deal| {
                [
                    (SHIP, Operation::OrderShip),
                    (DELIVER, Operation::DeliveryConfirm),
                ]
                .into_iter()
                .filter(|(obligation, _)| deal.ready(obligation))
                .map(|(_, operation)| Move::on(operation, &deal.name))
            })
            .collect()
    }

    fn accounting(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        for deal in &self.orders {
            if deal.ready(PAY) {
                moves.push(Move::on(Operation::PaymentSettle, &deal.name));
                continue;
            }
            if deal.stated {
                continue;
            }
            if deal.reconciled {
                moves.push(Move::on(Operation::StatementRead, &deal.name));
                continue;
            }
            match &deal.split {
                Some(split) => {
                    moves.extend(
                        split
                            .shares
                            .keys()
                            .filter(|party| !split.paid.contains(*party))
                            .map(|party| {
                                Move::on(Operation::PayoutRelease, format!("{}/{party}", deal.name))
                            }),
                    );
                    if split.refunded_minor == 0 {
                        moves.push(Move::with(
                            Operation::SplitRefund,
                            &deal.name,
                            Amount::minor(100, deal.total_minor / 2, 1),
                        ));
                    }
                }
                None if self.has(Role::Partner) && !deal.open(PAY) => moves.push(Move::with(
                    Operation::SplitRecord,
                    &deal.name,
                    Amount::minor(deal.total_minor / 20, deal.total_minor / 5, 1),
                )),
                None => {}
            }
            if self.finished(deal) {
                moves.push(Move::on(Operation::BooksReconcile, &deal.name));
            }
        }
        moves
    }

    /// Whether everybody who takes part has done their part of an order.
    fn finished(&self, deal: &Deal) -> bool {
        let ships = [Role::Employee, Role::Partner, Role::Supplier]
            .into_iter()
            .any(|role| self.has(role));
        let delivered = !ships || !(deal.open(SHIP) || deal.open(DELIVER));
        let returned = !self.has(Role::Employee)
            || deal.calendar.is_none()
            || deal
                .rental
                .as_ref()
                .is_some_and(|rental| rental.state == "closed")
                && !deal.open(PROVIDE);
        let shared = !self.has(Role::Partner)
            || deal
                .split
                .as_ref()
                .is_some_and(|split| split.paid.len() == split.shares.len());
        delivered && returned && shared && !deal.open(PAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(moves: &[Move]) -> Vec<String> {
        moves.iter().map(Move::key).collect()
    }

    fn deal(name: &str, open: &[(&str, &str)]) -> Deal {
        Deal {
            name: name.into(),
            total_minor: 10_000,
            obligations: open
                .iter()
                .map(|(node, state)| ((*node).to_owned(), (*state).to_owned()))
                .collect(),
            viewed: true,
            ..Deal::default()
        }
    }

    #[test]
    fn a_rental_goes_from_the_listing_to_the_closed_deposit() {
        let mut world = World::new(Business::Rental, Business::Rental.roles().to_vec());
        assert_eq!(
            names(&world.moves(Role::Customer)),
            ["account.register account"]
        );
        assert_eq!(
            names(&world.moves(Role::Merchant)),
            ["offer.create offer-1"]
        );
        world.account = Some("c".into());
        assert!(world.moves(Role::Customer).is_empty(), "nothing is listed");
        world.offers.push(Offer {
            name: "offer-1".into(),
            published: true,
            ..Offer::default()
        });
        assert!(world.moves(Role::Customer).is_empty(), "no calendar yet");
        world.offers[0].calendar = Some("pool".into());
        assert_eq!(names(&world.moves(Role::Customer)), ["order.place offer-1"]);
        world.orders.push(Deal {
            calendar: Some("pool".into()),
            ..deal("order-1", &[(PAY, "ready"), (PROVIDE, "ready")])
        });
        assert_eq!(names(&world.moves(Role::Employee)), ["rental.open order-1"]);
        assert_eq!(
            names(&world.moves(Role::Accounting)),
            ["payment.settle order-1"]
        );
        let mut at = |state: &str| {
            world.orders[0].rental = Some(Rental {
                state: state.into(),
                deposit_minor: 5_000,
                ..Rental::default()
            });
            names(&world.moves(Role::Employee))
        };
        assert_eq!(at("reserved"), ["rental.hand_over order-1"]);
        assert_eq!(
            at("handed_over"),
            ["rental.take_back order-1", "window.provide order-1"]
        );
        assert_eq!(
            at("returned"),
            [
                "rental.claim_damage order-1",
                "rental.close order-1",
                "window.provide order-1"
            ]
        );
        assert_eq!(
            at("damaged"),
            ["rental.close order-1", "window.provide order-1"]
        );
        world.orders[0]
            .obligations
            .extend([PAY, PROVIDE].map(|node| (node.to_owned(), "satisfied".to_owned())));
        assert!(world.moves(Role::Accounting).is_empty(), "still rented");
        world.orders[0].rental.as_mut().unwrap().state = "closed".into();
        assert!(world.moves(Role::Employee).is_empty());
        assert_eq!(
            names(&world.moves(Role::Accounting)),
            ["books.reconcile order-1"]
        );
        world.orders[0].reconciled = true;
        assert_eq!(
            names(&world.moves(Role::Accounting)),
            ["statement.read order-1"]
        );
        world.orders[0].stated = true;
        assert!(world.moves(Role::Accounting).is_empty());
    }

    #[test]
    fn a_marketplace_divides_paid_orders_only_and_pays_every_share_once() {
        let mut world = World::new(
            Business::Marketplace,
            Business::Marketplace.roles().to_vec(),
        );
        assert!(world.moves(Role::Merchant).is_empty(), "partners sell here");
        assert_eq!(names(&world.moves(Role::Partner)), ["offer.submit offer-1"]);
        world.orders.push(deal("order-1", &[(PAY, "pending")]));
        assert!(world.moves(Role::Accounting).is_empty(), "not paid yet");
        world.orders[0]
            .obligations
            .insert(PAY.into(), "satisfied".into());
        let split = world.moves(Role::Accounting);
        assert_eq!(names(&split), ["split.record order-1"]);
        let commission = split[0].amount.unwrap();
        assert_eq!((commission.min, commission.max), (500, 2_000));
        world.orders[0].split = Some(Split {
            shares: [(SELLER.to_owned(), 9_000), (PLATFORM.to_owned(), 1_000)].into(),
            ..Split::default()
        });
        assert_eq!(
            names(&world.moves(Role::Accounting)),
            [
                "payout.release order-1/marketplace",
                "payout.release order-1/partner",
                "split.refund order-1"
            ]
        );
        let recorded = world.orders[0].split.as_mut().unwrap();
        recorded.paid = [SELLER.to_owned(), PLATFORM.to_owned()].into();
        recorded.refunded_minor = 10;
        assert_eq!(
            names(&world.moves(Role::Accounting)),
            ["books.reconcile order-1"]
        );
    }

    #[test]
    fn a_company_buys_what_its_supplier_quoted() {
        let mut world = World::new(Business::Supply, Business::Supply.roles().to_vec());
        world.account = Some("c".into());
        world.offers.push(Offer {
            name: "offer-1".into(),
            price_minor: 1_000,
            published: true,
            ..Offer::default()
        });
        assert!(world.moves(Role::Procurement).is_empty(), "no company yet");
        assert!(names(&world.moves(Role::Merchant)).contains(&"company.open company".to_owned()));
        world.company = true;
        assert_eq!(
            names(&world.moves(Role::Procurement)),
            ["quote.request offer-1"]
        );
        for (price, most) in [(1_000, 50), (4_000, 22), (9_000, 10)] {
            world.offers[0].price_minor = price;
            let pieces = world.moves(Role::Procurement)[0].amount.unwrap();
            assert_eq!((pieces.min, pieces.max), (5, most), "{price}");
        }
        world.offers[0].price_minor = 1_000;
        world.quotes.push(Quote {
            name: "quote-1".into(),
            offer: "offer-1".into(),
            ..Quote::default()
        });
        let answer = world.moves(Role::Supplier);
        assert_eq!(names(&answer), ["quote.offer quote-1"]);
        let price = answer[0].amount.unwrap();
        assert_eq!((price.min, price.max), (700, 950));
        world.quotes[0].state = QuoteState::Accepted;
        assert!(names(&world.moves(Role::Procurement)).contains(&"order.place quote-1".to_owned()));
        world.roles.retain(|role| *role != Role::Supplier);
        world.quotes.clear();
        assert_eq!(
            names(&world.moves(Role::Procurement)),
            ["order.place offer-1"],
            "without a supplier the company orders at the list price"
        );
    }

    #[test]
    fn a_declined_move_is_not_offered_again_and_absent_roles_do_nothing() {
        let mut world = World::new(Business::Rental, vec![Role::Merchant, Role::Customer]);
        let listing = world.moves(Role::Merchant).remove(0);
        world.decline(&listing);
        assert!(world.moves(Role::Merchant).is_empty());
        assert!(world.moves(Role::Accounting).is_empty());
        assert!(world.moves(Role::Partner).is_empty());
    }

    #[test]
    fn amounts_cover_their_range_and_nothing_else() {
        let range = Amount::minor(100, 1_050, 100);
        assert_eq!(range.count(), 10);
        assert_eq!(
            (range.nth(0), range.nth(9), range.nth(10)),
            (100, 1_000, 100)
        );
        assert!(range.admits(1_000) && !range.admits(1_050) && !range.admits(150));
        let tiny = Amount::minor(0, 0, 0);
        assert_eq!((tiny.min, tiny.max, tiny.count()), (1, 1, 1));
    }
}
