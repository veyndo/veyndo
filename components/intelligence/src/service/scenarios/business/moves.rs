//! What each operation of a simulated role sends to the shop. A move changes the run's picture of the
//! business only with what the shop answered.
use super::desk::{Answer, Desk, Problem};
use crate::domain::actors::roles::{Operation, Role};
use crate::domain::actors::rules::Choice;
use crate::domain::actors::world::{
    Deal, Offer, PLATFORM, PROVIDE, Quote, QuoteState, Rental, SELLER, Split, World,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_core::uid;
mod lookup;

/// The commerce interface of the merchant API.
const COMMERCE: &str = "/api/merchant/commerce";
/// The header that carries a customer's session.
const SESSION: &str = "x-customer-token";
/// The header that carries a cart.
const CART: &str = "sw-context-token";
/// One day in seconds.
const DAY: i64 = 86_400;

/// What a move found or changed, beside the shop's own records of orders.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// The kind of record.
    pub record: String,
    /// Its name in this run.
    pub name: String,
    /// Its ID in the shop.
    pub id: String,
    /// What it was; null for a new record.
    pub from: Value,
    /// What it became.
    pub to: Value,
}

impl Change {
    fn made(record: &str, name: &str, id: &str, to: &str) -> Self {
        Self::moved(record, name, id, Value::Null, to)
    }

    fn moved(record: &str, name: &str, id: &str, from: impl Into<Value>, to: &str) -> Self {
        Self {
            record: record.into(),
            name: name.into(),
            id: id.into(),
            from: from.into(),
            to: json!(to),
        }
    }
}

/// What a move led to.
#[derive(Debug, Default)]
pub struct Done {
    /// The records it changed.
    pub changes: Vec<Change>,
    /// What a reading move found.
    pub found: Value,
}

impl Done {
    fn changed(change: Change) -> Self {
        Self {
            changes: vec![change],
            found: Value::Null,
        }
    }
}

type Outcome = std::result::Result<Done, Problem>;

/// The sessions of the simulated buyer. They stay in the run's private checkpoint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sessions {
    /// The customer session.
    pub customer: String,
    /// The password of the customer account; the account outlives a session that was lost with an answer.
    pub password: String,
    /// The cart of every purchase request, by its name.
    pub carts: BTreeMap<String, String>,
}

/// How the buyer pays and where the parcel goes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Purchase {
    /// The simulated payment method.
    pub payment: String,
    /// The shipping method.
    pub shipping: String,
    /// The delivery country.
    pub country: String,
    /// Its first region, or nothing.
    pub region: String,
}

/// Everything a move may read and change.
pub struct Turn<'a, 'b> {
    /// The way into the shop.
    pub desk: &'a mut Desk<'b>,
    /// The run's picture of the business.
    pub world: &'a mut World,
    /// The buyer's sessions.
    pub sessions: &'a mut Sessions,
    /// How the buyer pays.
    pub purchase: &'a Purchase,
    /// A prefix no other run uses.
    pub prefix: &'a str,
    /// When the first rental period starts.
    pub calendar_start: i64,
    /// The step under way. A step that broke off keeps its key; the next one is a new order.
    pub index: usize,
}

impl Turn<'_, '_> {
    /// Gets what the role needs to find its work again. The run saves it with the step before the step begins.
    pub async fn prepare(
        &mut self,
        role: Role,
        choice: &Choice,
    ) -> std::result::Result<(), Problem> {
        match choice.step.operation {
            Operation::AccountRegister => self.sessions.password = format!("Sim-{}", uid()),
            Operation::QuoteRequest => {
                let cart = self.open_cart(role, true).await?;
                let token = cart.token.ok_or(Problem::missing("cart"))?;
                self.sessions.carts.insert(self.next_quote(), token);
            }
            _ => {}
        }
        Ok(())
    }

