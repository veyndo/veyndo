//! What an order costs and when its steps are due, as its agreement states them: every cart line and the shipping with
//! their tax, the tax split of the shop's own calculation, and the dates the order promises.
use super::opening::Origin;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::{self, lenient};
use veyndo_core::{Result, bad};
use veyndo_kernel::obligation_dag::ObligationNode;
use veyndo_kernel::terms::{DueRule, PositionAmount, PositionPrice, TermsPosition, period_begin};
use veyndo_kernel::valuation::{TaxBasis, TaxBreakdown};
use veyndo_orders::domain::kernel_steps::{
    CAPTURE_PAYMENT, CONFIRM_DELIVERY, GRANT_ACCESS, HAND_OVER_RENTAL, LineKind, PROVIDE_CAPACITY,
    RETURN_RENTAL, SHIP_PARCEL, line_of,
};
use veyndo_orders::domain::obligations::Obligation;
use veyndo_pricing::decimal::Decimal;

/// The price of an order in minor units, and the tax inside or on top of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OrderPrice {
    pub positions: Vec<TermsPosition>,
    pub taxes: Vec<TaxBreakdown>,
    pub basis: TaxBasis,
    pub minor_digits: Option<u8>,
    total_minor: i64,
}

/// What the shop's own calculation charges for one line of a cart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LinePrice {
    /// Index of the cart line.
    pub line: usize,
    /// The price of one piece in minor units, in the basis the cart is stated in.
    pub unit_minor: i64,
    pub quantity: u32,
    pub tax_bps: u32,
    pub basis: TaxBasis,
}

