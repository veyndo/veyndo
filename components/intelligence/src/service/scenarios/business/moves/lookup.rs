//! What came of a step whose answer never reached the run. The role looks its work up through its own
//! interfaces, so that the record names everything the shop did and nothing is done twice.
use super::{
    Answer, CART, COMMERCE, Cart, Change, Done, Problem, RentalView, SESSION, Turn, lenient,
    lenient_list, view,
};
use crate::domain::actors::roles::{Operation, Role};
use crate::domain::actors::rules::Choice;
use crate::domain::actors::world::{DELIVER, PAY, PROVIDE, SHIP};
use serde::Deserialize;
use serde_json::{Value, json};

/// The state of an obligation that was met.
const MET: &str = "satisfied";

/// What the shop did; nothing when it did not do it.
type Found = Result<Option<Done>, Problem>;

impl Turn<'_, '_> {
    /// Finds out whether the shop did what the role chose. `seen` are the obligations and accounts that
    /// changed since the last recorded step. A step that only reads is taken again.
    pub async fn look_up(&mut self, role: Role, choice: &Choice, seen: &[Change]) -> Found {
        let target = choice.step.target.as_str();
        let amount = choice.amount.unwrap_or_default();
        let met = |obligation: &str| {
            let name = format!("{target}/{obligation}");
            let met = seen.iter().any(|change| {
                change.record == "obligation" && change.name == name && change.to == MET
            });
            Ok(met.then(Done::default))
        };
        match choice.step.operation {
            Operation::OfferCreate => self.find_offer(role, target, amount, true).await,
            Operation::OfferSubmit => self.find_offer(role, target, amount, false).await,
            Operation::OfferApprove => self.find_approval(role, target).await,
            Operation::CapacityOpen => self.find_calendar(role, target).await,
            Operation::CompanyOpen => self.open_company(role, true).await.map(Some),
            Operation::AccountRegister => self.find_account(role).await,
            Operation::QuoteRequest => self.find_quote(role, target, amount).await,
            Operation::QuoteOffer | Operation::QuoteAccept => self.find_answer(role, target).await,
            Operation::OrderPlace => self.find_order(role, target).await,
            Operation::OrderShip => met(SHIP),
            Operation::DeliveryConfirm => met(DELIVER),
            Operation::WindowProvide => met(PROVIDE),
            Operation::PaymentSettle => met(PAY),
            Operation::RentalOpen
            | Operation::RentalHandOver
            | Operation::RentalTakeBack
            | Operation::RentalClaimDamage
            | Operation::RentalClose => self.find_rental(role, target, amount, seen).await,
            Operation::SplitRecord | Operation::SplitRefund => {
                self.find_split(role, target, amount, seen).await
            }
            Operation::PayoutRelease => self.find_payout(role, target, seen).await,
            Operation::OrderView | Operation::BooksReconcile | Operation::StatementRead => {
                self.take(role, choice).await.map(Some)
            }
            Operation::Wait => Ok(None),
        }
    }

    async fn stored_offer(
        &mut self,
        role: Role,
        name: &str,
    ) -> Result<Option<StoredProduct>, Problem> {
        let path = format!("/api/merchant/products/{}", self.id(name));
        let answer = self.desk.get(role, &path, &[]).await;
        Ok(unless(404, answer)?.map(|product| view(&product)))
    }

    async fn find_offer(
        &mut self,
        role: Role,
        name: &str,
        price_minor: i64,
        published: bool,
    ) -> Found {
        let stored = self.stored_offer(role, name).await?;
        Ok(stored.map(|_| self.listed(name, price_minor, published)))
    }

    async fn find_approval(&mut self, role: Role, name: &str) -> Found {
        let stored = self.stored_offer(role, name).await?;
        let approved = stored.is_some_and(|product| product.catalog.active);
        Ok(approved.then(|| self.approved(name)))
    }

    /// Calendars and rentals of the shop, and the divided money for whoever may see amounts.
    async fn overview(&mut self, role: Role) -> Result<Overview, Problem> {
        let path = format!("{COMMERCE}/overview");
        Ok(view(&self.desk.get(role, &path, &[]).await?))
    }

