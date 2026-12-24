//! What every step of a simulated booking sends to the shop. A step can be sent again after a break: it asks the shop what was done before it does anything twice.
use super::super::checkout::{self, Buyer, CART, Cart, Purchase, Reviewed, SESSION};
use super::super::desk::{Desk, Problem};
use super::plan::Plan;
use crate::domain::actors::roles::Role;
use crate::domain::year::evidence::{Bill, Booking, Came, Obligation, Order, Outcome, Refusal};
use crate::domain::year::offer::{LoanLine, Promise, UsageLine};
use crate::ports::AgentHost;
use crate::store::agent_runs::Lease;
use crate::store::simulated_year as store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_core::{Error, Result, StatusCode, bad};

/// The commerce interface of the merchant API.
const COMMERCE: &str = "/api/merchant/commerce";
/// How the shop says that nothing is free for the whole time.
const NOTHING_FREE: &str = "Insufficient capacity";
/// How it says that the goods somebody chose are gone. Every other refusal stops the run.
const NOTHING_LEFT: &str = "Insufficient stock";
/// The state of an obligation that was met.
const MET: &str = "satisfied";
/// The state of one whose turn it is.
const READY: &str = "ready";
/// The state of one that waits for another one.
const WAITS: &str = "pending";

type Asked<T> = std::result::Result<T, Problem>;

/// What a run needs to go on with a booking after a break. It is never shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Work {
    /// The customer's session.
    pub session: Option<String>,
    /// The cart under way.
    pub cart: Option<String>,
    /// The reviewed cart whose order was sent.
    pub reviewed: Option<Reviewed>,
}

/// The way of one run into the shop.
pub struct Hands<'a, 'b, H> {
    /// The server.
    pub host: &'a H,
    /// The credentials.
    pub desk: &'a mut Desk<'b>,
    /// What is played.
    pub plan: &'a Plan,
    /// How customers pay.
    pub purchase: &'a Purchase,
    /// The password of every simulated account.
    pub password: &'a str,
    /// A prefix no other run uses.
    pub prefix: &'a str,
    /// The run's hold on its records.
    pub lease: Lease<'a>,
    /// The sessions of customers who came before.
    pub sessions: &'a mut BTreeMap<i32, String>,
}

/// Notes that the customer goes without an order, in the words of the shop.
fn refused(booking: &mut Booking, problem: Problem) {
    booking.outcome = Some(Outcome::Refused);
    booking.refusal = Some(Refusal {
        status: problem.status,
        detail: problem.detail,
    });
}

/// A step the shop did not do as it should.
fn stopped(booking: &Booking, what: &str, problem: &Problem) -> Error {
    Error(
        StatusCode::BAD_GATEWAY,
        format!(
            "The year stopped at booking {}: the shop did not {what} ({}: {})",
            booking.arrival.number, problem.status, problem.detail
        ),
    )
}

impl<H: AgentHost> Hands<'_, '_, H> {
    /// Saves the booking, and with it the run's hold on its lease.
    pub async fn keep(&self, booking: &Booking, work: &Work) -> Result<()> {
        let work = (*work != Work::default()).then(|| json!(work));
        store::record(
            self.host.models().core,
            self.lease,
            booking.arrival.number,
            &json!(booking),
            work.as_ref(),
        )
        .await
    }

