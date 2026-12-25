//! What a withdrawal takes out of an order: goods that never leave the shop, goods that have to come back, and the part
//! of the price the buyer does not owe any more or gets back; and goods that came back without one. The order document
//! keeps every accepted withdrawal, everything that came back, and which of it went into the stock again.
use crate::types::order_document::DeliveryControl;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::{lenient, lenient_list, merge, view};
use veyndo_core::document_slot::field;
use veyndo_core::{Result, bad, conflict};
use veyndo_pricing::decimal::Decimal;
use veyndo_pricing::money::Minor;

/// A parcel whose goods stay in the shop: the buyer withdrew before it left.
pub const WITHDRAWN: &str = "withdrawn";
/// A parcel that left and whose goods are all back.
pub const RETURNED: &str = "returned";
const EXPECTED: &str = "expected";
const RECEIVED: &str = "received";

/// Whether a parcel in this state neither has to leave nor to arrive any more.
pub fn settled_parcel(state: &str) -> bool {
    matches!(state, WITHDRAWN | RETURNED)
}

/// A number of pieces of one article.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quantity {
    pub id: String,
    pub quantity: u64,
}

/// Pieces that left with a parcel and have to come back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Coming {
    pub delivery_index: usize,
    pub id: String,
    pub quantity: u64,
}

/// One accepted withdrawal of an order, or goods that came back while the contract about them stands. The second names
/// no positions and no money, only what came back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Return {
    /// The consumer request that filed it, or a name the order gave to goods the merchant took back.
    pub id: String,
    /// `expected` while goods are out, `received` once nothing has to come back any more.
    pub state: String,
    /// Whether it ends the whole contract, with everything that was left of it.
    pub whole: bool,
    pub positions: Vec<Quantity>,
    /// Those of the positions nobody named: they went along because the model of the order says so.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub along: Vec<Quantity>,
    pub coming: Vec<Coming>,
    /// The part of its price the buyer had not paid and does not owe any more.
    pub credit_minor: i64,
    /// The part of its price that goes back to the buyer.
    pub refund_minor: i64,
    /// The pieces that went back into the stock, once somebody decided that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restocked: Option<Vec<Quantity>>,
    /// Its goods are back, and nobody said yet which of them go into the stock.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub undecided: bool,
}

impl Return {
    pub fn received(&self) -> bool {
        self.state == RECEIVED
    }

    /// The returned pieces that the stock has again.
    pub fn sellable(&self) -> &[Quantity] {
        self.restocked.as_deref().unwrap_or_default()
    }

    /// The pieces of every article that come or came back with it.
    pub fn pieces(&self) -> Vec<Quantity> {
        listed(coming_of(std::iter::once(self)))
    }

    /// Whether its goods came back while the contract about them stands.
    fn beside_the_contract(&self) -> bool {
        !self.whole && self.positions.is_empty()
    }