    /// Lets the role do what it chose.
    pub async fn take(&mut self, role: Role, choice: &Choice) -> Outcome {
        let target = choice.step.target.as_str();
        let amount = choice.amount.unwrap_or_default();
        match choice.step.operation {
            Operation::OfferCreate => self.list(role, target, amount, true).await,
            Operation::OfferSubmit => self.list(role, target, amount, false).await,
            Operation::OfferApprove => self.approve(role, target).await,
            Operation::CapacityOpen => self.open_calendar(role, target).await,
            Operation::CompanyOpen => self.open_company(role, false).await,
            Operation::AccountRegister => self.register(role).await,
            Operation::QuoteRequest => self.request_quote(role, target, amount).await,
            Operation::QuoteOffer => self.offer_quote(role, target, amount).await,
            Operation::QuoteAccept => self.accept_quote(role, target).await,
            Operation::OrderPlace => self.order(role, target, amount).await,
            Operation::OrderView => self.view_order(role, target).await,
            Operation::OrderShip => self.move_order(role, target, Stage::Shipped).await,
            Operation::DeliveryConfirm => self.move_order(role, target, Stage::Delivered).await,
            Operation::WindowProvide => self.settle(role, target, PROVIDE).await,
            Operation::PaymentSettle => self.move_order(role, target, Stage::Paid).await,
            Operation::RentalOpen => self.open_rental(role, target, amount).await,
            Operation::RentalHandOver => self.move_rental(role, target, "handover", 0).await,
            Operation::RentalTakeBack => self.move_rental(role, target, "return_clean", 0).await,
            Operation::RentalClaimDamage => {
                self.move_rental(role, target, "claim_damage", amount).await
            }
            Operation::RentalClose => self.move_rental(role, target, "close", 0).await,
            Operation::SplitRecord => self.divide(role, target, amount).await,
            Operation::PayoutRelease => self.pay_out(role, target).await,
            Operation::SplitRefund => self.refund(role, target, amount).await,
            Operation::BooksReconcile => self.reconcile(role, target).await,
            Operation::StatementRead => self.read_statement(role, target).await,
            Operation::Wait => Ok(Done::default()),
        }
    }

    /// Lets the role try an operation of somebody else. The flag tells whether the shop knew who asked: a
    /// buyer without merchant rights gets the same 401 as an identity that has ended, so its pass is shown again.
    pub async fn overstep(&mut self, role: Role) -> (Answer, bool) {
        let answer = self.trespass(role).await;
        let unknown = matches!(&answer, Err(problem) if problem.status == 401);
        let known = !unknown
            || role.rights().is_none()
                && self.desk.get(role, "/store-api/legal", &[]).await.is_ok();
        (answer, known)
    }

    /// An operation of somebody else, complete enough to succeed for whoever may do it.
    async fn trespass(&mut self, role: Role) -> Answer {
        let order = self.world.orders.first().map_or("none", |deal| &deal.id);
        // A buyer tries it with everything it has: its pass for the storefront and its customer session.
        let customer = self.sessions.customer.clone();
        let session = [(SESSION, customer.as_str())];
        let own = if role.rights().is_none() && !customer.is_empty() {
            &session[..]
        } else {
            &[]
        };
        match role.forbidden() {
            Operation::OfferCreate => {
                let id = self.id(&format!("no-{}", role.name()));
                let body = self.product(&id, "overstep", 1_000, true);
                self.desk
                    .post(role, "/api/merchant/products", body, own)
                    .await
            }
            Operation::PayoutRelease => {
                let body = json!({"orderId":order,"partyId":self.id(SELLER),"revision":1});
                self.desk
                    .post(role, &format!("{COMMERCE}/splits/release"), body, own)
                    .await
            }
            Operation::SplitRecord => {
                let body = self.division(order, 1_000, 0);
                self.desk
                    .post(role, &format!("{COMMERCE}/splits"), body, own)
                    .await
            }
            Operation::CompanyOpen => {
                let body = self.unit();
                self.desk.post(role, "/api/b2b/unit.save", body, own).await
            }
            _ => Err(Problem::missing("forbidden operation")),
        }
    }

    /// The ID of a record in the shop, in the alphabet every owner accepts.
    fn id(&self, name: &str) -> String {
        format!("{}_{}", self.prefix, name.replace('-', "_"))
    }

    fn deal(&self, name: &str) -> std::result::Result<Deal, Problem> {
        self.world
            .order(name)
            .cloned()
            .ok_or(Problem::missing("order"))
    }

    fn change_deal(&mut self, name: &str, change: impl FnOnce(&mut Deal)) {
        if let Some(deal) = self.world.orders.iter_mut().find(|deal| deal.name == name) {
            change(deal);
        }
    }

    /// An exact price as the product editor takes it.
    fn major(&self, minor: i64) -> f64 {
        minor as f64 / 10_f64.powi(i32::from(self.desk.shop().scale))
    }

    fn product(&self, id: &str, name: &str, price_minor: i64, published: bool) -> Value {
        let label = format!("Simulation {name}");
        json!({"id":id,"revision":0,
            "catalog":{"active":published,"parentId":null,"productNumber":id,"options":{},"categoryIds":[]},
            "commerce":{"price":self.major(price_minor),"taxRate":19,"stock":500,"minPurchase":1,"purchaseSteps":1,"maxPurchase":null,"deliveryDays":2,"listPrice":null,"advancedPrices":[],"media":[],"properties":{}},
            "extra":{},"translations":{"en":{"name":label,"description":label}}})
    }

    async fn list(&mut self, role: Role, name: &str, price_minor: i64, published: bool) -> Outcome {
        let id = self.id(name);
        let body = self.product(&id, name, price_minor, published);
        self.desk
            .post(role, "/api/merchant/products", body, &[])
            .await?;
        Ok(self.listed(name, price_minor, published))
    }

