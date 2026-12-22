//! What a withdrawal takes out of an order: goods that never leave the shop, goods that have to come back, and the part
//! of the price the buyer does not owe any more or gets back. The order document keeps every accepted withdrawal.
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

/// One accepted withdrawal of an order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Return {
    /// The consumer request that filed it.
    pub id: String,
    /// `expected` while goods are out, `received` once nothing has to come back any more.
    pub state: String,
    /// Whether it ends the whole contract, with everything that was left of it.
    pub whole: bool,
    pub positions: Vec<Quantity>,
    pub coming: Vec<Coming>,
    /// The part of its price the buyer had not paid and does not owe any more.
    pub credit_minor: i64,
    /// The part of its price that goes back to the buyer.
    pub refund_minor: i64,
}

impl Return {
    pub fn received(&self) -> bool {
        self.state == RECEIVED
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
#[serde(default)]
struct Promise {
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

/// What a reviewer accepts.
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    /// The consumer request.
    pub id: &'a str,
    /// The withdrawn pieces; without any the withdrawal covers everything that is left.
    pub positions: &'a [Quantity],
    /// Whether the goods that had left are back already.
    pub goods_received: bool,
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

fn listed(sums: BTreeMap<String, u64>) -> Vec<Quantity> {
    sums.into_iter()
        .filter(|(_, quantity)| *quantity > 0)
        .map(|(id, quantity)| Quantity { id, quantity })
        .collect()
}

/// The pieces of a parcel that were not withdrawn after it left.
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
/// they are withdrawn.
fn price_of(ordered: &Ordered, withdrawn: &[Quantity], earlier: &[Return]) -> Result<i64> {
    let before = sums(earlier.iter().flat_map(|entry| &entry.positions));
    let (net, scale) = (
        ordered.cart.price.tax_status == "net",
        ordered.money.currency.scale,
    );
    let mut value = 0_i128;
    for part in withdrawn {
        let line = ordered
            .cart
            .line_items
            .iter()
            .find(|line| line.article() == part.id && line.quantity > 0)
            .ok_or_else(|| bad("The order has no price for a withdrawn article"))?;
        let total = i128::from(paid_for(line, net, scale)?);
        let up_to =
            |pieces: u64| total * i128::from(pieces.min(line.quantity)) / i128::from(line.quantity);
        let known = before.get(&part.id).copied().unwrap_or(0);
        value += up_to(known.saturating_add(part.quantity)) - up_to(known);
    }
    i64::try_from(value).map_err(|_| bad("The withdrawn goods have no exact price"))
}

/// Whether every line of the order travels in its parcels, so that nothing is left once all of them are withdrawn.
fn only_parcels(ordered: &Ordered) -> bool {
    let shipped: BTreeSet<&str> = ordered
        .deliveries
        .iter()
        .flat_map(|parcel| &parcel.positions)
        .map(|position| position.id.as_str())
        .collect();
    ordered
        .cart
        .line_items
        .iter()
        .all(|line| shipped.contains(line.article()))
        && ordered.obligations.iter().all(is_shipped)
}

fn is_shipped(promise: &Promise) -> bool {
    matches!(promise.fulfilment.kind.as_str(), "" | "shipment")
}

/// The pieces the reviewer named, each of them an article of a parcel that was not withdrawn yet.
fn named(
    ordered: &Ordered,
    wanted: &[Quantity],
    available: &BTreeMap<String, u64>,
) -> Result<BTreeMap<String, u64>> {
    let mut chosen = BTreeMap::new();
    for part in wanted {
        if part.quantity == 0 || chosen.contains_key(&part.id) {
            return Err(bad("Name every withdrawn article once and with its pieces"));
        }
        if ordered
            .obligations
            .iter()
            .any(|promise| promise.subject.id == part.id && !is_shipped(promise))
        {
            return Err(conflict(
                "Only articles of a parcel can be withdrawn one by one. Withdraw the whole order instead",
            ));
        }
        if available.get(&part.id).copied().unwrap_or(0) < part.quantity {
            return Err(conflict(
                "The order does not have that many pieces of a withdrawn article left",
            ));
        }
        chosen.insert(part.id.clone(), part.quantity);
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

/// Takes a withdrawal out of the order document: parcels that did not leave stay, what left has to come back.
/// `None` when an earlier withdrawal took everything already.
pub fn take(order: &mut Value, wanted: Wanted<'_>) -> Result<Option<Taken>> {
    let ordered: Ordered = view(order);
    let earlier = returns(order);
    if earlier.iter().any(|entry| entry.whole) {
        return Ok(None);
    }
    let mut parcels: Vec<Value> = view::<Shipped>(order).deliveries;
    let goods: Vec<BTreeMap<String, u64>> = ordered
        .deliveries
        .iter()
        .enumerate()
        .map(|(index, parcel)| {
            if settled_parcel(&parcel.state) {
                BTreeMap::new()
            } else {
                still_out(parcel, index, &earlier)
            }
        })
        .collect();
    let mut available = BTreeMap::new();
    for (id, quantity) in goods.iter().flatten() {
        *available.entry(id.clone()).or_default() += quantity;
    }
    let chosen = if wanted.positions.is_empty() {
        available.clone()
    } else {
        named(&ordered, wanted.positions, &available)?
    };
    let whole =
        wanted.positions.is_empty() || chosen == drained(&available) && only_parcels(&ordered);
    let mut open = chosen.clone();
    let mut free = BTreeMap::new();
    let mut coming = Vec::new();
    for at_home in [true, false] {
        for (index, parcel) in goods.iter().enumerate() {
            let stored = &ordered.deliveries[index];
            if (stored.state == "open") != at_home {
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
                coming.extend(taken.into_iter().map(|(id, quantity)| Coming {
                    delivery_index: index,
                    id,
                    quantity,
                }));
            }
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
        coming,
        ..Return::default()
    };
    if !parcels.is_empty() {
        merge(order, json!({ "deliveries": parcels }))?;
    }
    store(order, &earlier, &entry)?;
    let entry = if wanted.goods_received && !entry.received() {
        receive(order, wanted.id)?
    } else {
        entry
    };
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

/// Records that the goods of a withdrawal are back. A parcel whose goods all came back is over.
pub fn receive(order: &mut Value, id: &str) -> Result<Return> {
    let mut entries = returns(order);
    let entry = entries
        .iter_mut()
        .find(|entry| entry.id == id)
        .filter(|entry| !entry.received())
        .ok_or_else(|| conflict("The order does not expect these goods back"))?;
    entry.state = RECEIVED.into();
    let entry = entry.clone();
    let back: Vec<Return> = entries.iter().filter(|e| e.received()).cloned().collect();
    let ordered: Ordered = view(order);
    if let Some(parcels) = field(order, "deliveries")?.as_array_mut() {
        for (index, parcel) in ordered.deliveries.iter().enumerate() {
            let touched = entry.coming.iter().any(|part| part.delivery_index == index);
            if touched
                && still_out(parcel, index, &back)
                    .values()
                    .all(|left| *left == 0)
                && let Some(stored) = parcels.get_mut(index)
            {
                merge(stored, json!({ "state": RETURNED }))?;
            }
        }
    }
    merge(order, json!({ "returns": entries }))?;
    Ok(entry)
}

/// The pieces of an order that never left the shop and were not withdrawn: what its cancellation frees.
/// `None` when no parcel ever left, so that everything the order holds is free.
pub fn at_home(order: &Value) -> Option<Vec<Quantity>> {
    let ordered: Ordered = view(order);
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

/// Whether the whole contract was withdrawn and nothing has to come back any more.
pub fn given_back(order: &Value) -> bool {
    let entries = returns(order);
    entries.iter().any(|entry| entry.whole) && entries.iter().all(Return::received)
}