    fn value_minor(&self) -> i64 {
        self.credit_minor.saturating_add(self.refund_minor)
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Recorded {
    #[serde(deserialize_with = "lenient_list")]
    returns: Vec<Return>,
}

/// The accepted withdrawals of an order, oldest first.
pub fn returns(order: &Value) -> Vec<Return> {
    view::<Recorded>(order).returns
}

/// The part of the price the buyer does not owe any more because of accepted withdrawals.
pub fn credited_minor(order: &Value) -> i64 {
    returns(order)
        .iter()
        .fold(0, |sum, entry| sum.saturating_add(entry.credit_minor))
}

/// The price of everything that was withdrawn: what the buyer does not owe any more and what went or goes back.
pub fn returned_minor(order: &Value) -> i64 {
    returns(order)
        .iter()
        .fold(0, |sum, entry| sum.saturating_add(entry.value_minor()))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Parcel {
    state: String,
    #[serde(deserialize_with = "lenient_list")]
    positions: Vec<Quantity>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Priced {
    total_price: Option<Decimal>,
    #[serde(deserialize_with = "lenient_list")]
    calculated_taxes: Vec<Tax>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Tax {
    tax: Option<Decimal>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Line {
    id: String,
    referenced_id: Option<String>,
    quantity: u64,
    #[serde(deserialize_with = "lenient")]
    price: Priced,
}

impl Line {
    fn article(&self) -> &str {
        self.referenced_id.as_deref().unwrap_or(&self.id)
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CartPrice {
    tax_status: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Cart {
    #[serde(deserialize_with = "lenient_list")]
    line_items: Vec<Line>,
    #[serde(deserialize_with = "lenient")]
    price: CartPrice,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Currency {
    scale: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Money {
    minor: i64,
    #[serde(deserialize_with = "lenient")]
    currency: Currency,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Subject {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Fulfilment {
    kind: String,
}

/// What one line of the order promises.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Promise {
    #[serde(deserialize_with = "lenient")]
    line_id: String,
    #[serde(deserialize_with = "lenient")]
    subject: Subject,
    #[serde(deserialize_with = "lenient")]
    fulfilment: Fulfilment,
}

/// The facts of an order a withdrawal reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Ordered {
    #[serde(deserialize_with = "lenient")]
    cart: Cart,
    #[serde(deserialize_with = "lenient")]
    money: Money,
    #[serde(deserialize_with = "lenient_list")]
    deliveries: Vec<Parcel>,
    #[serde(deserialize_with = "lenient_list")]
    obligations: Vec<Promise>,
}

/// Reads an order for a withdrawal. A parcel that lists nothing holds the shipped lines no other parcel lists: the
/// orders of a marketplace name their goods only once.
fn read(order: &Value) -> Ordered {
    let mut ordered: Ordered = view(order);
    if ordered.deliveries.iter().all(|p| !p.positions.is_empty()) {
        return ordered;
    }
    let listed = in_parcels(&ordered);
    let lines = ordered.cart.line_items.iter();
    let unlisted = lines
        .filter(|line| line.quantity > 0 && !listed.contains(line.article()))
        .filter(|line| !elsewhere(&ordered, line.article()))
        .map(|line| Quantity {
            id: line.article().into(),
            quantity: line.quantity,
        })
        .collect();
    if let Some(parcel) = ordered
        .deliveries
        .iter_mut()
        .find(|parcel| parcel.positions.is_empty())
    {
        parcel.positions = unlisted;
    }
    ordered
}

/// What a reviewer accepts.
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    /// The consumer request.
    pub id: &'a str,
    /// The withdrawn pieces; without any, and without a part, the withdrawal covers everything that is left.
    pub positions: &'a [Quantity],
    /// The articles of the parts of an offer that go as a whole, with all that is left of them.
    pub parts: &'a [String],
    /// Whether the goods that had left are back already.
    pub goods_received: bool,
    /// Whether it is about goods that are back: only pieces that had left are taken, and nothing that is still here.
    pub from_buyer: bool,
    /// The pieces of the received goods that go into the stock again; without it that is decided later.
    pub restock: Option<&'a [Quantity]>,
}

/// A withdrawal that was taken out of an order document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    /// Its amounts are still open; `Return::settle` divides `value_minor`.
    pub entry: Return,
    /// What the withdrawn goods cost the buyer.
    pub value_minor: i64,
    /// Pieces that never left and are free again.
    pub free: Vec<Quantity>,
}

fn sums<'a>(goods: impl Iterator<Item = &'a Quantity>) -> BTreeMap<String, u64> {
    let mut sums = BTreeMap::new();
    for part in goods.filter(|part| part.quantity > 0) {
        *sums.entry(part.id.clone()).or_default() += part.quantity;
    }
    sums
}

/// The pieces of every article once.
pub fn total<'a>(goods: impl Iterator<Item = &'a Quantity>) -> Vec<Quantity> {
    listed(sums(goods))
}

fn listed(sums: BTreeMap<String, u64>) -> Vec<Quantity> {
    sums.into_iter()
        .filter(|(_, quantity)| *quantity > 0)
        .map(|(id, quantity)| Quantity { id, quantity })
        .collect()
}

fn coming_of<'a>(entries: impl Iterator<Item = &'a Return>) -> BTreeMap<String, u64> {
    let mut sums = BTreeMap::new();
    for part in entries.flat_map(|entry| &entry.coming) {
        *sums.entry(part.id.clone()).or_default() += part.quantity;
    }
    sums
}

/// The pieces of a parcel that did not come back and were not withdrawn after it left.
fn still_out(parcel: &Parcel, index: usize, earlier: &[Return]) -> BTreeMap<String, u64> {
    let mut out = sums(parcel.positions.iter());
    for back in earlier.iter().flat_map(|entry| &entry.coming) {
        if back.delivery_index == index
            && let Some(quantity) = out.get_mut(&back.id)
        {
            *quantity = quantity.saturating_sub(back.quantity);
        }
    }
    out
}

/// What the whole line cost the buyer, taxes included.
fn paid_for(line: &Line, net: bool, scale: u8) -> Result<i64> {
    let taxes = line.price.calculated_taxes.iter().filter_map(|tax| tax.tax);
    let parts = line
        .price
        .total_price
        .into_iter()
        .chain(taxes.filter(|_| net));
    let parts = parts
        .map(|part| Minor::from_decimal(part, scale))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(bad)?;
    Ok(Minor::sum(parts, scale).map_err(bad)?.minor())
}

/// The price of the withdrawn pieces. The pieces of one line always add up to what the line cost, in whatever order
/// they are withdrawn. Of an article that several lines sell, the pieces of the first line go first.
fn price_of(ordered: &Ordered, withdrawn: &[Quantity], earlier: &[Return]) -> Result<i64> {
    let before = sums(earlier.iter().flat_map(|entry| &entry.positions));
    let (net, scale) = (
        ordered.cart.price.tax_status == "net",
        ordered.money.currency.scale,
    );
    let mut value = 0_i128;
    for part in withdrawn {
        let lines = (ordered.cart.line_items.iter())
            .filter(|line| line.article() == part.id && line.quantity > 0)
            .map(|line| Ok((i128::from(paid_for(line, net, scale)?), line.quantity)))
            .collect::<Result<Vec<_>>>()?;
        if lines.is_empty() {
            return Err(bad("The order has no price for a withdrawn article"));
        }
        let up_to = |mut pieces: u64| {
            let mut sum = 0;
            for (total, quantity) in &lines {
                let taken = pieces.min(*quantity);
                pieces -= taken;
                sum += total * i128::from(taken) / i128::from(*quantity);
            }
            sum
        };
        let known = before.get(&part.id).copied().unwrap_or(0);
        value += up_to(known.saturating_add(part.quantity)) - up_to(known);
    }
    i64::try_from(value).map_err(|_| bad("The withdrawn goods have no exact price"))
}

/// What the buyer paid for all that is left of some articles.
pub fn price_left(order: &Value, articles: &[String]) -> Result<i64> {
    let left = sold_lines(order).into_iter();
    let left: Vec<Quantity> = left
        .filter(|line| line.left > 0 && articles.contains(&line.article))
        .map(|line| Quantity {
            id: line.article,
            quantity: line.left,
        })
        .collect();
    price_of(&read(order), &left, &returns(order))
}

/// The articles the parcels of an order list.
fn in_parcels(ordered: &Ordered) -> BTreeSet<&str> {
    let parcels = ordered.deliveries.iter();
    parcels
        .flat_map(|parcel| &parcel.positions)
        .map(|position| position.id.as_str())
        .collect()
}

fn is_shipped(promise: &Promise) -> bool {
    matches!(promise.fulfilment.kind.as_str(), "" | "shipment")
}

/// Whether the order promises this article in a parcel (`shipped`) or in another way. A promise names the article or,
/// like a loan, the resource behind it; then it is about the line at the same place.
fn promised(ordered: &Ordered, article: &str, shipped: bool) -> bool {
    let lines = &ordered.cart.line_items;
    let promises = ordered.obligations.iter().enumerate();
    promises
        .filter(|(_, promise)| is_shipped(promise) == shipped)
        .any(|(place, promise)| {
            let subject = promise.subject.id.as_str();
            let named = lines.iter().find(|line| line.article() == subject);
            named.or(lines.get(place)).map(Line::article) == Some(article)
        })
}

/// Whether the order lends, books or grants this article instead of handing it over for good.
fn elsewhere(ordered: &Ordered, article: &str) -> bool {
    promised(ordered, article, false)
}

/// Whether nothing of this article travels: the order lends, books or grants it and does not sell it as goods as well.
fn never_travels(ordered: &Ordered, article: &str) -> bool {
    elsewhere(ordered, article) && !promised(ordered, article, true)
}

/// For every parcel of an order whether it only lists what the order lends, books or grants. Such a parcel neither has
/// to leave nor to arrive: those articles have steps of their own.
pub fn without_goods(order: &Value) -> Vec<bool> {
    let ordered = read(order);
    ordered
        .deliveries
        .iter()
        .map(|parcel| {
            let mut listed = parcel.positions.iter().peekable();
            listed.peek().is_some() && listed.all(|part| never_travels(&ordered, &part.id))
        })
        .collect()
}

/// A line of an order that was sold as part of an offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoldLine {
    pub line: String,
    pub article: String,
    /// The pieces that were not withdrawn yet.
    pub left: u64,
    /// Whether another line sold the same article, so that naming it says nothing about this one.
    pub shared: bool,
}

/// The lines of an order that carry a promise, each with the article it was sold as.
pub fn sold_lines(order: &Value) -> Vec<SoldLine> {
    let ordered: Ordered = view(order);
    let returns = returns(order);
    let before = sums(returns.iter().flat_map(|entry| &entry.positions));
    let lines = &ordered.cart.line_items;
    (ordered.obligations.iter().zip(lines))
        .map(|(promise, line)| SoldLine {
            line: promise.line_id.clone(),
            article: line.article().into(),
            left: (line.quantity).saturating_sub(before.get(line.article()).copied().unwrap_or(0)),
            shared: (lines.iter())
                .filter(|other| other.article() == line.article())
                .count()
                > 1,
        })
        .collect()
}

/// Whether an article was sold as a line of one part of an offer.
fn of_a_part(ordered: &Ordered, article: &str) -> bool {
    (ordered.obligations.iter().zip(&ordered.cart.line_items))
        .any(|(promise, line)| line.article() == article && promise.line_id.contains(':'))
}

/// The pieces the reviewer named, each of them of an article the order sold and that was not withdrawn yet, and all that is
/// left of the parts that go.
fn named(
    ordered: &Ordered,
    wanted: &Wanted<'_>,
    available: &BTreeMap<String, u64>,
) -> Result<BTreeMap<String, u64>> {
    let mut chosen = BTreeMap::new();
    for part in wanted.positions {
        if part.quantity == 0 || chosen.contains_key(&part.id) {
            return Err(bad("Name every withdrawn article once and with its pieces"));
        }
        if elsewhere(ordered, &part.id) && !wanted.parts.contains(&part.id) {
            return Err(conflict(if of_a_part(ordered, &part.id) {
                "A part of an offer is withdrawn as a whole"
            } else {
                "Access, bookings and loans are withdrawn with the whole order"
            }));
        }
        if available.get(&part.id).copied().unwrap_or(0) < part.quantity {
            return Err(conflict(
                "The order does not have that many pieces of a withdrawn article left",
            ));
        }
        chosen.insert(part.id.clone(), part.quantity);
    }
    for id in wanted.parts {
        let left = available.get(id).copied().unwrap_or(0);
        if left > 0 {
            chosen.insert(id.clone(), left);
        }
    }
    Ok(chosen)
}

/// The pieces of `parcel` that a withdrawal takes; what it takes is no longer wanted from the next parcel.
fn take_from(
    wanted: &mut BTreeMap<String, u64>,
    parcel: &BTreeMap<String, u64>,
) -> BTreeMap<String, u64> {
    let mut taken = BTreeMap::new();
    for (id, held) in parcel {
        let Some(open) = wanted.get_mut(id) else {
            continue;
        };
        let part = (*open).min(*held);
        *open -= part;
        if part > 0 {
            taken.insert(id.clone(), part);
        }
    }
    taken
}

/// Keeps withdrawn goods of an open parcel in the shop. The rest of the parcel still leaves; withdrawn pieces move into
/// a parcel of their own that never does.
fn withhold(
    parcels: &mut Vec<Value>,
    index: usize,
    id: &str,
    taken: &BTreeMap<String, u64>,
) -> Result<()> {
    let parcel = parcels
        .get_mut(index)
        .ok_or_else(|| bad("Shipment unavailable"))?;
    let mut kept = Vec::new();
    let mut held = Vec::new();
    for position in view::<Positions>(parcel).positions {
        let own: Quantity = view(&position);
        let part = taken.get(&own.id).copied().unwrap_or(0);
        for (quantity, goods) in [
            (own.quantity.saturating_sub(part), &mut kept),
            (part, &mut held),
        ] {
            if quantity > 0 {
                let mut position = position.clone();
                merge(&mut position, json!({ "quantity": quantity }))?;
                goods.push(position);
            }
        }
    }
    if kept.is_empty() {
        return merge(parcel, json!({ "state": WITHDRAWN }));
    }
    let mut apart = parcel.clone();
    merge(parcel, json!({ "positions": kept }))?;
    if let Some(fields) = apart.as_object_mut() {
        for name in ["trackingCode", "trackingUrl", "label"] {
            fields.remove(name);
        }
    }
    merge(
        &mut apart,
        json!({"id": format!("{id}:{index}"), "state": WITHDRAWN, "positions": held,
            "shippingCosts": {"unitPrice":0,"totalPrice":0,"netPrice":0,"tax":0,"calculatedTaxes":[]}}),
    )?;
    parcels.push(apart);
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Positions {
    #[serde(deserialize_with = "lenient_list")]
    positions: Vec<Value>,
}

/// What every parcel holds that is still promised, whether it left the shop or not.
fn under_contract(ordered: &Ordered, earlier: &[Return]) -> Vec<BTreeMap<String, u64>> {
    // What never travels leaves no trace in a parcel when it is withdrawn.
    let mut gone = sums(earlier.iter().flat_map(|entry| &entry.positions));
    gone.retain(|id, _| never_travels(ordered, id));
    (ordered.deliveries.iter().enumerate())
        .map(|(index, parcel)| {
            let mut held = still_out(parcel, index, earlier);
            // What never travelled with a parcel that is over is still promised.
            held.retain(|id, _| !settled_parcel(&parcel.state) || never_travels(ordered, id));
            for (id, taken) in take_from(&mut gone, &held) {
                held.entry(id).and_modify(|quantity| *quantity -= taken);
            }
            held
        })
        .collect()
}

/// Takes a withdrawal out of the order document: parcels that did not leave stay, what left has to come back.
/// `None` when an earlier withdrawal took everything already.
pub fn take(order: &mut Value, wanted: Wanted<'_>) -> Result<Option<Taken>> {
    let ordered = read(order);
    let earlier = returns(order);
    if wholly_withdrawn(order) {
        return Ok(None);
    }
    let mut parcels: Vec<Value> = view::<Shipped>(order).deliveries;
    // From now on every parcel says what it holds, because a part of it may stay here or come back.
    for (stored, parcel) in parcels.iter_mut().zip(&ordered.deliveries) {
        if view::<Positions>(stored).positions.is_empty() && !parcel.positions.is_empty() {
            merge(stored, json!({ "positions": parcel.positions }))?;
        }
    }
    let goods = under_contract(&ordered, &earlier);
    let everything = wanted.positions.is_empty() && wanted.parts.is_empty();
    // What is in no parcel, such as a digital article, is withdrawn without anything to keep back. A booked time or work
    // goes with its whole part or with the whole order.
    let mut left = unshipped(&ordered, &earlier);
    let mut loose = left.clone();
    loose.retain(|id, quantity| {
        let goes = everything || !elsewhere(&ordered, id) || wanted.parts.contains(id);
        *quantity > 0 && goes
    });
    let mut available = if wanted.from_buyer {
        BTreeMap::new()
    } else {
        loose.clone()
    };
    for (stored, parcel) in ordered.deliveries.iter().zip(&goods) {
        for (id, quantity) in parcel {
            if !wanted.from_buyer || stored.state != "open" {
                *available.entry(id.clone()).or_default() += quantity;
            }
            *left.entry(id.clone()).or_default() += quantity;
        }
    }
    // What came back earlier is still paid for: the buyer can withdraw from it, and nothing has to travel for that.
    for (id, quantity) in kept_contract(&ordered, &earlier, &left) {
        if !wanted.from_buyer {
            *available.entry(id.clone()).or_default() += quantity;
        }
        *left.entry(id).or_default() += quantity;
    }
    let chosen = if everything {
        available.clone()
    } else {
        named(&ordered, &wanted, &available)?
    };
    let whole = everything || chosen == drained(&left);
    let asked = sums(wanted.positions.iter());
    let along = |(id, quantity): (&String, &u64)| {
        let more = quantity - asked.get(id).copied().unwrap_or(0).min(*quantity);
        (id.clone(), more)
    };
    let along = if wanted.positions.is_empty() {
        Vec::new()
    } else {
        listed(chosen.iter().map(along).collect())
    };
    let mut open = chosen.clone();
    let mut free = BTreeMap::new();
    let mut coming = Vec::new();
    for at_home in [true, false] {
        for (index, parcel) in goods.iter().enumerate() {
            let stored = &ordered.deliveries[index];
            if (stored.state == "open") != at_home || at_home && wanted.from_buyer {
                continue;
            }
            let taken = take_from(&mut open, parcel);
            if taken.is_empty() {
                continue;
            }
            if at_home {
                if !view::<DeliveryControl>(&parcels[index]).booking.is_null() {
                    return Err(conflict(
                        "A carrier booking of this parcel is still open. Release it before you accept the withdrawal",
                    ));
                }
                withhold(&mut parcels, index, wanted.id, &taken)?;
                for (id, quantity) in taken {
                    *free.entry(id).or_default() += quantity;
                }
            } else {
                let goods = taken
                    .into_iter()
                    .filter(|(id, _)| !never_travels(&ordered, id));
                coming.extend(goods.map(|(id, quantity)| Coming {
                    delivery_index: index,
                    id,
                    quantity,
                }));
            }
        }
    }
    if !wanted.from_buyer {
        for (id, quantity) in take_from(&mut open, &loose) {
            *free.entry(id).or_default() += quantity;
        }
    }
    let positions = listed(chosen);
    let left = earlier
        .iter()
        .fold(ordered.money.minor, |left, entry| {
            left - entry.value_minor()
        })
        .max(0);
    let value_minor = if whole {
        left
    } else {
        price_of(&ordered, &positions, &earlier)?.clamp(0, left)
    };
    if whole {
        free.extend(unshipped(&ordered, &earlier));
    }
    let entry = Return {
        id: wanted.id.into(),
        state: if coming.is_empty() {
            RECEIVED
        } else {
            EXPECTED
        }
        .into(),
        whole,
        positions,
        along,
        coming,
        ..Return::default()
    };
    if !parcels.is_empty() {
        merge(order, json!({ "deliveries": parcels }))?;
    }
    store(order, &earlier, &entry)?;
    let mut entry = entry;
    if wanted.goods_received && !entry.received() {
        entry = receive(order, wanted.id)?;
        if let Some(pieces) = wanted.restock {
            entry = restock(order, wanted.id, pieces)?;
        }
    }
    Ok(Some(Taken {
        entry,
        value_minor,
        free: listed(free),
    }))
}

fn drained(available: &BTreeMap<String, u64>) -> BTreeMap<String, u64> {
    available
        .iter()
        .filter(|(_, quantity)| **quantity > 0)
        .map(|(id, quantity)| (id.clone(), *quantity))
        .collect()
}

/// The pieces that came back while their contract stands and that nobody withdrew since. `left` is what the order still
/// has of every article beside them.
fn kept_contract(
    ordered: &Ordered,
    earlier: &[Return],
    left: &BTreeMap<String, u64>,
) -> BTreeMap<String, u64> {
    let mut kept = coming_of(earlier.iter().filter(|entry| entry.beside_the_contract()));
    let withdrawn = sums(earlier.iter().flat_map(|entry| &entry.positions));
    for (id, quantity) in &mut kept {
        let sold: u64 = (ordered.cart.line_items.iter())
            .filter(|line| line.article() == id)
            .map(|line| line.quantity)
            .sum();
        let elsewhere = [&withdrawn, left].map(|known| known.get(id).copied().unwrap_or(0));
        *quantity = (*quantity).min(sold.saturating_sub(elsewhere.iter().sum()));
    }
    kept.retain(|_, quantity| *quantity > 0);
    kept
}

/// Lines that travel in no parcel: nothing of them ever left the shop.
fn unshipped(ordered: &Ordered, earlier: &[Return]) -> BTreeMap<String, u64> {
    let shipped = sums(
        ordered
            .deliveries
            .iter()
            .flat_map(|parcel| &parcel.positions),
    );
    let before = sums(earlier.iter().flat_map(|entry| &entry.positions));
    ordered
        .cart
        .line_items
        .iter()
        .filter(|line| !shipped.contains_key(line.article()))
        .map(|line| {
            let known = before.get(line.article()).copied().unwrap_or(0);
            (
                line.article().to_string(),
                line.quantity.saturating_sub(known),
            )
        })
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Shipped {
    #[serde(deserialize_with = "lenient_list")]
    deliveries: Vec<Value>,
}

/// Writes a withdrawal into the document, in place of the one with the same id or after the others.
fn store(order: &mut Value, known: &[Return], entry: &Return) -> Result<()> {
    let mut entries: Vec<&Return> = known.iter().filter(|other| other.id != entry.id).collect();
    entries.push(entry);
    merge(order, json!({ "returns": entries }))
}

/// Divides the price of a withdrawal: what the buyer still owes of it is waived, what was paid goes back.
/// `open_minor` is owed right now, `paid_minor` was captured for good and `promised_minor` already goes back.
pub fn divide(
    order: &mut Value,
    taken: &Taken,
    (open_minor, paid_minor, promised_minor): (i64, i64, i64),
) -> Result<Return> {
    let mut entry = taken.entry.clone();
    entry.credit_minor = taken.value_minor.min(open_minor.max(0));
    entry.refund_minor = (taken.value_minor - entry.credit_minor)
        .min(paid_minor - promised_minor)
        .max(0);
    let known = returns(order);
    let mut entries: Vec<Return> = known;
    for stored in entries.iter_mut().filter(|stored| stored.id == entry.id) {
        *stored = entry.clone();
    }
    merge(order, json!({ "returns": entries }))?;
    Ok(entry)
}

/// Records that the goods of a withdrawal are back. A parcel whose goods all came back is over, whatever else it lists.
pub fn receive(order: &mut Value, id: &str) -> Result<Return> {
    let mut entries = returns(order);
    let entry = entries
        .iter_mut()
        .find(|entry| entry.id == id)
        .filter(|entry| !entry.received())
        .ok_or_else(|| conflict("The order does not expect these goods back"))?;
    entry.state = RECEIVED.into();
    entry.undecided = !entry.coming.is_empty();
    let entry = entry.clone();
    let back: Vec<Return> = entries.iter().filter(|e| e.received()).cloned().collect();
    let ordered = read(order);
    if let Some(parcels) = field(order, "deliveries")?.as_array_mut() {
        for (index, parcel) in ordered.deliveries.iter().enumerate() {
            let touched = entry.coming.iter().any(|part| part.delivery_index == index);
            if touched
                && still_out(parcel, index, &back)
                    .iter()
                    .all(|(id, left)| *left == 0 || never_travels(&ordered, id))
                && let Some(stored) = parcels.get_mut(index)
            {
                merge(stored, json!({ "state": RETURNED }))?;
            }
        }
    }
    merge(order, json!({ "returns": entries }))?;
    Ok(entry)
}

/// The pieces of every article that left the shop and are not back. `arrived` counts only what reached the buyer. What the
/// order lends, books or grants has steps of its own and is no part of it.
pub fn with_buyer(order: &Value, arrived: bool) -> Vec<Quantity> {
    let mut out = BTreeMap::new();
    for (_, parcel) in out_by_parcel(&read(order), &returns(order), arrived) {
        for (id, quantity) in parcel {
            *out.entry(id).or_default() += quantity;
        }
    }
    listed(out)
}

/// The pieces in the order the lines name their articles.
pub fn by_line(order: &Value, mut pieces: Vec<Quantity>) -> Vec<Quantity> {
    let lines = read(order).cart.line_items;
    pieces.sort_by_key(|part| lines.iter().position(|line| line.article() == part.id));
    pieces
}

/// The same pieces by the parcel they left with.
fn out_by_parcel(
    ordered: &Ordered,
    earlier: &[Return],
    arrived: bool,
) -> Vec<(usize, BTreeMap<String, u64>)> {
    // An article the order sells and lends as well: only the sold pieces are the buyer's to bring back.
    let mut lent = BTreeMap::new();
    for (line, promise) in ordered.cart.line_items.iter().zip(&ordered.obligations) {
        if !is_shipped(promise) {
            *lent.entry(line.article().to_owned()).or_default() += line.quantity;
        }
    }
    let left = |parcel: &Parcel| match parcel.state.as_str() {
        "delivered" => true,
        "open" => false,
        state => !arrived && !settled_parcel(state),
    };
    (ordered.deliveries.iter().enumerate())
        .filter(|(_, parcel)| left(parcel))
        .map(|(index, parcel)| {
            let mut out = still_out(parcel, index, earlier);
            out.retain(|id, _| !never_travels(ordered, id));
            for (id, apart) in take_from(&mut lent, &out) {
                out.entry(id).and_modify(|quantity| *quantity -= apart);
            }
            (index, out)
        })
        .collect()
}

/// Records goods that are back while the contract about them stands: the buyer exchanges them, or their money went back
/// before. Only what reached the buyer comes back this way; a parcel that is still under way has not kept its promise.
pub fn bring_back(order: &mut Value, id: &str, pieces: &[Quantity]) -> Result<Return> {
    let earlier = returns(order);
    let mut open = sums(pieces.iter());
    let mut coming = Vec::new();
    for (delivery_index, parcel) in out_by_parcel(&read(order), &earlier, true) {
        let taken = take_from(&mut open, &parcel).into_iter();
        coming.extend(taken.map(|(id, quantity)| Coming {
            delivery_index,
            id,
            quantity,
        }));
    }
    if open.values().any(|quantity| *quantity > 0) {
        return Err(conflict(
            "Goods that are still on their way to the buyer come back together with their price",
        ));
    }
    let entry = Return {
        id: id.into(),
        state: EXPECTED.into(),
        coming,
        ..Return::default()
    };
    store(order, &earlier, &entry)?;
    receive(order, id)
}

/// Whether every article is named once and with at least one piece.
pub fn named_once(pieces: &[Quantity]) -> Result<()> {
    let mut known = BTreeSet::new();
    let once = |part: &Quantity| part.quantity > 0 && known.insert(part.id.clone());
    if pieces.iter().all(once) {
        return Ok(());
    }
    Err(bad("Name every article once and with its pieces"))
}

/// Decides which pieces of a return go back into the stock; the others cannot be sold any more. That is decided once.
pub fn restock(order: &mut Value, id: &str, pieces: &[Quantity]) -> Result<Return> {
    let mut entries = returns(order);
    let entry = entries
        .iter_mut()
        .find(|entry| entry.id == id && entry.undecided)
        .ok_or_else(|| conflict("It was already decided which of these goods go into the stock"))?;
    named_once(pieces)?;
    let back = sums(entry.pieces().iter());
    if (pieces.iter()).any(|part| back.get(&part.id).is_none_or(|back| *back < part.quantity)) {
        return Err(conflict(
            "Only pieces that came back with this return go into the stock",
        ));
    }
    entry.restocked = Some(pieces.to_vec());
    entry.undecided = false;
    let entry = entry.clone();
    merge(order, json!({ "returns": entries }))?;
    Ok(entry)
}

/// The pieces of an order that never left the shop and were not withdrawn: what its cancellation frees.
/// `None` when no parcel ever left, so that everything the order holds is free.
pub fn at_home(order: &Value) -> Option<Vec<Quantity>> {
    let ordered = read(order);
    if ordered
        .deliveries
        .iter()
        .all(|parcel| matches!(parcel.state.as_str(), "open" | WITHDRAWN))
    {
        return None;
    }
    let mut free = sums(
        ordered
            .deliveries
            .iter()
            .filter(|parcel| parcel.state == "open")
            .flat_map(|parcel| &parcel.positions),
    );
    free.extend(unshipped(&ordered, &returns(order)));
    Some(listed(free))
}

/// Whether an accepted withdrawal ended the whole contract. Its goods or its money may still be on their way.
pub fn wholly_withdrawn(order: &Value) -> bool {
    returns(order).iter().any(|entry| entry.whole)
}

/// Whether nothing the order had of these articles is left to the buyer.
pub fn withdrawn_articles(order: &Value, articles: &[&str]) -> bool {
    if wholly_withdrawn(order) {
        return true;
    }
    let back = returns(order);
    let back = sums(back.iter().flat_map(|entry| &entry.positions));
    let lines = view::<Ordered>(order).cart.line_items;
    let mut sold = lines
        .iter()
        .filter(|line| line.quantity > 0 && articles.contains(&line.article()))
        .peekable();
    sold.peek().is_some()
        && sold.all(|line| {
            back.get(line.article())
                .is_some_and(|q| *q >= line.quantity)
        })
}

/// Whether the whole contract was withdrawn and nothing has to come back any more.
pub fn given_back(order: &Value) -> bool {
    wholly_withdrawn(order) && returns(order).iter().all(Return::received)
}

/// A withdrawal is accepted once. Accepting it again may repeat what was accepted, and nothing else.
pub fn accepted_again(order: &Value, wanted: Wanted<'_>) -> Result<()> {
    let entries = returns(order);
    let Some(entry) = entries.iter().find(|entry| entry.id == wanted.id) else {
        return Ok(());
    };
    let same = if wanted.positions.is_empty() {
        entry.whole
    } else {
        let named = [wanted.positions, &entry.along].concat();
        sums(named.iter()) == sums(entry.positions.iter())
    };
    if !same {
        return Err(conflict(
            "The withdrawal was already accepted for other pieces",
        ));
    }
    if wanted.goods_received && !entry.received() {
        return Err(conflict(
            "The withdrawal was already accepted. Record on its order that the goods are back",
        ));
    }
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Identified {
    #[serde(deserialize_with = "lenient")]
    id: String,
}

/// The parcels an order was placed with: pieces a withdrawal kept back are in the parcel they were taken from again.
pub fn agreed_parcels(order: &Value) -> Result<Vec<Value>> {
    let entries = returns(order);
    let mut parcels: Vec<Option<Value>> = view::<Shipped>(order)
        .deliveries
        .into_iter()
        .map(Some)
        .collect();
    for index in 0..parcels.len() {
        let id = view::<Identified>(parcels[index].as_ref().unwrap_or(&Value::Null)).id;
        let source = id
            .rsplit_once(':')
            .filter(|(request, _)| entries.iter().any(|entry| entry.id == *request))
            .and_then(|(_, source)| source.parse::<usize>().ok())
            .filter(|source| *source < index);
        let Some(source) = source else { continue };
        if let Some(apart) = parcels[index].take()
            && let Some(parcel) = parcels[source].as_mut()
        {
            put_back(parcel, view::<Positions>(&apart).positions)?;
        }
    }
    Ok(parcels.into_iter().flatten().collect())
}

/// Adds positions to a parcel; pieces of an article it holds already join them.
fn put_back(parcel: &mut Value, positions: Vec<Value>) -> Result<()> {
    let mut held = view::<Positions>(parcel).positions;
    for position in positions {
        let part: Quantity = view(&position);
        let same = held
            .iter_mut()
            .find(|own| view::<Quantity>(own).id == part.id);
        match same {
            Some(own) => {
                let quantity = view::<Quantity>(own).quantity.saturating_add(part.quantity);
                merge(own, json!({ "quantity": quantity }))?;
            }
            None => held.push(position),
        }
    }
    merge(parcel, json!({ "positions": held }))
}