    fn listed(&mut self, name: &str, price_minor: i64, published: bool) -> Done {
        let id = self.id(name);
        self.world.offers.push(Offer {
            name: name.into(),
            id: id.clone(),
            price_minor,
            published,
            calendar: None,
        });
        let state = if published { "published" } else { "submitted" };
        Done::changed(Change::made("product", name, &id, state))
    }

    async fn approve(&mut self, role: Role, name: &str) -> Outcome {
        let id = self.id(name);
        let path = format!("/api/merchant/products/{id}");
        let mut product = self.desk.get(role, &path, &[]).await?;
        let Some(fields) = product.as_object_mut() else {
            return Err(Problem::missing("product"));
        };
        fields.remove("channels");
        if let Some(Value::Object(catalog)) = fields.get_mut("catalog") {
            catalog.insert("active".into(), json!(true));
        }
        self.desk.put(role, &path, product, &[]).await?;
        Ok(self.approved(name))
    }

    fn approved(&mut self, name: &str) -> Done {
        if let Some(offer) = self.world.offers.iter_mut().find(|o| o.name == name) {
            offer.published = true;
        }
        Done::changed(Change::moved(
            "product",
            name,
            &self.id(name),
            "submitted",
            "published",
        ))
    }

    fn calendar(&self, name: &str) -> String {
        self.id(&format!("{name}-calendar"))
    }

    /// The model a product with a calendar is sold under.
    fn model(&self, name: &str) -> String {
        self.id(&format!("{name}-period"))
    }

    /// What a product with a calendar sells: a period of it at the price of the product.
    fn period_offer(&self, name: &str) -> Value {
        let model = self.model(name);
        json!({"rootId":model,"versionReq":"=1.0.0","definitions":[{"id":model,"version":"1.0.0",
            "parameters":{"priceProducts":{"valueType":"object","required":true},"commitments":{"valueType":"array","required":true}},
            "values":{"priceProducts":{"period":self.id(name)},
                "commitments":[{"lineId":"period","commitment":"reserve_window","charge":"once","resourceType":"capacity_window","resourceKey":self.calendar(name),"requiresSlot":true}]},
            "entries":[{"kind":"capability","entryId":"period","capability":"orders.fulfilment","version":"^1.0.0"}],"exports":["period"]}]})
    }

    async fn open_calendar(&mut self, role: Role, name: &str) -> Outcome {
        // The calendar comes last: where it exists, the product is on sale by the period.
        let offer = self.period_offer(name);
        self.desk
            .post(role, &format!("{COMMERCE}/models/compile"), offer, &[])
            .await?;
        let key = self.calendar(name);
        let body = json!({"resourceKey":key,"totalCapacity":1,"unit":"piece"});
        self.desk
            .post(role, &format!("{COMMERCE}/capacity/pools"), body, &[])
            .await?;
        Ok(self.calendar_opened(name))
    }

    fn calendar_opened(&mut self, name: &str) -> Done {
        let key = self.calendar(name);
        if let Some(offer) = self.world.offers.iter_mut().find(|o| o.name == name) {
            offer.calendar = Some(key.clone());
        }
        Done::changed(Change::made("calendar", name, &key, "open"))
    }

    fn unit(&self) -> Value {
        let id = self.id("company");
        json!({"id":id,"companyId":id,"revision":0,"data":{"name":{"en-GB":"Simulation company"},"active":true,"currency":self.desk.shop().currency,
            "approvalAboveMinor":null,"budgetMinor":100_000_000,"budgetPeriod":"month","restrictedCatalog":false,"requirePurchaseOrder":true,"costCenter":"SIM"}})
    }

    /// Creates the company, its unit and the buyer's place in it. `again` finishes what an earlier attempt
    /// began: a record that is already there under this run's name is its own.
    async fn open_company(&mut self, role: Role, again: bool) -> Outcome {
        let customer = self
            .world
            .account
            .clone()
            .ok_or(Problem::missing("customer account"))?;
        let id = self.id("company");
        let company = json!({"id":id,"revision":0,"data":{"name":{"en-GB":"Simulation company"},"active":true,"vatId":"DE-SIMULATION"}});
        let member = json!({"unitId":id,"customerId":customer,"revision":0,"data":{"active":true,"permissions":["buy","quotes"]}});
        for (operation, body) in [
            ("company.save", company),
            ("unit.save", self.unit()),
            ("member.save", member),
        ] {
            let path = format!("/api/b2b/{operation}");
            match self.desk.post(role, &path, body, &[]).await {
                Err(problem) if !(again && problem.status == 409) => return Err(problem),
                _ => {}
            }
        }
        self.world.company = true;
        Ok(Done::changed(Change::made(
            "company", "company", &id, "open",
        )))
    }