    async fn find_calendar(&mut self, role: Role, name: &str) -> Found {
        let key = self.calendar(name);
        let pools = self.overview(role).await?.pools;
        let open = pools.iter().any(|pool| pool.resource_key == key);
        Ok(open.then(|| self.calendar_opened(name)))
    }

    /// Signs the buyer in, which the shop refuses when there is no such account.
    async fn find_account(&mut self, role: Role) -> Found {
        let opened = self
            .desk
            .post(role, "/store-api/checkout/cart", json!({}), &[])
            .await?;
        let token = view::<Cart>(&opened)
            .token
            .ok_or(Problem::missing("cart"))?;
        let body = json!({"email":self.email(),"password":self.sessions.password});
        let answer = self
            .desk
            .post(
                role,
                "/store-api/account/login",
                body,
                &[(CART, token.as_str())],
            )
            .await;
        match unless(401, answer)? {
            Some(answer) => self.signed_in(role, &answer).await.map(Some),
            None => Ok(None),
        }
    }

    /// The quotes the role sees: a buyer its own, the supplier all of them.
    async fn quotes(&mut self, role: Role) -> Result<Vec<StoredQuote>, Problem> {
        let answer = if role.rights().is_none() {
            let customer = self.sessions.customer.clone();
            let body = json!({"unitId":self.id("company")});
            let session = [(SESSION, customer.as_str())];
            self.desk
                .post(role, "/store-api/b2b/quotes", body, &session)
                .await?
        } else {
            self.desk
                .post(role, "/api/b2b/quotes.merchant", json!({}), &[])
                .await?
        };
        Ok(view::<Quotes>(&answer).elements)
    }

    async fn find_quote(&mut self, role: Role, offer: &str, quantity: i64) -> Found {
        let stored = self.quotes(role).await?;
        let new = stored
            .into_iter()
            .find(|quote| self.world.quotes.iter().all(|known| known.id != quote.id));
        Ok(new.map(|quote| self.quoted(offer, quantity, quote.id, quote.revision)))
    }

    /// Whether the supplier's offer, or the buyer's acceptance, reached the quote.
    async fn find_answer(&mut self, role: Role, name: &str) -> Found {
        let quote = self.quote(name)?;
        let stored = self.quotes(role).await?;
        let stored = stored.into_iter().find(|stored| stored.id == quote.id);
        let stored = stored.ok_or(Problem::missing("quote"))?;
        Ok(match (role.rights(), stored.state.as_str()) {
            (Some(_), "offered") => Some(self.quote_offered(&quote, stored.revision)),
            (None, "accepted") => Some(self.quote_accepted(&quote)),
            _ => None,
        })
    }

    /// The account belongs to this run alone: an order the run does not know is the one it looks for.
    async fn find_order(&mut self, role: Role, target: &str) -> Found {
        let customer = self.sessions.customer.clone();
        let session = [(SESSION, customer.as_str())];
        let answer = self
            .desk
            .get(role, "/store-api/account/orders", &session)
            .await?;
        let new = view::<Orders>(&answer)
            .elements
            .into_iter()
            .find(|order| self.world.orders.iter().all(|known| known.id != order.id));
        let Some(order) = new else { return Ok(None) };
        let total = order.cart.price.total_minor;
        let total = total
            .and_then(|total| total.parse().ok())
            .ok_or(Problem::missing("exact total"))?;
        Ok(Some(self.ordered(target, order.id, total)))
    }

    async fn find_rental(
        &mut self,
        role: Role,
        name: &str,
        deposit_minor: i64,
        seen: &[Change],
    ) -> Found {
        let id = self.rental(name);
        let known = self.deal(name)?.rental;
        let rentals = self.overview(role).await?.rentals;
        let Some(stored) = rentals.into_iter().find(|rental| rental.id == id) else {
            return not_listed(seen, "rental");
        };
        let now = RentalView {
            state: Some(stored.state),
            revision: stored.revision,
        };
        match known {
            None => self.rental_opened(name, deposit_minor, now).map(Some),
            Some(rental) if rental.revision == now.revision => Ok(None),
            Some(rental) => self.rental_moved(name, &rental, now).map(Some),
        }
    }