    /// Lets the customer come, reserve and order, or be refused, or leave.
    pub async fn arrive(&mut self, booking: &mut Booking, work: &mut Work) -> Result<()> {
        if work.reviewed.is_none() {
            if let Some(broken) = work.cart.take() {
                // Nobody knows how far this cart came. It ends, so that it blocks nothing, and the customer begins again.
                self.host.give_up_cart(self.lease.tenant, &broken).await?;
            }
            self.sign_in(booking, work)
                .await
                .map_err(|problem| stopped(booking, "open the account", &problem))?;
            if !self.reserve(booking, work).await? {
                return Ok(());
            }
        }
        let (session, cart) = (
            work.session.clone().unwrap_or_default(),
            work.cart.clone().unwrap_or_default(),
        );
        let email = self.email(booking.arrival.customer);
        let buyer = Buyer {
            session: &session,
            cart: &cart,
            email: &email,
        };
        let reviewed = match work.reviewed.clone() {
            Some(reviewed) => reviewed,
            None => {
                let reviewed = checkout::review(self.desk, Role::Customer, buyer, self.purchase)
                    .await
                    .map_err(|problem| stopped(booking, "check the cart", &problem))?;
                work.reviewed = Some(reviewed.clone());
                self.keep(booking, work).await?;
                reviewed
            }
        };
        let key = format!("{}-{}", self.prefix, booking.arrival.number);
        let placed = checkout::place(self.desk, Role::Customer, buyer, &reviewed, &key).await;
        let id = match placed {
            Err(problem) if problem.status == 409 && problem.detail.starts_with(NOTHING_LEFT) => {
                // Whoever goes without the goods wants the time no longer either. A run that breaks off here lets the
                // customer begin again with a new cart.
                work.reviewed = None;
                self.keep(booking, work).await?;
                self.host.give_up_cart(self.lease.tenant, &cart).await?;
                refused(booking, problem);
                work.cart = None;
                return Ok(());
            }
            placed => placed.map_err(|problem| stopped(booking, "take the order", &problem))?,
        };
        booking.outcome = Some(Outcome::Ordered);
        booking.order = Some(Order {
            id,
            total_minor: reviewed.total_minor,
        });
        (work.cart, work.reviewed) = (None, None);
        Ok(())
    }

    fn email(&self, customer: i32) -> String {
        format!("{}-{customer}@example.test", self.prefix)
    }

    /// The session of the customer: the one from an earlier booking, a new account, or the account a broken step opened.
    async fn sign_in(&mut self, booking: &Booking, work: &mut Work) -> Asked<()> {
        let customer = booking.arrival.customer;
        if work.session.is_none() {
            work.session = self.sessions.get(&customer).cloned();
        }
        if work.session.is_some() {
            return Ok(());
        }
        let (email, password) = (self.email(customer), self.password);
        let body = json!({"name":format!("Simulated customer {customer}"),"email":email,"password":password});
        let registered = self
            .desk
            .post(Role::Customer, "/store-api/account/register", body, &[])
            .await;
        let answer = match registered {
            Err(problem) if problem.status == 409 => {
                let cart = self
                    .desk
                    .post(Role::Customer, "/store-api/checkout/cart", json!({}), &[])
                    .await?;
                let token = view::<Cart>(&cart).token.ok_or(Problem::missing("cart"))?;
                let body = json!({"email":email,"password":password});
                self.desk
                    .post(
                        Role::Customer,
                        "/store-api/account/login",
                        body,
                        &[(CART, token.as_str())],
                    )
                    .await?
            }
            answer => answer?,
        };
        let session = view::<Session>(&answer)
            .customer_token
            .ok_or(Problem::missing("customer session"))?;
        self.sessions.insert(customer, session.clone());
        work.session = Some(session);
        Ok(())
    }

    /// Opens a cart, reserves the time and puts the offer into the cart. False when the customer goes without an order.
    async fn reserve(&mut self, booking: &mut Booking, work: &mut Work) -> Result<bool> {
        let session = work.session.clone().unwrap_or_default();
        let opened = self
            .desk
            .post(
                Role::Customer,
                "/store-api/checkout/cart",
                json!({}),
                &[(SESSION, session.as_str())],
            )
            .await
            .map_err(|problem| stopped(booking, "open a cart", &problem))?;
        let token = view::<Cart>(&opened)
            .token
            .ok_or_else(|| stopped(booking, "open a cart", &Problem::missing("cart")))?;
        work.cart = Some(token.clone());
        self.keep(booking, work).await?;
        let headers = [(SESSION, session.as_str()), (CART, token.as_str())];
        let arrival = &booking.arrival;
        let wish = json!({"resourceKey":self.loan(booking)?.resource,"startsAt":arrival.starts_at,"endsAt":arrival.ends_at,"quantity":1});
        let held = self
            .desk
            .post(
                Role::Customer,
                "/store-api/commerce/capacity/reserve",
                wish,
                &headers,
            )
            .await;
        let hold = match held {
            Err(problem) if problem.status == 409 && problem.detail.starts_with(NOTHING_FREE) => {
                refused(booking, problem);
                work.cart = None;
                return Ok(false);
            }
            held => held.and_then(|held| view::<Held>(&held).id.ok_or(Problem::missing("hold"))),
        }
        .map_err(|problem| stopped(booking, "answer the reservation", &problem))?;
        let items = json!({"items":self.items(booking, &hold)?});
        self.desk
            .post(
                Role::Customer,
                "/store-api/checkout/cart/line-item",
                items,
                &headers,
            )
            .await
            .map_err(|problem| stopped(booking, "take the offer into the cart", &problem))?;
        booking.hold = Some(hold);
        if booking.arrival.leaves {
            // The cart stays open and holds its time until the shop frees it, as with every visitor who leaves.
            booking.outcome = Some(Outcome::Left);
            work.cart = None;
            return Ok(false);
        }
        Ok(true)
    }