    fn email(&self) -> String {
        format!("{}@example.test", self.prefix)
    }

    async fn register(&mut self, role: Role) -> Outcome {
        let body = json!({"name":"Simulated buyer","email":self.email(),"password":self.sessions.password});
        let answer = self
            .desk
            .post(role, "/store-api/account/register", body, &[])
            .await?;
        self.signed_in(role, &answer).await
    }

    async fn signed_in(&mut self, role: Role, answer: &Value) -> Outcome {
        self.sessions.customer = view::<Registered>(answer)
            .customer_token
            .ok_or(Problem::missing("customer session"))?;
        let session = [(SESSION, self.sessions.customer.as_str())];
        let profile = self
            .desk
            .get(role, "/store-api/account/profile", &session)
            .await?;
        let id = view::<Named>(&profile)
            .id
            .ok_or(Problem::missing("customer"))?;
        self.world.account = Some(id.clone());
        Ok(Done::changed(Change::made(
            "customer",
            "account",
            &id,
            "registered",
        )))
    }

    /// Opens a cart of the buyer; `company` buys for the company unit.
    async fn open_cart(&mut self, role: Role, company: bool) -> std::result::Result<Cart, Problem> {
        let customer = self.sessions.customer.clone();
        let session = [(SESSION, customer.as_str())];
        let opened = self
            .desk
            .post(role, "/store-api/checkout/cart", json!({}), &session)
            .await?;
        let mut cart: Cart = view(&opened);
        let token = cart.token.clone().ok_or(Problem::missing("cart"))?;
        if company {
            let body = json!({"unitId":self.id("company"),"revision":cart.revision,"purchaseOrder":format!("PO-{}", self.world.quotes.len() + self.world.orders.len() + 1)});
            let selected = self
                .desk
                .post(
                    role,
                    "/store-api/b2b/select",
                    body,
                    &buyer(&customer, &token),
                )
                .await?;
            cart = view(&selected);
            cart.token = Some(token);
        }
        Ok(cart)
    }

    fn next_quote(&self) -> String {
        format!("quote-{}", self.world.quotes.len() + 1)
    }

    async fn request_quote(&mut self, role: Role, offer: &str, quantity: i64) -> Outcome {
        let product = self
            .world
            .offer(offer)
            .cloned()
            .ok_or(Problem::missing("offer"))?;
        let token = self
            .sessions
            .carts
            .get(&self.next_quote())
            .cloned()
            .ok_or(Problem::missing("cart"))?;
        let customer = self.sessions.customer.clone();
        let headers = buyer(&customer, &token);
        let items = json!({"items":[{"referencedId":product.id,"quantity":quantity}]});
        let cart = self
            .desk
            .post(role, "/store-api/checkout/cart/line-item", items, &headers)
            .await?;
        let body = json!({"revision":view::<Cart>(&cart).revision,"message":format!("Please quote {quantity} pieces")});
        let asked = self
            .desk
            .post(role, "/store-api/b2b/quote.request", body, &headers)
            .await?;
        let asked: Revised = view(&asked);
        let id = asked.id.ok_or(Problem::missing("quote"))?;
        Ok(self.quoted(offer, quantity, id, asked.revision))
    }

    fn quoted(&mut self, offer: &str, quantity: i64, id: String, revision: i64) -> Done {
        let name = self.next_quote();
        let change = Change::made("quote", &name, &id, "asked");
        self.world.quotes.push(Quote {
            name,
            id,
            offer: offer.into(),
            quantity,
            revision,
            state: QuoteState::Asked,
        });
        Done::changed(change)
    }

    fn quote(&self, name: &str) -> std::result::Result<Quote, Problem> {
        self.world
            .quote(name)
            .cloned()
            .ok_or(Problem::missing("quote"))
    }

    fn change_quote(&mut self, name: &str, change: impl FnOnce(&mut Quote)) {
        if let Some(quote) = self.world.quotes.iter_mut().find(|q| q.name == name) {
            change(quote);
        }
    }

    async fn offer_quote(&mut self, role: Role, name: &str, unit_minor: i64) -> Outcome {
        let quote = self.quote(name)?;
        let product = self
            .world
            .offer(&quote.offer)
            .cloned()
            .ok_or(Problem::missing("offer"))?;
        let until = self.desk.now().await? + chrono::Duration::days(7);
        let body = json!({"id":quote.id,"revision":quote.revision,"message":"Simulated offer",
            "data":{"lines":[{"id":product.id,"quantity":quote.quantity,"grossMinor":unit_minor}],"validUntil":until.to_rfc3339()}});
        let answer = self
            .desk
            .post(role, "/api/b2b/quote.offer", body, &[])
            .await?;
        Ok(self.quote_offered(&quote, view::<Revised>(&answer).revision))
    }