    async fn stored_split(
        &mut self,
        role: Role,
        order: &str,
    ) -> Result<Option<StoredSplit>, Problem> {
        let splits = self.overview(role).await?.splits;
        Ok(splits.into_iter().find(|split| split.order_id == order))
    }

    /// The division of an order's money, or a refund from it once it is known.
    async fn find_split(&mut self, role: Role, name: &str, amount: i64, seen: &[Change]) -> Found {
        let deal = self.deal(name)?;
        let Some(stored) = self.stored_split(role, &deal.id).await? else {
            return not_listed(seen, "division of the money");
        };
        Ok(match &deal.split {
            None => Some(self.divided(&deal, amount, stored.revision)),
            Some(known) if known.refunded_minor < stored.refunded_minor => {
                Some(self.refunded(&deal, amount))
            }
            Some(_) => None,
        })
    }

    async fn find_payout(&mut self, role: Role, target: &str, seen: &[Change]) -> Found {
        let (deal, party) = self.payee(target)?;
        let Some(stored) = self.stored_split(role, &deal.id).await? else {
            return not_listed(seen, "division of the money");
        };
        let paid = stored.released_parties.contains(&self.id(&party));
        let share = deal
            .split
            .as_ref()
            .and_then(|split| split.shares.get(&party).copied());
        Ok(paid.then(|| self.paid_out(&deal, party, json!(share))))
    }
}

/// The shop lists only its newest records. One that is not among them was not touched if nothing about the
/// orders changed; otherwise the run must not claim that nothing happened.
fn not_listed(seen: &[Change], record: &str) -> Found {
    if seen.is_empty() {
        Ok(None)
    } else {
        Err(Problem::missing(record))
    }
}

/// An answer whose refusal with this status means that there is nothing.
fn unless(status: u16, answer: Answer) -> Result<Option<Value>, Problem> {
    match answer {
        Ok(found) => Ok(Some(found)),
        Err(problem) if problem.status == status => Ok(None),
        Err(problem) => Err(problem),
    }
}

/// A product as the product editor reads it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct StoredProduct {
    #[serde(deserialize_with = "lenient")]
    catalog: Listing,
}

/// Whether customers can see a product.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Listing {
    #[serde(deserialize_with = "lenient")]
    active: bool,
}

/// The records of the commerce overview.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Overview {
    #[serde(deserialize_with = "lenient_list")]
    pools: Vec<Pool>,
    #[serde(deserialize_with = "lenient_list")]
    rentals: Vec<StoredRental>,
    #[serde(deserialize_with = "lenient_list")]
    splits: Vec<StoredSplit>,
}

/// A calendar.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Pool {
    resource_key: String,
}

/// A rental.
#[derive(Deserialize, Default)]
#[serde(default)]
struct StoredRental {
    id: String,
    state: String,
    revision: i64,
}

/// The division of an order's money.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct StoredSplit {
    order_id: String,
    released_parties: Vec<String>,
    refunded_minor: i64,
    revision: i64,
}

/// A list of quotes.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Quotes {
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<StoredQuote>,
}

/// A quote.
#[derive(Deserialize, Default)]
#[serde(default)]
struct StoredQuote {
    id: String,
    state: String,
    revision: i64,
}

/// The buyer's orders.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Orders {
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<StoredOrder>,
}

/// An order with the cart it was placed from.
#[derive(Deserialize, Default)]
#[serde(default)]
struct StoredOrder {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    cart: Cart,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_outside_the_shop_s_list_counts_as_untouched_only_if_the_orders_did_not_change() {
        assert!(matches!(not_listed(&[], "rental"), Ok(None)));
        let moved = Change {
            record: "obligation".into(),
            name: "order-1/rental_1_hand_over".into(),
            id: "o".into(),
            from: json!("ready"),
            to: json!(MET),
        };
        assert!(not_listed(&[moved], "rental").is_err());
    }
}