    /// The line that lends what the customer of a booking takes.
    fn loan(&self, booking: &Booking) -> Result<&LoanLine> {
        let loan = self.plan.offer.loan(&booking.arrival.taken);
        loan.ok_or(bad("Invalid simulation request"))
    }

    /// The line that meters its use.
    fn usage(&self, booking: &Booking) -> Option<&UsageLine> {
        self.plan.offer.usage(&booking.arrival.taken)
    }

    /// The lines of the offer as a storefront puts them into the cart: what every buyer gets and the parts this one takes.
    fn items(&self, booking: &Booking, hold: &str) -> Result<Vec<Value>> {
        let offer = &self.plan.offer;
        let tenant = self.lease.tenant;
        let model = offer.model.split('@').next().unwrap_or_default();
        let arrival = &booking.arrival;
        let line = |product: &str, id: &str, subject: (&str, &str, &str), more: Value| {
            let (source, kind, name) = subject;
            let mut stated = json!({"lineId":id,"offerId":offer.offer,"offerVersion":offer.version,
                "subject":{"tenant":tenant,"source":source,"resourceType":kind,"id":name,"version":"1"}});
            if let (Value::Object(stated), Value::Object(more)) = (&mut stated, more) {
                stated.extend(more);
            }
            json!({"referencedId":product,"quantity":1,"offer":stated})
        };
        let loan = self.loan(booking)?;
        let window = format!("alloc:{hold}");
        let loan = line(
            &loan.product,
            &loan.id,
            ("inventory", "window", &window),
            json!({"commitment":{"kind":"loan_and_return"},"charge":{"kind":"once"},
                "term":{"startEpochSecs":arrival.starts_at,"endEpochSecs":arrival.ends_at}}),
        );
        let usage = self.usage(booking).map(|usage| {
            line(
                &usage.product,
                &usage.id,
                ("orders", "meter", &format!("meter-{model}")),
                json!({"commitment":{"kind":"process_usage"},
                    "charge":{"kind":"metered","unit":usage.unit,"included":usage.included_units,"timing":usage.timing}}),
            )
        });
        let extras = offer.extras(&arrival.taken).map(|extra| {
            let (source, kind, commitment) = match extra.promise {
                Promise::Deliver => ("catalog", "product", json!({"kind":"deliver"})),
                Promise::GrantAccess => ("orders", "entitlement", json!({"kind":"grant_access"})),
                Promise::ProvideService => (
                    "orders",
                    "service_milestone",
                    json!({"kind":"custom","code":"provide_service"}),
                ),
            };
            let charge = if extra.milestone {
                json!({"kind":"milestone","schedule":"acceptance"})
            } else {
                json!({"kind":"once"})
            };
            let subject = (source, kind, extra.subject.as_str());
            let more = json!({"commitment":commitment,"charge":charge});
            line(&extra.product, &extra.id, subject, more)
        });
        Ok(std::iter::once(loan).chain(usage).chain(extras).collect())
    }

    fn order(booking: &Booking) -> &str {
        booking.order.as_ref().map_or("", |order| order.id.as_str())
    }

    /// Records the payment of the order.
    pub async fn pay(&mut self, booking: &Booking) -> Result<()> {
        self.reach(booking, Role::Accounting, "payment", "paid")
            .await
            .map_err(|problem| stopped(booking, "record the payment", &problem))
    }