    fn quote_offered(&mut self, quote: &Quote, revision: i64) -> Done {
        self.change_quote(&quote.name, |quote| {
            quote.revision = revision;
            quote.state = QuoteState::Offered;
        });
        Done::changed(Change::moved(
            "quote",
            &quote.name,
            &quote.id,
            "asked",
            "offered",
        ))
    }

    async fn accept_quote(&mut self, role: Role, name: &str) -> Outcome {
        let quote = self.quote(name)?;
        let token = self
            .sessions
            .carts
            .get(name)
            .cloned()
            .ok_or(Problem::missing("cart"))?;
        let customer = self.sessions.customer.clone();
        let headers = buyer(&customer, &token);
        let cart = self
            .desk
            .get(role, "/store-api/checkout/cart", &headers)
            .await?;
        let body = json!({"id":quote.id,"revision":quote.revision,"cartRevision":view::<Cart>(&cart).revision});
        self.desk
            .post(role, "/store-api/b2b/quote.accept", body, &headers)
            .await?;
        Ok(self.quote_accepted(&quote))
    }

    fn quote_accepted(&mut self, quote: &Quote) -> Done {
        self.change_quote(&quote.name, |quote| quote.state = QuoteState::Accepted);
        Done::changed(Change::moved(
            "quote",
            &quote.name,
            &quote.id,
            "offered",
            "accepted",
        ))
    }

    /// The cart line of an offer; a rental books its period in the calendar of the product.
    fn line(&self, offer: &Offer, quantity: i64) -> Value {
        let Some(calendar) = &offer.calendar else {
            return json!({"referencedId":offer.id,"quantity":quantity});
        };
        let start = self.calendar_start + self.world.orders.len() as i64 * 7 * DAY;
        json!({"referencedId":offer.id,"quantity":1,"offer":{"lineId":"period","offerId":format!("offer:{}", self.model(&offer.name)),"offerVersion":1,
            "subject":{"tenant":self.desk.shop().tenant,"source":"inventory","resourceType":"window","id":calendar,"version":"1"},
            "commitment":{"kind":"reserve_window"},"charge":{"kind":"once"},
            "term":{"startEpochSecs":start,"endEpochSecs":start + 3 * DAY}}})
    }

    async fn order(&mut self, role: Role, target: &str, quantity: i64) -> Outcome {
        let quoted = self.world.quote(target).is_some();
        let token = if quoted {
            let token = self.sessions.carts.get(target).cloned();
            token.ok_or(Problem::missing("cart"))?
        } else {
            let offer = self
                .world
                .offer(target)
                .cloned()
                .ok_or(Problem::missing("offer"))?;
            let cart = self.open_cart(role, self.world.company).await?;
            let token = cart.token.ok_or(Problem::missing("cart"))?;
            let customer = self.sessions.customer.clone();
            let items = json!({"items":[self.line(&offer, quantity.max(1))]});
            self.desk
                .post(
                    role,
                    "/store-api/checkout/cart/line-item",
                    items,
                    &buyer(&customer, &token),
                )
                .await?;
            token
        };
        let (id, total_minor) = self.check_out(role, &token).await?;
        Ok(self.ordered(target, id, total_minor))
    }

    fn ordered(&mut self, target: &str, id: String, total_minor: i64) -> Done {
        // A quote is no offer; only a rental product has a calendar.
        let calendar = self.world.offer(target).and_then(|o| o.calendar.clone());
        let name = format!("order-{}", self.world.orders.len() + 1);
        self.change_quote(target, |quote| quote.state = QuoteState::Ordered);
        self.world.orders.push(Deal {
            name: name.clone(),
            id: id.clone(),
            source: target.into(),
            total_minor,
            calendar,
            ..Deal::default()
        });
        Done {
            changes: vec![Change::made("order", &name, &id, "placed")],
            found: json!({"totalMinor":total_minor}),
        }
    }