/// The prices of the lines of an order document. A line whose tax is split over several rates has one entry for each.
pub(crate) fn line_prices(order: &Value, currency: &str) -> Result<Vec<LinePrice>> {
    let unreadable = || bad("The prices of this order cannot be read");
    let cart = order.get("cart").cloned().unwrap_or_default();
    let quote: Quote = serde_json::from_value(cart).map_err(|_| unreadable())?;
    let scale = quote
        .price
        .currency_scale
        .or_else(|| veyndo_pricing::types::currency::scale(currency))
        .ok_or_else(unreadable)?;
    let basis = quote.price.basis();
    let mut prices = Vec::new();
    for (line, item) in quote.line_items.iter().enumerate() {
        let shares = item.price.shares(scale).ok_or_else(unreadable)?;
        let quantity = u32::try_from(item.quantity.unwrap_or(1)).map_err(|_| unreadable())?;
        let unit = item.price.unit_price.and_then(|unit| minor(unit, scale));
        let single = shares.len() == 1;
        for share in shares {
            let (unit_minor, quantity) = match unit.filter(|_| single) {
                Some(unit) => (unit, quantity),
                None => (share.stated, 1),
            };
            prices.push(LinePrice {
                line,
                unit_minor,
                quantity,
                tax_bps: share.tax_bps,
                basis,
            });
        }
    }
    Ok(prices)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quote {
    line_items: Vec<Line>,
    price: Totals,
    #[serde(default, deserialize_with = "lenient")]
    shipping_costs: Option<Charge>,
}

#[derive(Deserialize)]
struct Line {
    #[serde(default, deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    quantity: Option<u64>,
    price: Charge,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Charge {
    #[serde(default, deserialize_with = "lenient")]
    unit_price: Option<Decimal>,
    total_price: Decimal,
    calculated_taxes: Vec<Tax>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct Tax {
    tax: Decimal,
    tax_rate: Decimal,
    price: Decimal,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    #[serde(deserialize_with = "lenient")]
    tax_status: Option<String>,
    #[serde(deserialize_with = "lenient")]
    currency_scale: Option<u8>,
    #[serde(deserialize_with = "lenient")]
    tax: Option<Decimal>,
}

impl Totals {
    fn basis(&self) -> TaxBasis {
        match self.tax_status.as_deref() {
            Some("net") => TaxBasis::Net,
            _ => TaxBasis::Gross,
        }
    }
}

/// The totals of an order whose lines cannot be read.
#[derive(Deserialize, Default)]
#[serde(default)]
struct TotalsOnly {
    #[serde(deserialize_with = "lenient")]
    price: Option<Totals>,
}

/// Share of a charge at one tax rate, in minor units.
struct Share {
    tax_bps: u32,
    /// In the basis the charge is stated in.
    stated: i64,
    tax: i64,
}

fn minor(amount: Decimal, scale: u8) -> Option<i64> {
    amount.ratio().rounded(scale).ok().map(|m| m.minor())
}

impl Charge {
    /// The charge by tax rate. Rounding differences of a mixed charge go to its last rate, so the shares add up to it.
    fn shares(&self, scale: u8) -> Option<Vec<Share>> {
        let total = minor(self.total_price, scale)?;
        let mut shares: Vec<Share> = Vec::new();
        for tax in &self.calculated_taxes {
            let tax_bps = u32::try_from(minor(tax.tax_rate, 2)?).ok()?;
            let (stated, amount) = (minor(tax.price, scale)?, minor(tax.tax, scale)?);
            match shares.iter_mut().find(|share| share.tax_bps == tax_bps) {
                Some(share) => {
                    share.stated = share.stated.checked_add(stated)?;
                    share.tax = share.tax.checked_add(amount)?;
                }
                None => shares.push(Share {
                    tax_bps,
                    stated,
                    tax: amount,
                }),
            }
        }
        if shares.is_empty() {
            shares.push(Share {
                tax_bps: 0,
                stated: total,
                tax: 0,
            });
        }
        let known = shares
            .iter()
            .try_fold(0_i64, |sum, share| sum.checked_add(share.stated))?;
        let last = shares.last_mut()?;
        last.stated = last.stated.checked_add(total.checked_sub(known)?)?;
        Some(shares)
    }
}

/// Collects positions with unique keys and the tax split they add up to.
struct Statement<'a> {
    currency: &'a str,
    scale: u8,
    basis: TaxBasis,
    keys: BTreeSet<String>,
    positions: Vec<TermsPosition>,
    taxes: BTreeMap<u32, (i64, i64)>,
}

impl Statement<'_> {
    fn unique(&mut self, key: &str) -> String {
        let mut unique = key.to_string();
        let mut number = 1;
        while !self.keys.insert(unique.clone()) {
            number += 1;
            unique = format!("{key}#{number}");
        }
        unique
    }

    /// State an amount that costs `total` including `tax`.
    fn add(&mut self, key: &str, tax_bps: u32, amount: PositionAmount) -> Option<()> {
        let (base, tax) = self.taxes.entry(tax_bps).or_default();
        *base = base.checked_add(amount.total_minor.checked_sub(amount.tax_minor)?)?;
        *tax = tax.checked_add(amount.tax_minor)?;
        let key = self.unique(key);
        self.positions.push(TermsPosition {
            key,
            tax_bps,
            price: PositionPrice::Amount(amount),
        });
        Some(())
    }

    /// State a charge. `basis` says whether its amounts include tax; a cart line follows the cart, shipping always includes it.
    fn charge(&mut self, key: &str, charge: &Charge, quantity: u64, basis: TaxBasis) -> Option<()> {
        let shares = charge.shares(self.scale)?;
        let mixed = shares.len() > 1;
        for share in shares {
            let total_minor = match basis {
                TaxBasis::Net => share.stated.checked_add(share.tax)?,
                TaxBasis::Gross => share.stated,
            };
            let own_basis = match self.basis {
                TaxBasis::Net => total_minor.checked_sub(share.tax)?,
                TaxBasis::Gross => total_minor,
            };
            let unit = charge.unit_price.and_then(|unit| minor(unit, self.scale));
            // One rate of a mixed charge has no price per piece.
            let (unit_minor, quantity) = match unit.filter(|_| !mixed) {
                Some(unit) => (unit, quantity.max(1)),
                None => (own_basis, 1),
            };
            let amount = PositionAmount {
                unit_minor,
                quantity,
                total_minor,
                tax_minor: share.tax,
            };
            if mixed {
                self.add(&format!("{key}:{}", share.tax_bps), share.tax_bps, amount)?;
            } else {
                self.add(key, share.tax_bps, amount)?;
            }
        }
        Some(())
    }

    fn total(&self) -> Option<i64> {
        self.positions
            .iter()
            .try_fold(0_i64, |sum, position| match &position.price {
                PositionPrice::Amount(amount) => sum.checked_add(amount.total_minor),
                PositionPrice::Tariff(_) => Some(sum),
            })
    }

    fn finish(self, total_minor: i64) -> Option<OrderPrice> {
        let taxes: Vec<TaxBreakdown> = self
            .taxes
            .into_iter()
            .map(|(tax_bps, (base_minor, tax_minor))| TaxBreakdown {
                tax_bps,
                base_minor,
                tax_minor,
                currency: self.currency.to_string(),
            })
            .collect();
        let tax = taxes
            .iter()
            .try_fold(0_i64, |sum, part| sum.checked_add(part.tax_minor))?;
        (0..=total_minor).contains(&tax).then_some(OrderPrice {
            positions: self.positions,
            taxes,
            basis: self.basis,
            minor_digits: Some(self.scale),
            total_minor,
        })
    }
}

impl OrderPrice {
    /// The price of an order document. `lines` are the order's own promises, whose ids name the first cart lines.
    pub fn of(order: &Value, lines: &[Obligation], currency: &str, total_minor: i64) -> Self {
        let total_minor = total_minor.max(0);
        let cart = order.get("cart").cloned().unwrap_or_default();
        Self::from_lines(&cart, lines, currency, total_minor)
            .unwrap_or_else(|| Self::from_total(&cart, currency, total_minor))
    }

    fn from_lines(
        cart: &Value,
        lines: &[Obligation],
        currency: &str,
        total_minor: i64,
    ) -> Option<Self> {
        let quote: Quote = serde_json::from_value(cart.clone()).ok()?;
        if quote.line_items.is_empty() {
            return None;
        }
        let basis = quote.price.basis();
        let mut statement = Statement {
            currency,
            scale: quote
                .price
                .currency_scale
                .or_else(|| veyndo_pricing::types::currency::scale(currency))?,
            basis,
            keys: BTreeSet::new(),
            positions: Vec::new(),
            taxes: BTreeMap::new(),
        };
        for (index, line) in quote.line_items.iter().enumerate() {
            let key = lines
                .get(index)
                .map(|promise| promise.line_id.clone())
                .or_else(|| line.id.clone())
                .filter(|key| !key.trim().is_empty())
                .unwrap_or_else(|| format!("line-{}", index + 1));
            statement.charge(&key, &line.price, line.quantity.unwrap_or(1), basis)?;
        }
        if let Some(shipping) = quote
            .shipping_costs
            .filter(|costs| !costs.total_price.is_zero())
        {
            statement.charge("shipping", &shipping, 1, TaxBasis::Gross)?;
        }
        // What the order costs beyond its lines is stated too, so the positions always add up to it.
        let difference = total_minor.checked_sub(statement.total()?)?;
        if difference != 0 {
            statement.add(
                "adjustment",
                0,
                PositionAmount {
                    unit_minor: difference,
                    quantity: 1,
                    total_minor: difference,
                    tax_minor: 0,
                },
            )?;
        }
        statement.finish(total_minor)
    }

    /// The price of an order that only says what it cost altogether.
    fn from_total(cart: &Value, currency: &str, total_minor: i64) -> Self {
        let totals = document::view::<TotalsOnly>(cart).price.unwrap_or_default();
        let minor_digits = totals
            .currency_scale
            .or_else(|| veyndo_pricing::types::currency::scale(currency));
        let tax_minor = minor_digits
            .and_then(|scale| minor(totals.tax?, scale))
            .filter(|tax| (0..=total_minor).contains(tax))
            .unwrap_or_default();
        Self {
            positions: vec![TermsPosition {
                key: "order".into(),
                tax_bps: 0,
                price: PositionPrice::Amount(PositionAmount {
                    unit_minor: total_minor,
                    quantity: 1,
                    total_minor,
                    tax_minor,
                }),
            }],
            taxes: vec![TaxBreakdown {
                tax_bps: 0,
                base_minor: total_minor - tax_minor,
                tax_minor,
                currency: currency.to_string(),
            }],
            basis: TaxBasis::Gross,
            minor_digits,
            total_minor,
        }
    }

    /// The amount the price rule gets: with or without tax, as the basis says.
    pub fn stated_minor(&self) -> i64 {
        match self.basis {
            TaxBasis::Gross => self.total_minor,
            TaxBasis::Net => {
                self.total_minor - self.taxes.iter().map(|tax| tax.tax_minor).sum::<i64>()
            }
        }
    }

    /// The highest rate of the order. A tariff without a line of its own is taxed like this.
    pub fn highest_rate(&self) -> u32 {
        self.taxes.iter().map(|tax| tax.tax_bps).max().unwrap_or(0)
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Deliveries {
    #[serde(deserialize_with = "lenient")]
    deliveries: Option<Vec<Delivery>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Delivery {
    #[serde(deserialize_with = "lenient")]
    delivery_date: Option<Window>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Window {
    latest: String,
}

/// From the first second of a day to the last one.
const TO_LAST_SECOND: i64 = 86_399;

/// The day whose last second this is; nothing for any other moment.
pub(crate) fn promised_day(at: i64) -> Option<String> {
    let day = chrono::DateTime::from_timestamp(at, 0)?;
    (at.rem_euclid(86_400) == TO_LAST_SECOND).then(|| day.format("%Y-%m-%d").to_string())
}

/// The last second of the day an order promises its goods by.
fn promised_delivery(order: &Value) -> Option<i64> {
    document::view::<Deliveries>(order)
        .deliveries?
        .into_iter()
        .filter_map(|delivery| period_begin(&delivery.delivery_date?.latest))
        .map(|day| day + TO_LAST_SECOND)
        .max()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PaidCart {
    #[serde(deserialize_with = "lenient")]
    cart: Paid,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Paid {
    #[serde(deserialize_with = "lenient")]
    payment_terms: Option<PaymentTerms>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PaymentTerms {
    due_date: String,
}

/// The last second of the day an order is to be paid by, when it was placed on a payment term.
fn payment_term(order: &Value) -> Option<i64> {
    let terms = document::view::<PaidCart>(order).cart.payment_terms?;
    period_begin(&terms.due_date).map(|day| day + TO_LAST_SECOND)
}

/// When the obligations of an order are due: the price by its payment term, else with the order, goods by the promised day, and what a line grants,
/// lends or reserves by the bounds of its window. A step without such a date has no due rule.
pub(super) fn due_rules(
    order: &Value,
    lines: &[Obligation],
    nodes: &[ObligationNode],
    origin: Origin,
) -> BTreeMap<String, DueRule> {
    if origin == Origin::History {
        return BTreeMap::new();
    }
    let delivery = promised_delivery(order).map(DueRule::At);
    let with_order = (origin == Origin::Checkout).then_some(DueRule::AfterSecs(0));
    let payment = payment_term(order).map(DueRule::At).or(with_order);
    let mut counts: BTreeMap<LineKind, usize> = BTreeMap::new();
    // The window of each named line, such as `rental_1`, and of each line a composition binds as one obligation.
    let mut windows = BTreeMap::new();
    for line in lines {
        let kind = LineKind::of_fulfilment(&line.fulfilment);
        let count = counts.entry(kind).or_default();
        *count += 1;
        if let Some(term) = line.term {
            let bounds = (
                DueRule::At(term.start_epoch_secs),
                DueRule::At(term.end_epoch_secs),
            );
            windows.insert(kind.line_name(*count), bounds);
            windows.insert(line.line_id.clone(), bounds);
        }
    }
    let due = |node: &ObligationNode| {
        let window = line_of(node)
            .and_then(|line| windows.get(line))
            .or_else(|| windows.get(&node.node_key))
            .copied();
        match node.type_uri.as_str() {
            CAPTURE_PAYMENT => payment,
            SHIP_PARCEL | CONFIRM_DELIVERY => delivery,
            GRANT_ACCESS | HAND_OVER_RENTAL => window.map(|(start, _)| start),
            PROVIDE_CAPACITY | RETURN_RENTAL => window.map(|(_, end)| end),
            composed if composed == LineKind::Delivery.composed_type() => delivery,
            composed if composed == LineKind::Access.composed_type() => {
                window.map(|(start, _)| start)
            }
            composed
                if composed == LineKind::Rental.composed_type()
                    || composed == LineKind::Capacity.composed_type() =>
            {
                window.map(|(_, end)| end)
            }
            _ => None,
        }
    };
    nodes
        .iter()
        .filter_map(|node| Some((node.node_key.clone(), due(node)?)))
        .collect()
}

#[cfg(test)]
#[path = "price_tests.rs"]
mod tests;