    /// Brings the payment or the delivery of an order to a state it does not have yet.
    async fn reach(&mut self, booking: &Booking, role: Role, kind: &str, state: &str) -> Asked<()> {
        let path = format!("/api/merchant/orders/{}", Self::order(booking));
        let order: OrderView = view(&self.desk.get(role, &path, &[]).await?);
        let known = if kind == "payment" {
            order.payment.state
        } else {
            order.delivery.state
        };
        if known.as_deref() == Some(state) {
            return Ok(());
        }
        let revision = order.revision.ok_or(Problem::missing("order revision"))?;
        let change = json!({"revision":revision,"kind":kind,"state":state});
        self.desk
            .post(role, &format!("{path}/transition"), change, &[])
            .await
            .map(drop)
    }

    /// Notes the parts that have come, ships the goods whose turn it is, as the shop promised them, and does the services from
    /// the hand-over on. A step can add a part or give the turn to another line, so the shop is asked until nothing is left.
    pub async fn provide(&mut self, booking: &mut Booking, at: i64) -> Result<()> {
        let plan = self.plan;
        let taken = booking.arrival.taken.clone();
        let work = &plan.offer.work(&taken);
        if work.is_empty() && plan.offer.later.is_empty() {
            return Ok(());
        }
        let done = async {
            for _ in 0..=work.len() {
                let duties = self.duties(booking).await?;
                self.note(booking, &duties, at);
                let begun = at >= booking.arrival.starts_at;
                let of = |promise: Promise| {
                    let named =
                        move |duty: &&Duty| work.get(duty.node_key.as_str()) == Some(&promise);
                    duties.iter().filter(named)
                };
                let is = |duty: &Duty, state: &str| duty.state.as_deref() == Some(state);
                let service = of(Promise::ProvideService).find(|duty| begun && is(duty, READY));
                if let Some(service) = service {
                    self.confirm(booking, &service.node_key).await?;
                } else if of(Promise::Deliver).any(|duty| is(duty, READY))
                    && !of(Promise::Deliver).any(|duty| is(duty, WAITS))
                {
                    for state in ["shipped", "delivered"] {
                        self.reach(booking, Role::Employee, "delivery", state)
                            .await?;
                    }
                } else {
                    return Ok(());
                }
            }
            Err(Problem::missing("end of the work it asks for"))
        };
        let done: Asked<()> = done.await;
        done.map_err(|problem| stopped(booking, "take the work of the order as done", &problem))
    }

    /// Notes the parts of the offer that belong to the order by now and did not before.
    fn note(&self, booking: &mut Booking, duties: &[Duty], at: i64) {
        for later in &self.plan.offer.later {
            let there = duties.iter().any(|duty| later.holds(&duty.node_key));
            if there && !booking.has(&later.part) {
                booking.came.push(Came {
                    part: later.part.clone(),
                    at,
                });
            }
        }
    }

    /// Confirms that one line of the order is done. Returns the agreement as it was before.
    async fn confirm(&mut self, booking: &Booking, node: &str) -> Asked<Agreement> {
        let order = Self::order(booking).to_owned();
        let path = format!("{COMMERCE}/agreements/{order}");
        let agreement: Agreement = view(&self.desk.get(Role::Employee, &path, &[]).await?);
        let revision = agreement
            .revision
            .or(agreement.settlement_revision)
            .ok_or(Problem::missing("agreement revision"))?;
        let body = json!({"agreementId":order,"revision":revision,"obligation":node});
        let path = format!("{COMMERCE}/agreements/settle");
        let answer = self.desk.post(Role::Employee, &path, body, &[]).await;
        if let Err(problem) = answer {
            // After a break the line can be done already.
            let met = self
                .duties(booking)
                .await?
                .into_iter()
                .any(|duty| duty.node_key == node && duty.state.as_deref() == Some(MET));
            if !met {
                return Err(problem);
            }
        }
        Ok(agreement)
    }

    async fn duties(&mut self, booking: &Booking) -> Asked<Vec<Duty>> {
        let path = format!("{COMMERCE}/orders/{}/obligations", Self::order(booking));
        let answer = self.desk.get(Role::Employee, &path, &[]).await?;
        Ok(view::<Duties>(&answer).obligations)
    }