    /// Accepts the terms, chooses payment and shipping, and orders at exactly the reviewed total.
    async fn check_out(
        &mut self,
        role: Role,
        token: &str,
    ) -> std::result::Result<(String, i64), Problem> {
        let customer = self.sessions.customer.clone();
        let headers = buyer(&customer, token);
        let policy = self.desk.get(role, "/store-api/legal", &headers).await?;
        let version = view::<Policy>(&policy).policy_version;
        self.desk
            .put(
                role,
                "/store-api/legal/acceptance",
                json!({"policyVersion":version,"terms":true,"digitalImmediate":true}),
                &headers,
            )
            .await?;
        let cart = self
            .desk
            .get(role, "/store-api/checkout/cart", &headers)
            .await?;
        let cart: Cart = view(&cart);
        let how = self.purchase;
        let address = json!({"firstName":"Simulated","lastName":"Buyer","street":"Teststrasse 1","zipcode":"10115","city":"Test City","country":how.country,"countryStateId":how.region});
        let selection = json!({"country":how.country,"shippingMethodId":how.shipping,"paymentMethodId":how.payment,"address":address,"billingAddress":address,"customerEmail":self.email()});
        let mut checkout = cart.checkout;
        if let (Value::Object(current), Value::Object(selected)) = (&mut checkout, &selection) {
            current.extend(selected.clone());
        } else {
            checkout = selection;
        }
        let reviewed = self
            .desk
            .put(
                role,
                "/store-api/checkout/context",
                json!({"revision":cart.revision,"checkout":checkout}),
                &headers,
            )
            .await?;
        let reviewed: Cart = view(&reviewed);
        let total = reviewed
            .price
            .total_minor
            .ok_or(Problem::missing("exact total"))?;
        let revision = reviewed.revision.to_string();
        let key = format!("{}-{}", self.prefix, self.index);
        let currency = self.desk.shop().currency.clone();
        let mut confirmed = headers.to_vec();
        confirmed.extend([
            ("idempotency-key", key.as_str()),
            ("x-commerce-cart-revision", revision.as_str()),
            ("x-commerce-total-minor", total.as_str()),
            ("x-commerce-currency", currency.as_str()),
        ]);
        let order = self
            .desk
            .post(role, "/store-api/checkout/order", json!({}), &confirmed)
            .await?;
        let id = view::<Named>(&order).id.ok_or(Problem::missing("order"))?;
        let minor = total.parse().map_err(|_| Problem::missing("exact total"))?;
        Ok((id, minor))
    }

    async fn view_order(&mut self, role: Role, name: &str) -> Outcome {
        let deal = self.deal(name)?;
        let customer = self.sessions.customer.clone();
        let path = format!("/store-api/account/orders/{}", deal.id);
        self.desk
            .get(role, &path, &[(SESSION, customer.as_str())])
            .await?;
        self.change_deal(name, |deal| deal.viewed = true);
        Ok(Done::default())
    }

    /// Records the payment or the next parcel on the order, which settles its obligation. Accounting works in the
    /// merchant API, everybody else through a tool.
    async fn move_order(&mut self, role: Role, name: &str, stage: Stage) -> Outcome {
        let deal = self.deal(name)?;
        let path = format!("/api/merchant/orders/{}", deal.id);
        let order: OrderView = view(&self.desk.get(role, &path, &[]).await?);
        let revision = order.revision.ok_or(Problem::missing("order revision"))?;
        let parcel = match stage.follows() {
            None => None,
            Some(before) => {
                let waits = |parcel: &ParcelView| parcel.state.as_deref() == Some(before);
                let next = order.deliveries.iter().position(waits);
                Some(next.ok_or(Problem::missing("parcel"))?)
            }
        };
        let through_http = role == Role::Accounting;
        let change = json!(OrderChange {
            id: (!through_http).then_some(&deal.id),
            revision,
            kind: if parcel.is_some() {
                "delivery"
            } else {
                "payment"
            },
            state: stage.name(),
            delivery_index: parcel,
        });
        if through_http {
            self.desk
                .post(role, &format!("{path}/transition"), change, &[])
                .await?;
        } else {
            self.desk
                .tool(role, "merchant.order.transition", change)
                .await?;
        }
        Ok(Done::default())
    }

    /// Gives the word that an obligation no payment or parcel settles was met.
    async fn settle(&mut self, role: Role, name: &str, obligation: &str) -> Outcome {
        let deal = self.deal(name)?;
        let path = format!("{COMMERCE}/agreements/{}", deal.id);
        let agreement: AgreementView = view(&self.desk.get(role, &path, &[]).await?);
        let revision = agreement
            .revision
            .or(agreement.settlement_revision)
            .ok_or(Problem::missing("agreement revision"))?;
        let body = json!({"agreementId":deal.id,"revision":revision,"obligation":obligation});
        self.desk
            .tool(role, "commerce.agreements.settle", body)
            .await?;
        Ok(Done::default())
    }

    fn rental(&self, order: &str) -> String {
        self.id(&format!("{order}-rental"))
    }

    async fn open_rental(&mut self, role: Role, name: &str, deposit_minor: i64) -> Outcome {
        let deal = self.deal(name)?;
        let calendar = deal.calendar.ok_or(Problem::missing("calendar"))?;
        let booked = self
            .desk
            .get(role, &format!("{COMMERCE}/capacity/{calendar}"), &[])
            .await?;
        let window = view::<Bookings>(&booked)
            .allocations
            .into_iter()
            .find(|booking| booking.order_id.as_deref() == Some(&deal.id))
            .and_then(|booking| booking.id)
            .ok_or(Problem::missing("booked period"))?;
        let id = self.rental(name);
        let body = json!({"id":id,"orderId":deal.id,"resourceKey":calendar,"allocationId":window,"depositMinor":deposit_minor});
        let opened = self
            .desk
            .tool(role, "commerce.rentals.create", body)
            .await?;
        self.rental_opened(name, deposit_minor, view(&opened))
    }