    async fn move_rental(&mut self, change: Value) -> Asked<i64> {
        let path = format!("{COMMERCE}/rentals/transition");
        let answer = self.desk.post(Role::Employee, &path, change, &[]).await?;
        view::<Moved>(&answer)
            .rental
            .revision
            .ok_or(Problem::missing("rental revision"))
    }

    /// Hands the thing over and notes when the shop wants it back.
    pub async fn hand_over(&mut self, booking: &mut Booking) -> Result<()> {
        let moved = async {
            let mut loan = self.lent(booking).await?;
            if loan.record.state.as_deref() == Some("reserved") {
                let change = loan.step("handover").ok_or(Problem::missing("hand-over"))?;
                self.move_rental(change).await?;
                // Until the hand-over the shop names its moment, from then on that of the return.
                loan = self.lent(booking).await?;
            }
            Ok(loan.due_at)
        };
        booking.due_at = moved
            .await
            .map_err(|problem| stopped(booking, "hand the thing over", &problem))?;
        Ok(())
    }

    /// Takes the thing back, records the damage if there is any, and closes the rental. The shop keeps nothing of a deposit.
    pub async fn take_back(&mut self, booking: &Booking) -> Result<()> {
        let moved = async {
            let loan = self.lent(booking).await?;
            let back = if booking.arrival.damaged {
                loan.step("claim_damage").map(|step| {
                    json!(Damage {
                        step,
                        damage_minor: 0,
                    })
                })
            } else {
                loan.step("return_clean")
            };
            let revision = match (back, loan.step("close")) {
                (Some(change), _) => self.move_rental(change).await?,
                (None, Some(close)) => view::<RentalView>(&close)
                    .revision
                    .ok_or(Problem::missing("rental revision"))?,
                (None, None) => return Ok(()),
            };
            let close = json!({"id":loan.record.id,"action":"close","revision":revision});
            self.move_rental(close).await.map(drop)
        };
        moved
            .await
            .map_err(|problem| stopped(booking, "take the thing back", &problem))
    }

    async fn lent(&mut self, booking: &Booking) -> Asked<Duty> {
        let node = self.plan.offer.loan(&booking.arrival.taken);
        let node = node.map(|loan| loan.id.as_str());
        self.duties(booking)
            .await?
            .into_iter()
            .find(|duty| Some(duty.node_key.as_str()) == node)
            .ok_or(Problem::missing("rental"))
    }

    /// Reads the meter for a month.
    pub async fn read(&mut self, booking: &mut Booking) -> Result<()> {
        let (Some(reading), Some(usage)) = (booking.next_reading(), self.usage(booking)) else {
            return Ok(());
        };
        let event = format!(
            "{}-{}-{}",
            self.prefix, booking.arrival.number, reading.period
        );
        // The shop counts a reading with the same name once.
        let body = json!({"subscriptionId":Self::order(booking),"externalEventId":event,"source":"simulator",
            "meterUnit":usage.unit,"quantity":reading.units,"periodKey":reading.period});
        self.desk
            .post(
                Role::Employee,
                &format!("{COMMERCE}/metering/record"),
                body,
                &[],
            )
            .await
            .map_err(|problem| stopped(booking, "take the reading", &problem))?;
        booking.readings.push(reading);
        Ok(())
    }

    /// Ends the metering, so that the month of the return is the last one billed.
    pub async fn settle(&mut self, booking: &mut Booking) -> Result<()> {
        let Some(node) = self.usage(booking).map(|usage| usage.id.clone()) else {
            return Ok(());
        };
        let agreement = self
            .confirm(booking, &node)
            .await
            .map_err(|problem| stopped(booking, "end the metering", &problem))?;
        booking.closes_after = agreement.closes_after();
        Ok(())
    }

    /// Records what became of the obligations and what the shop billed.
    pub async fn finish(&mut self, booking: &mut Booking, at: i64) -> Result<()> {
        let path = format!(
            "{COMMERCE}/records/usage?order={}&limit=100",
            Self::order(booking)
        );
        let metered = self.usage(booking).is_some();
        let seen = async {
            let duties = self.duties(booking).await?;
            self.note(booking, &duties, at);
            let mut obligations: Vec<Obligation> = duties
                .into_iter()
                .map(|duty| Obligation {
                    node: duty.node_key,
                    state: duty.state.unwrap_or_default(),
                    overdue_at: duty.overdue_at,
                })
                .collect();
            obligations.sort_by(|one, other| one.node.cmp(&other.node));
            let periods = if metered {
                // Only who may read payments sees what a month cost.
                view::<Periods>(&self.desk.get(Role::Accounting, &path, &[]).await?).elements
            } else {
                Vec::new()
            };
            let mut bills = periods
                .into_iter()
                .map(|period| {
                    Ok(Bill {
                        units: period.total_units.unwrap_or(0),
                        total_minor: period.total_minor.ok_or_else(|| {
                            Problem::missing(&format!("bill for {}", period.period_key))
                        })?,
                        period: period.period_key,
                    })
                })
                .collect::<Asked<Vec<Bill>>>()?;
            bills.sort_by(|one, other| one.period.cmp(&other.period));
            Ok((obligations, bills))
        };
        let (obligations, bills) = seen
            .await
            .map_err(|problem| stopped(booking, "bill the booking in time", &problem))?;
        booking.obligations = obligations;
        booking.bills = bills;
        Ok(())
    }
}

/// A new or known customer.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Session {
    #[serde(deserialize_with = "lenient")]
    customer_token: Option<String>,
}

/// A reserved time.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Held {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}

/// An order as accounting reads it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct OrderView {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    payment: StateView,
    #[serde(deserialize_with = "lenient")]
    delivery: StateView,
}

/// A record with a state.
#[derive(Deserialize, Default)]
#[serde(default)]
struct StateView {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}

/// What an order still owes.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Duties {
    #[serde(deserialize_with = "lenient_list")]
    obligations: Vec<Duty>,
}

/// One obligation with its record and the steps the shop offers for it.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Duty {
    node_key: String,
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    due_at: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    overdue_at: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    record: StateView,
    #[serde(deserialize_with = "lenient_list")]
    actions: Vec<Offered>,
}

impl Duty {
    /// What to send for a step, when the shop offers it.
    fn step(&self, name: &str) -> Option<Value> {
        let offered = self.actions.iter().find(|offered| offered.id == name)?;
        Some(offered.arguments.clone())
    }
}

/// A step the shop offers.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Offered {
    id: String,
    arguments: Value,
}

/// The return of a damaged thing, with what the shop keeps of the deposit for it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Damage {
    #[serde(flatten)]
    step: Value,
    damage_minor: i64,
}

/// A rental after a step.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Moved {
    #[serde(deserialize_with = "lenient")]
    rental: RentalView,
}

/// The revision of a rental.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RentalView {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}

/// An agreement with the revision a settlement names and the terms it is billed by.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Agreement {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    settlement_revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    kernel_projection: Projection,
}

impl Agreement {
    /// How long after its end the shop closes a month.
    fn closes_after(&self) -> Option<i64> {
        self.kernel_projection
            .agreed
            .terms
            .iter()
            .find_map(|version| version.terms.billing.close_after_secs)
    }
}

/// What the kernel knows about an agreement.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Projection {
    #[serde(deserialize_with = "lenient")]
    agreed: Agreed,
}

/// The agreed terms.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Agreed {
    #[serde(deserialize_with = "lenient_list")]
    terms: Vec<TermsVersion>,
}

/// One version of the terms.
#[derive(Deserialize, Default)]
#[serde(default)]
struct TermsVersion {
    #[serde(deserialize_with = "lenient")]
    terms: Terms,
}

/// The terms, as far as they are about billing.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Terms {
    #[serde(deserialize_with = "lenient")]
    billing: Billing,
}

/// When a period is closed.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Billing {
    #[serde(deserialize_with = "lenient")]
    close_after_secs: Option<i64>,
}

/// The metered months of an order.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Periods {
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<Period>,
}

/// One metered month.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Period {
    period_key: String,
    #[serde(deserialize_with = "lenient")]
    total_units: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<i64>,
}