    fn rental_opened(&mut self, name: &str, deposit_minor: i64, opened: RentalView) -> Outcome {
        let id = self.rental(name);
        let state = opened.state.ok_or(Problem::missing("rental"))?;
        self.change_deal(name, |deal| {
            deal.rental = Some(Rental {
                id: id.clone(),
                state: state.clone(),
                revision: opened.revision,
                deposit_minor,
            });
        });
        Ok(Done::changed(Change::made("rental", name, &id, &state)))
    }

    async fn move_rental(
        &mut self,
        role: Role,
        name: &str,
        action: &str,
        damage_minor: i64,
    ) -> Outcome {
        let rental = self.deal(name)?.rental.ok_or(Problem::missing("rental"))?;
        let mut body = json!({"id":rental.id,"action":action,"revision":rental.revision});
        if let (true, Some(fields)) = (damage_minor > 0, body.as_object_mut()) {
            fields.insert("damageMinor".into(), json!(damage_minor));
        }
        let answer = self
            .desk
            .tool(role, "commerce.rentals.transition", body)
            .await?;
        self.rental_moved(name, &rental, view::<RentalMoved>(&answer).rental)
    }

    fn rental_moved(&mut self, name: &str, rental: &Rental, moved: RentalView) -> Outcome {
        let state = moved.state.ok_or(Problem::missing("rental"))?;
        self.change_deal(name, |deal| {
            if let Some(rental) = &mut deal.rental {
                rental.state.clone_from(&state);
                rental.revision = moved.revision;
            }
        });
        Ok(Done::changed(Change::moved(
            "rental",
            name,
            &rental.id,
            rental.state.as_str(),
            &state,
        )))
    }

    fn division(&self, order: &str, gross_minor: i64, commission_minor: i64) -> Value {
        let share = |party: &str, role: &str, minor: i64| json!({"partyId":self.id(party),"role":role,"obligationId":format!("share-{party}"),"shareMinor":minor,"providerVerified":true});
        json!({"orderId":order,"split":{"currency":self.desk.shop().currency,"currencyScale":self.desk.shop().scale,"grossMinor":gross_minor,"shares":[
            share(SELLER, "executor", gross_minor - commission_minor),
            share(PLATFORM, "commission", commission_minor)]}})
    }

    async fn divide(&mut self, role: Role, name: &str, commission_minor: i64) -> Outcome {
        let deal = self.deal(name)?;
        let body = self.division(&deal.id, deal.total_minor, commission_minor);
        let answer = self
            .desk
            .post(role, &format!("{COMMERCE}/splits"), body, &[])
            .await?;
        Ok(self.divided(&deal, commission_minor, view::<Revised>(&answer).revision))
    }

    fn divided(&mut self, deal: &Deal, commission_minor: i64, revision: i64) -> Done {
        self.change_deal(&deal.name, |deal| {
            deal.split = Some(Split {
                revision,
                shares: [
                    (SELLER.to_owned(), deal.total_minor - commission_minor),
                    (PLATFORM.to_owned(), commission_minor),
                ]
                .into(),
                ..Split::default()
            });
        });
        Done::changed(Change::made("split", &deal.name, &deal.id, "recorded"))
    }

    /// The order and the party a payout names.
    fn payee(&self, target: &str) -> std::result::Result<(Deal, String), Problem> {
        let (name, party) = target.split_once('/').ok_or(Problem::missing("party"))?;
        Ok((self.deal(name)?, party.to_owned()))
    }

    async fn pay_out(&mut self, role: Role, target: &str) -> Outcome {
        let (deal, party) = self.payee(target)?;
        let split = deal.split.as_ref().ok_or(Problem::missing("split"))?;
        let body = json!({"orderId":deal.id,"partyId":self.id(&party),"revision":split.revision});
        let answer = self
            .desk
            .post(role, &format!("{COMMERCE}/splits/release"), body, &[])
            .await?;
        let released = view::<Released>(&answer).released_minor;
        Ok(self.paid_out(&deal, party, released))
    }

    fn paid_out(&mut self, deal: &Deal, party: String, released: Value) -> Done {
        let target = format!("{}/{party}", deal.name);
        self.change_deal(&deal.name, |deal| {
            if let Some(split) = &mut deal.split {
                split.revision += 1;
                split.paid.insert(party);
            }
        });
        Done {
            changes: vec![Change::made("payout", &target, &deal.id, "released")],
            found: json!({"releasedMinor":released}),
        }
    }

    async fn refund(&mut self, role: Role, name: &str, refund_minor: i64) -> Outcome {
        let deal = self.deal(name)?;
        let split = deal.split.as_ref().ok_or(Problem::missing("split"))?;
        let body = json!({"orderId":deal.id,"refundMinor":refund_minor,"revision":split.revision});
        self.desk
            .post(role, &format!("{COMMERCE}/splits/refund"), body, &[])
            .await?;
        Ok(self.refunded(&deal, refund_minor))
    }

    fn refunded(&mut self, deal: &Deal, refund_minor: i64) -> Done {
        self.change_deal(&deal.name, |deal| {
            if let Some(split) = &mut deal.split {
                split.revision += 1;
                split.refunded_minor += refund_minor;
            }
        });
        Done::changed(Change::made("refund", &deal.name, &deal.id, "refunded"))
    }

    async fn reconcile(&mut self, role: Role, name: &str) -> Outcome {
        let deal = self.deal(name)?;
        let body = json!({"orderId":deal.id,"openBalanceMinor":deal.receivable_minor()});
        let answer = self
            .desk
            .post(role, &format!("{COMMERCE}/reconcile"), body, &[])
            .await?;
        self.change_deal(name, |deal| deal.reconciled = true);
        let books: Books = view(&answer);
        Ok(Done {
            changes: Vec::new(),
            found: json!({"openBalanceMinor":deal.receivable_minor(),"settled":books.settled,"openObligations":books.kernel_open_obligations}),
        })
    }

    async fn read_statement(&mut self, role: Role, name: &str) -> Outcome {
        let deal = self.deal(name)?;
        let answer = self
            .desk
            .ask(
                role,
                "read_ledger_statement",
                json!({"agreementId":deal.agreement}),
            )
            .await?;
        self.change_deal(name, |deal| deal.stated = true);
        let statement = view::<Receipt>(&answer).result;
        let balances = statement
            .accounts
            .iter()
            .map(|account| account.balance_minor)
            .collect::<Vec<_>>();
        Ok(Done {
            changes: Vec::new(),
            found: json!({"accounts":balances.len(),"sumMinor":balances.iter().sum::<i64>()}),
        })
    }
}

fn buyer<'a>(customer: &'a str, cart: &'a str) -> [(&'static str, &'a str); 2] {
    [(SESSION, customer), (CART, cart)]
}

/// A new customer account.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Registered {
    #[serde(deserialize_with = "lenient")]
    customer_token: Option<String>,
}

/// A record with an ID.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Named {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}

/// A record with a revision.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Revised {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: i64,
}

/// A cart.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Cart {
    #[serde(deserialize_with = "lenient")]
    token: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: i64,
    checkout: Value,
    #[serde(deserialize_with = "lenient")]
    price: CartPrice,
}

/// The exact total of a cart.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CartPrice {
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<String>,
}

/// The terms a buyer accepts.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Policy {
    policy_version: Value,
}

/// How far the payment or a parcel of an order gets with a step.
#[derive(Clone, Copy)]
enum Stage {
    Paid,
    Shipped,
    Delivered,
}

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Self::Paid => "paid",
            Self::Shipped => "shipped",
            Self::Delivered => "delivered",
        }
    }

    /// The state a parcel is in before this one; a payment is no parcel.
    fn follows(self) -> Option<&'static str> {
        match self {
            Self::Paid => None,
            Self::Shipped => Some("open"),
            Self::Delivered => Some("shipped"),
        }
    }
}

/// The change of an order. The tool names the order here, the route in its path.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderChange<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<&'a String>,
    revision: i64,
    kind: &'static str,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    delivery_index: Option<usize>,
}

/// An order as the merchant's order screen reads it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct OrderView {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    #[serde(deserialize_with = "lenient_list")]
    deliveries: Vec<ParcelView>,
}

/// One parcel of an order.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ParcelView {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}

/// The revision a settlement names: the agreement's own, or the one the shop counts for it.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AgreementView {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    settlement_revision: Option<i64>,
}

/// The booked periods of a calendar.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Bookings {
    #[serde(deserialize_with = "lenient_list")]
    allocations: Vec<Booking>,
}

/// One booked period.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Booking {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    order_id: Option<String>,
}

/// A rental as the shop answers it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RentalView {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: i64,
}

/// A rental after a step.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RentalMoved {
    #[serde(deserialize_with = "lenient")]
    rental: RentalView,
}

/// A released payout.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Released {
    released_minor: Value,
}

/// The comparison of an order's obligations and money.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Books {
    settled: Value,
    kernel_open_obligations: Value,
}

/// The receipt of an execution interface request.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Receipt {
    #[serde(deserialize_with = "lenient")]
    result: Statement,
}

/// A ledger statement.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Statement {
    #[serde(deserialize_with = "lenient_list")]
    accounts: Vec<StatementAccount>,
}

/// One account of a statement.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct StatementAccount {
    #[serde(deserialize_with = "lenient")]
    balance_minor: i64,
}
