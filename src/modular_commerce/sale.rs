//! What the shop sells: the version of an offer that is on sale, and whether a cart line states exactly that.
//!
//! A line names an offer and its version. What it promises, how it is charged, which product prices it, the resource, the
//! time and the length of an access right come from the published version. A line that says anything else is refused with a
//! sentence the buyer can act on; `frontend/src/shared/i18n/offer-errors-i18n.ts` holds its translations.
use super::access_window;
use super::by_offer;
use super::offer_texts::TRANSLATIONS;
use super::relations;
use super::sold::{self, Sales};
use super::{
    BusinessModelRef, build_custom_profile_version, internal, load_builtin_profile, map_kernel_err,
    shop_settings,
};
use crate::ports::orders_kernel::price::LinePrice;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_checkout::domain::cart_quote::UsageRule;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, Result, State, bad, conflict, economic_time};
use veyndo_host::model_relations::{Composition, OpenParts};
use veyndo_host::profile::CommitmentSpec;
use veyndo_inventory::store::allocations::{AllocationRow, held_units};
use veyndo_kernel::binding::{ModelLock, OfferVersion};
use veyndo_kernel::eis::PRICE_KEYS;
use veyndo_kernel::store::PgKernelStore;
use veyndo_kernel::terms::UsageTariff;
use veyndo_kernel::valuation::TaxBasis;
use veyndo_orders::store::commerce_models::{StoredModelDefinition, list_model_definitions};
use veyndo_pricing::domain::cart::Item;
use veyndo_pricing::domain::offer::{
    ChargeKind, ChargeTiming, CommitmentKind, OfferLineRef, SubjectRef,
};
use veyndo_shop::store::settings;

const UNKNOWN: &str = "This shop does not sell this offer";
const WITHDRAWN: &str = "This offer is no longer sold; take it out of the cart";
const CHANGED: &str =
    "This offer has changed since it was put in the cart; take it out and add it again";
const UNPRICED: &str =
    "This offer cannot be bought yet because the shop has not priced all of its parts";
const DIFFERS: &str =
    "This item differs from the published offer; take it out of the cart and add the offer again";
const PRODUCT: &str = "The product of this item does not belong to the published offer; take it out of the cart and add the offer again";
const NO_TIME: &str = "This offer needs a time; choose one before adding it to the cart";
const RESERVE: &str = "Reserve the time of this offer before ordering it";
const TIME: &str = "The time of this offer differs from the reserved one; reserve the time again";
const RESERVED: &str = "The time is reserved for the quantity in the cart; take the offer out and reserve the time for another quantity";
const SET_TIME: &str = "The shop sets how long this part of the offer runs; take the offer out of the cart and add it again";
const WHOLE: &str = "This offer is sold as a whole; add all of its parts in the same quantity";
const ONE_OF: &str = "Choose one of the parts; the cart holds two of them";
const CHOOSE: &str = "Choose one of the parts before ordering";
const LATER: &str = "This part is added later by itself; take it out of the cart";
const ALONE: &str = "This offer is ordered on its own; order the other items separately";
const RENEWS: &str = "This offer cannot be bought because one of its parts renews by subscription and the others cannot renew with it";
const CURRENCY: &str = "This offer is not sold in the currency of the cart";
const PRICE: &str = "The price in the cart differs from the published price of this offer";

/// Refuse an overall price for an offer whose buyer chooses between parts: they can cost different amounts.
pub(super) fn admit_overall_price(
    open: &OpenParts,
    parameters: &BTreeMap<String, Value>,
) -> Result<()> {
    if !open.choices.is_empty() && overall_price(parameters).is_some() {
        return Err(bad(
            "An offer with a choice has no overall price; price each part",
        ));
    }
    Ok(())
}

fn overall_price(parameters: &BTreeMap<String, Value>) -> Option<i64> {
    PRICE_KEYS
        .into_iter()
        .find_map(|name| parameters.get(name).and_then(Value::as_i64))
        .filter(|amount| *amount > 0)
}

/// What a line promises, as a cart line states it.
pub(super) fn promised(line: &CommitmentSpec) -> CommitmentKind {
    match line.commitment.as_str() {
        "deliver" => CommitmentKind::Deliver,
        "grant_access" => CommitmentKind::GrantAccess,
        "reserve_window" => CommitmentKind::ReserveWindow,
        "loan_and_return" => CommitmentKind::LoanAndReturn,
        "meter_usage" => CommitmentKind::ProcessUsage,
        code => CommitmentKind::Custom { code: code.into() },
    }
}

/// What becomes of access when the shop pays back the whole price and the order goes on.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AfterFullRefund {
    #[default]
    Stays,
    Ends,
}

/// How long access runs, how often it can be used and whether it outlives its money, as the parameter `accessTerms` states
/// it by line.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AccessTerms {
    pub days: Option<u32>,
    pub max_uses: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_full_refund: Option<AfterFullRefund>,
}

impl AccessTerms {
    /// The terms with everything said that the offer leaves to the rule.
    pub(super) fn spelled_out(self) -> Self {
        Self {
            after_full_refund: Some(self.after_full_refund.unwrap_or_default()),
            ..self
        }
    }

    fn for_units(self, units: u32) -> Self {
        Self {
            max_uses: self.max_uses.map(|uses| uses.saturating_mul(units)),
            ..self
        }
    }

    /// The start, the end and the uses of a right that starts at `from`.
    pub(crate) fn span(self, from: i64) -> (Option<i64>, Option<i64>, Option<i64>) {
        let until = self.days.map(|days| from + i64::from(days) * 86_400);
        (until.map(|_| from), until, self.max_uses.map(i64::from))
    }
}

/// One version of an offer, on sale now.
#[derive(Clone, Debug)]
pub(super) struct OnSale {
    /// The kernel's name of the offer.
    pub id: String,
    pub version: i32,
    pub model_id: String,
    /// The lock of a composition: an order of it follows this lock and its lines are bought together.
    pub composition: Option<ModelLock>,
    pub lines: Vec<CommitmentSpec>,
    /// What a composition leaves to the buyer and to later facts.
    pub open: OpenParts,
    /// The lines of a composition that use one booking together.
    same_booking: Vec<Vec<String>>,
    /// What a composition says about its parts.
    says: Composition,
    parameters: BTreeMap<String, Value>,
}

fn unknown() -> Error {
    conflict(UNKNOWN)
}

/// The name an offer has in the kernel. A line may leave out the prefix.
pub(super) fn offer_id(stated: &str) -> String {
    format!("offer:{}", stated.strip_prefix("offer:").unwrap_or(stated))
}

/// What usage of a line costs.
fn published_tariff(line: &CommitmentSpec) -> Option<UsageTariff> {
    serde_json::from_value(line.tariff.clone()?).ok()
}

/// The names under which an offer states prices and terms.
const TERMS: [&str; 11] = [
    "priceMinor",
    "unitMinor",
    "basePriceMinor",
    "taxBps",
    "taxRateBps",
    "taxBasis",
    "currency",
    "priceProducts",
    "accessTerms",
    "resourceKey",
    "metering",
];

/// Refuse a published parameter that spells a price or a term in a way nobody reads, such as `unit_minor`, and access terms
/// that are none.
pub(super) fn admit_parameters<'a>(
    parameters: impl IntoIterator<Item = (&'a String, &'a Value)>,
) -> Result<()> {
    let plain = |name: &str| {
        name.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    for (name, value) in parameters {
        // A parameter of a part carries the name of that part in front.
        let own = name.rsplit("::").next().unwrap_or(name);
        let read = plain(own);
        if own == TRANSLATIONS {
            return Err(bad(
                "The name and the description belong to the offer, not to its model; state them as translations when you publish or revise it",
            ));
        }
        if let Some(known) = TERMS
            .iter()
            .find(|term| plain(term) == read && **term != own)
        {
            return Err(bad(format!("Unknown parameter '{own}'; write '{known}'")));
        }
        if own.contains(['_', '-']) && (read.ends_with("minor") || read.ends_with("bps")) {
            return Err(bad(format!(
                "Unknown price parameter '{own}'; amounts are written like 'unitMinor'"
            )));
        }
        if own == "accessTerms" {
            serde_json::from_value::<BTreeMap<String, AccessTerms>>(value.clone())
                .map_err(|e| bad(format!("accessTerms: {e}")))?;
        }
    }
    Ok(())
}

impl OnSale {
    /// What the shop published under this version, or nothing when the offer is a record behind an agreement.
    fn of(
        defs: &[StoredModelDefinition],
        offer: OfferVersion,
        lock: ModelLock,
    ) -> Result<Option<Self>> {
        let (lines, composition) = if lock.is_composition() {
            // The agreement of a composition can have steps beside its lines.
            let lines = lock.definition.parameters.get("commitments").cloned();
            let lines = serde_json::from_value(lines.unwrap_or_default()).map_err(internal)?;
            (lines, Some(lock.clone()))
        } else if offer.id == offer_id(&lock.model_id) {
            let exact = format!("={}", lock.version);
            let lines = build_custom_profile_version(defs, &lock.model_id, &exact)?
                .map(|profile| profile.commitments)
                .unwrap_or_default();
            (lines, None)
        } else {
            return Ok(None);
        };
        if lines.is_empty() {
            return Ok(None);
        }
        let (open, same_booking, says) = if composition.is_some() {
            relations::sold_with(&lock.definition.parameters, &lines)?
        } else {
            Default::default()
        };
        let mut parameters = lock.definition.parameters;
        parameters.extend(offer.parameters);
        Ok(Some(Self {
            id: offer.id,
            version: offer.offer_version,
            model_id: lock.model_id,
            composition,
            lines,
            open,
            same_booking,
            says,
            parameters,
        }))
    }

    /// The first version of a model that has no version in the kernel: a definition of an earlier release or a built-in one.
    pub(super) fn implied(
        defs: &[StoredModelDefinition],
        active: &[BusinessModelRef],
        id: String,
    ) -> Result<Option<Self>> {
        let model = id.strip_prefix("offer:").unwrap_or(&id);
        let profile = match Sales::new(active, &[]).profile(defs, model)? {
            Some(profile) => profile,
            None => match load_builtin_profile(model) {
                Ok(profile) => profile,
                Err(_) => return Ok(None),
            },
        };
        if profile.commitments.is_empty() || profile.parameters.contains_key("composedOf") {
            return Ok(None);
        }
        Ok(Some(Self {
            model_id: profile.id,
            id,
            version: 1,
            composition: None,
            lines: profile.commitments,
            open: OpenParts::default(),
            same_booking: Vec::new(),
            says: Composition::default(),
            parameters: profile.parameters,
        }))
    }

    /// The offer a listed model stands for, as the storefront reads it; nothing for a model without an offer or a line.
    pub(super) fn listed(model: &Value) -> Result<Option<Self>> {
        #[derive(Deserialize)]
        struct Named {
            id: String,
            version: i32,
        }
        #[derive(Deserialize)]
        struct Listed {
            id: String,
            offer: Option<Named>,
            commitments: Vec<CommitmentSpec>,
            #[serde(default)]
            parameters: BTreeMap<String, Value>,
        }
        let listed = Listed::deserialize(model).map_err(internal)?;
        let Some(offer) = listed.offer.filter(|_| !listed.commitments.is_empty()) else {
            return Ok(None);
        };
        let (open, same_booking, says) = if listed.parameters.contains_key(relations::PARTS) {
            relations::sold_with(&listed.parameters, &listed.commitments)?
        } else {
            Default::default()
        };
        Ok(Some(Self {
            id: offer.id,
            version: offer.version,
            model_id: listed.id,
            composition: None,
            lines: listed.commitments,
            open,
            same_booking,
            says,
            parameters: listed.parameters,
        }))
    }

    /// Whether the offer sells parts of several models. One read from a listed model has no lock and says so in its parameters.
    fn is_composition(&self) -> bool {
        self.composition.is_some() || self.parameters.contains_key(relations::PARTS)
    }

    /// Whether the offer states the times it is sold for, so that nobody has to choose one of a place.
    pub(super) fn states_times(&self) -> bool {
        let stated = self.parameters.get("slots").and_then(Value::as_array);
        stated.is_some_and(|times| !times.is_empty())
    }

    /// What the offer states beside its lines, the texts included.
    pub(super) fn parameters(&self) -> &BTreeMap<String, Value> {
        &self.parameters
    }

    /// What a composition says about its parts.
    pub(super) fn says(&self) -> &Composition {
        &self.says
    }

    fn text(&self, name: &str) -> Option<&str> {
        self.parameters.get(name).and_then(Value::as_str)
    }

    pub(super) fn currency(&self) -> Option<&str> {
        self.text("currency")
    }

    /// The line a cart line stands for. A line booked for a time carries the name of that time behind its own.
    fn line(&self, stated: &str) -> Option<(&CommitmentSpec, String)> {
        self.lines
            .iter()
            .filter_map(|line| {
                let rest = stated.strip_prefix(line.line_id.as_str())?;
                (rest.is_empty() || (self.composition.is_none() && rest.starts_with('-')))
                    .then(|| (line, rest.to_string()))
            })
            .max_by_key(|(line, _)| line.line_id.len())
    }

    /// Whether a fact after the purchase adds this line, so that nobody orders it.
    pub(super) fn comes_later(&self, line: &str) -> bool {
        (self.open.later.iter()).any(|part| relations::is_in(line, part))
    }

    /// Refuse lines that are not one whole purchase of the offer: every part that is no choice, and one part of each choice.
    fn admits_parts(&self, lines: &BTreeSet<&str>) -> Result<()> {
        self.admits_choice(lines)?;
        let taken = |part: &String| lines.iter().any(|line| relations::is_in(line, part));
        if !self
            .open
            .choices
            .iter()
            .all(|group| group.iter().any(taken))
        {
            return Err(conflict(CHOOSE));
        }
        let missing = (self.lines.iter().map(|line| line.line_id.as_str()))
            .any(|line| !lines.contains(line) && !self.left_out(line, lines));
        if missing {
            return Err(conflict(WHOLE));
        }
        Ok(())
    }

    /// Whether a purchase of `lines` goes without this line: it comes later, or it belongs to an alternative not taken.
    fn left_out(&self, line: &str, lines: &BTreeSet<&str>) -> bool {
        let taken = |part: &String| lines.iter().any(|line| relations::is_in(line, part));
        self.comes_later(line)
            || (self.open.choices.iter().flatten())
                .any(|part| relations::is_in(line, part) && !taken(part))
    }

    /// The lines of another purchase by a buyer who once took `before`: everything everybody takes and, of each choice, the
    /// part they chose. Nothing when `before` leaves a choice open or names two parts of one.
    pub(super) fn taken_again(&self, before: &BTreeSet<&str>) -> Option<Vec<&CommitmentSpec>> {
        let lines: Vec<_> = (self.lines.iter())
            .filter(|line| !self.left_out(&line.line_id, before))
            .collect();
        let named = lines.iter().map(|line| line.line_id.as_str()).collect();
        self.admits_parts(&named).ok().map(|()| lines)
    }

    /// Refuse lines of two parts that exclude each other.
    fn admits_choice(&self, lines: &BTreeSet<&str>) -> Result<()> {
        let taken = |part: &&String| lines.iter().any(|line| relations::is_in(line, part));
        let twice = |group: &Vec<String>| group.iter().filter(taken).count() > 1;
        if self.open.choices.iter().any(twice) {
            return Err(conflict(ONE_OF));
        }
        Ok(())
    }

    /// Whether two lines use one booking together.
    fn one_booking(&self, a: &str, b: &str) -> bool {
        let holds = |group: &Vec<String>, line: &str| group.iter().any(|one| one == line);
        (self.same_booking.iter()).any(|group| holds(group, a) && holds(group, b))
    }

    /// The pool a line books.
    pub(super) fn resource<'a>(&'a self, line: &'a CommitmentSpec) -> &'a str {
        line.resource_key
            .as_deref()
            .or_else(|| self.text("resourceKey"))
            .unwrap_or(&self.model_id)
    }

    /// The product whose price a line is sold for: the one the offer binds, else the one its resource is sold as. A
    /// composition binds the product of everything but goods.
    pub(super) fn price_product(&self, line: &CommitmentSpec) -> Option<String> {
        let bound = self
            .parameters
            .get("priceProducts")
            .and_then(|products| products.get(&line.line_id))
            .and_then(Value::as_str)
            .map(str::to_string);
        if bound.is_some() {
            return bound;
        }
        match line.resource_type.as_str() {
            "catalog_product" => line.resource_key.clone(),
            _ if self.is_composition() => None,
            _ => Some(self.own_subject(line).2),
        }
    }

    /// What usage of a line costs, as the buyer reads it on the offer; nothing for a line without a tariff.
    pub(super) fn usage_rule(&self, stated: &str) -> Option<UsageRule> {
        let (line, _) = self.line(stated)?;
        let tariff = published_tariff(line)?;
        let period = line.period.clone();
        Some(UsageRule { tariff, period })
    }

    /// The unit a usage line counts and how much of it is included.
    fn usage(&self, line: &CommitmentSpec) -> (String, u64) {
        if let Some((unit, included)) =
            published_tariff(line).and_then(|tariff| Some((tariff.unit?, tariff.included_units)))
        {
            return (unit, included);
        }
        let stated = self.parameters.get("metering");
        let unit = stated.and_then(|m| m.get("unit")).and_then(Value::as_str);
        let included = stated
            .and_then(|m| m.get("included"))
            .and_then(Value::as_u64);
        match (unit.filter(|unit| !unit.is_empty()), included) {
            (Some(unit), Some(included)) => (unit.to_string(), included),
            _ => (
                line.resource_key.clone().unwrap_or_else(|| "unit".into()),
                0,
            ),
        }
    }

    pub(super) fn access(&self, line: &CommitmentSpec) -> Result<AccessTerms> {
        self.parameters
            .get("accessTerms")
            .and_then(|terms| terms.get(&line.line_id))
            .map_or_else(
                || Ok(AccessTerms::default()),
                |terms| {
                    serde_json::from_value(terms.clone())
                        .map_err(|e| bad(format!("accessTerms of '{}': {e}", line.line_id)))
                },
            )
    }

    /// New terms for a line. What they leave open about a full refund stays as this version says.
    pub(super) fn restated(&self, line_id: &str, terms: AccessTerms) -> Result<AccessTerms> {
        let before = match self.lines.iter().find(|line| line.line_id == line_id) {
            Some(line) => self.access(line)?.after_full_refund,
            None => None,
        };
        Ok(AccessTerms {
            after_full_refund: terms.after_full_refund.or(before),
            ..terms
        })
    }

    /// How a line is charged; nothing for a charge no cart line can state.
    pub(super) fn charge(&self, line: &CommitmentSpec) -> Option<ChargeKind> {
        let timing = || match line.timing.as_deref() {
            Some("advance") => Some(ChargeTiming::Advance),
            Some("arrears") => Some(ChargeTiming::Arrears),
            _ => None,
        };
        Some(match line.charge.as_str() {
            "once" => ChargeKind::Once,
            "milestone" => ChargeKind::Milestone {
                schedule: "acceptance".into(),
            },
            "recurring" => ChargeKind::Recurring {
                period: line.period.clone()?,
                timing: timing()?,
            },
            "usage" => {
                let (unit, included) = self.usage(line);
                ChargeKind::Metered {
                    unit,
                    included,
                    timing: timing()?,
                }
            }
            _ => return None,
        })
    }

    /// Source, kind and ID of what a line other than goods is about.
    pub(super) fn own_subject(
        &self,
        line: &CommitmentSpec,
    ) -> (&'static str, &'static str, String) {
        let key = |fallback: String| line.resource_key.clone().unwrap_or(fallback);
        match line.resource_type.as_str() {
            "capacity_window" => ("inventory", "window", self.resource(line).to_string()),
            "entitlement" => {
                let own = format!("ent-{}-{}", self.model_id, line.line_id);
                ("orders", "entitlement", key(own))
            }
            "meter" => ("orders", "meter", key(format!("meter-{}", self.model_id))),
            "service_milestone" => ("orders", "service_milestone", key(line.line_id.clone())),
            "agreement" => ("orders", "agreement", key(format!("agr-{}", self.model_id))),
            _ => ("orders", "item", key(line.line_id.clone())),
        }
    }

    /// What a line is about. A window can also be named by the reservation the cart holds.
    fn subject(
        &self,
        tenant: &str,
        line: &CommitmentSpec,
        item: &Item,
        stated: &str,
    ) -> SubjectRef {
        let (source, resource_type, id) = match line.resource_type.as_str() {
            "catalog_product" => ("catalog", "product", item.id.clone()),
            "capacity_window" if stated.starts_with("alloc:") => {
                ("inventory", "window", stated.to_string())
            }
            _ => self.own_subject(line),
        };
        SubjectRef {
            tenant: tenant.into(),
            source: source.into(),
            resource_type: resource_type.into(),
            id,
            version: "1".into(),
        }
    }

    /// Refuse a cart line that says something else than the published line. `number` is the product number of its product.
    fn admits(
        &self,
        tenant: &str,
        line: &CommitmentSpec,
        item: &Item,
        stated: &OfferLineRef,
        number: Option<&str>,
    ) -> Result<()> {
        let catalog = line.resource_type == "catalog_product";
        match self.price_product(line) {
            Some(product) if product == item.id || Some(product.as_str()) == number => {}
            Some(_) => return Err(conflict(PRODUCT)),
            // Only a line of goods without a product of its own leaves the choice to the buyer.
            None if catalog => {}
            None => return Err(conflict(UNPRICED)),
        }
        if stated.commitment != promised(line)
            || self.charge(line).as_ref() != Some(&stated.charge)
            || stated.subject != self.subject(tenant, line, item, &stated.subject.id)
        {
            return Err(conflict(DIFFERS));
        }
        match (books_time(line), stated.term.is_some()) {
            (true, false) => Err(conflict(NO_TIME)),
            (false, true) => Err(conflict(SET_TIME)),
            _ => Ok(()),
        }
    }

    /// The price of one unit the offer states itself, beside the price products of its lines.
    pub(super) fn stated_price(&self) -> Option<i64> {
        overall_price(&self.parameters)
    }

    pub(super) fn stated_tax(&self) -> Option<u32> {
        ["taxBps", "taxRateBps"]
            .into_iter()
            .find_map(|name| self.parameters.get(name).and_then(Value::as_u64))
            .and_then(|bps| u32::try_from(bps).ok())
    }

    /// Refuse a price the shop's own calculation found for `units` of the offer when the offer states another one.
    fn admits_price(&self, currency: &str, units: i64, parts: &[&LinePrice]) -> Result<()> {
        if self
            .currency()
            .is_some_and(|stated| !stated.eq_ignore_ascii_case(currency))
        {
            return Err(conflict(CURRENCY));
        }
        let tax = self.stated_tax();
        if tax.is_some_and(|bps| parts.iter().any(|part| part.tax_bps != bps)) {
            return Err(conflict(PRICE));
        }
        let Some(unit) = self.stated_price() else {
            return Ok(());
        };
        let gross = self.text("taxBasis") == Some("gross");
        let rate = i64::from(tax.unwrap_or_default());
        let expected = match parts.first().map(|part| part.basis) {
            None => return Err(conflict(PRICE)),
            Some(TaxBasis::Gross) if !gross => (unit * (10_000 + rate) + 5_000) / 10_000,
            Some(TaxBasis::Net) if gross => (unit * 10_000 + (10_000 + rate) / 2) / (10_000 + rate),
            Some(_) => unit,
        };
        let priced = parts.iter().try_fold(0_i64, |sum, part| {
            sum.checked_add(part.unit_minor.checked_mul(i64::from(part.quantity))?)
        });
        if priced.is_some() && priced == expected.checked_mul(units) {
            Ok(())
        } else {
            Err(conflict(PRICE))
        }
    }
}

/// Whether a line is sold for a time the buyer chooses.
pub(super) fn books_time(line: &CommitmentSpec) -> bool {
    line.requires_slot
        || matches!(
            line.commitment.as_str(),
            "reserve_window" | "loan_and_return"
        )
}

/// The version on sale that sells exactly this model version; nothing when a newer one is sold or it was never put on sale.
/// A withdrawn offer is refused, so that nobody agrees on it by hand either.
pub(super) async fn sold_as(
    conn: &mut PgConnection,
    tenant: &str,
    lock: &ModelLock,
) -> Result<Option<OfferVersion>> {
    let name = if lock.is_composition() {
        &lock.id
    } else {
        &lock.model_id
    };
    let versions = PgKernelStore::offer_versions_in_conn(conn, tenant, &offer_id(name))
        .await
        .map_err(map_kernel_err)?;
    let withdrawn = !versions.is_empty() && versions.iter().all(|offer| !offer.active);
    if withdrawn {
        return Err(conflict(
            "This offer is withdrawn; put it on sale again before agreeing on it",
        ));
    }
    Ok(versions
        .into_iter()
        .find(|offer| offer.active && offer.model_lock_id == lock.id))
}

/// The version of an offer that is on sale; none when the shop has no such offer, a refusal when it withdrew it or its
/// settings sell another version of the model.
pub(super) async fn on_sale(
    conn: &mut PgConnection,
    tenant: &str,
    (defs, active): (&[StoredModelDefinition], &[BusinessModelRef]),
    stated: &str,
) -> Result<Option<OnSale>> {
    let id = offer_id(stated);
    let versions = PgKernelStore::offer_versions_in_conn(&mut *conn, tenant, &id)
        .await
        .map_err(map_kernel_err)?;
    if versions.is_empty() {
        return OnSale::implied(defs, active, id);
    }
    let Some(offer) = versions.into_iter().find(|offer| offer.active) else {
        return Err(conflict(WITHDRAWN));
    };
    let lock = lock_of(conn, tenant, &offer).await?;
    if !sold::sells(active, &lock.model_id, &lock.version) {
        return Err(conflict(CHANGED));
    }
    OnSale::of(defs, offer, lock)
}

async fn lock_of(conn: &mut PgConnection, tenant: &str, offer: &OfferVersion) -> Result<ModelLock> {
    PgKernelStore::get_model_lock_in_conn(conn, tenant, &offer.model_lock_id)
        .await
        .map_err(map_kernel_err)
}

/// What one version of an offer sells.
pub(super) async fn of_version(
    conn: &mut PgConnection,
    tenant: &str,
    defs: &[StoredModelDefinition],
    offer: OfferVersion,
) -> Result<Option<OnSale>> {
    let lock = lock_of(conn, tenant, &offer).await?;
    OnSale::of(defs, offer, lock)
}

/// One cart line with the published line it buys.
#[derive(Debug)]
struct Part {
    /// Index of the cart line, which is also the index of its price.
    index: usize,
    /// The line of the order.
    line_id: String,
    quantity: u32,
    /// The offer in `Sold::offers`.
    offer: usize,
    spec: CommitmentSpec,
    /// The time a booked line was chosen for; lines of one purchase of the offer share it.
    slot: String,
}

/// What a cart buys from published offers.
#[derive(Debug, Default)]
pub(super) struct Sold {
    offers: Vec<OnSale>,
    parts: Vec<Part>,
}

/// The products among the named ones, by ID or number, that a subscription charges again every period.
pub(super) async fn renewing(
    conn: &mut PgConnection,
    tenant: &str,
    products: &[String],
) -> Result<BTreeSet<String>> {
    if products.is_empty() {
        return Ok(BTreeSet::new());
    }
    let known = veyndo_catalog::store::references::known_ids(&mut *conn, tenant, products).await?;
    let ids: Vec<String> = known.values().cloned().collect();
    let plans = veyndo_payments::store::subscriptions::plans_of(conn, tenant, &ids).await?;
    Ok(known
        .into_iter()
        .filter(|(_, id)| plans.iter().any(|plan| plan.product_id == *id))
        .map(|(name, _)| name)
        .collect())
}

/// Read what the lines of an order buy. The settings stay locked, so a release waits for the order or the order sees what the
/// release put on sale.
pub(super) async fn order(conn: &mut PgConnection, tenant: &str, items: &[Item]) -> Result<Sold> {
    let settings = settings::shared(&mut *conn, tenant).await?;
    let active = &settings.active_business_models;
    let sold = if items.iter().all(|item| item.offer.is_none()) {
        Sold::default()
    } else {
        read(&mut *conn, tenant, active, items).await?
    };
    by_offer::admit(conn, tenant, active, &sold.articles(items)).await?;
    Ok(sold)
}

/// Read what the lines of a cart buy and refuse every line that differs from its published offer.
async fn read(
    conn: &mut PgConnection,
    tenant: &str,
    active: &[BusinessModelRef],
    items: &[Item],
) -> Result<Sold> {
    let mut sold = Sold::default();
    let defs = list_model_definitions(&mut *conn, tenant).await?;
    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let numbers = veyndo_catalog::store::references::numbers(&mut *conn, tenant, &ids).await?;
    let mut held: Vec<(&str, usize, String)> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let Some(stated) = &item.offer else { continue };
        let id = offer_id(&stated.offer_id);
        let offer = match sold.offers.iter().position(|offer| offer.id == id) {
            Some(known) => known,
            None => {
                let found = on_sale(&mut *conn, tenant, (&defs, active), &id).await?;
                sold.offers.push(found.ok_or_else(unknown)?);
                sold.offers.len() - 1
            }
        };
        let published = &sold.offers[offer];
        if i64::from(stated.offer_version) != i64::from(published.version) {
            return Err(conflict(CHANGED));
        }
        let (line, slot) = published
            .line(&stated.line_id)
            .ok_or_else(|| conflict(DIFFERS))?;
        if published.comes_later(&line.line_id) {
            return Err(conflict(LATER));
        }
        let number = numbers.get(&item.id).map(String::as_str);
        published.admits(tenant, line, item, stated, number)?;
        stated.validate().map_err(|e| bad(e.to_string()))?;
        if stated.subject.id.starts_with("alloc:") {
            let window = stated.subject.id.as_str();
            for (known, of, other) in &held {
                let one = *of == offer && published.one_booking(&line.line_id, other);
                match (*known == window, one) {
                    (true, false) => return Err(conflict(RESERVE)),
                    // One reservation stands for lines that use one booking.
                    (false, true) => return Err(conflict(TIME)),
                    _ => {}
                }
            }
            held.push((window, offer, line.line_id.clone()));
        }
        // An order names its records after their lines.
        if line.commitment != "deliver"
            && sold
                .parts
                .iter()
                .any(|part| part.line_id == stated.line_id && part.offer != offer)
        {
            return Err(conflict(ALONE));
        }
        sold.parts.push(Part {
            index,
            line_id: stated.line_id.clone(),
            quantity: item.quantity,
            offer,
            spec: line.clone(),
            slot,
        });
    }
    for offer in &sold.offers {
        // A plan can be put on a product after the offer was published.
        let Some(lock) = &offer.composition else {
            continue;
        };
        let model = &lock.definition.parameters;
        let products = relations::bound_products(model)?;
        let renewing = renewing(&mut *conn, tenant, &products).await?;
        if !relations::admits_renewal(model, &renewing)? {
            return Err(conflict(RENEWS));
        }
        if (offer.says.relations.iter()).any(access_window::ends_early) {
            let now = economic_time::seconds(&mut *conn, tenant).await?;
            sold.admits_access(items, now)?;
        }
    }
    Ok(sold)
}

/// Check the cart an edit results in, as soon as the edit adds a line or more of one: every offer line as the shop sells it
/// now, a composition on its own, whichever of them came first, and no product by itself that the shop sells in an offer
/// only. A reserved time keeps the quantity it is reserved for, so a line with one can be taken out and not changed. An edit
/// that only takes something out passes, also after an offer changed. The order checks every line again, with the prices and
/// the held windows.
pub(crate) async fn check(a: &State, tenant: &str, stored: &[Item], items: &[Item]) -> Result<()> {
    let added: Vec<&Item> = items.iter().filter(|line| extends(stored, line)).collect();
    let booked = booked(stored, items);
    if added.is_empty() && booked.is_empty() {
        return Ok(());
    }
    let (settings, _) = shop_settings(a, tenant).await?;
    let active = &settings.active_business_models;
    let mut tx = a.db.begin().await?;
    let ids: Vec<String> = booked.iter().map(|(id, _)| (*id).to_owned()).collect();
    let held = held_units(&mut tx, tenant, &ids).await?;
    if (booked.iter()).any(|(id, wanted)| held.get(*id).is_some_and(|units| units != wanted)) {
        return Err(conflict(RESERVED));
    }
    if added.is_empty() {
        return Ok(());
    }
    let sold = if items.iter().all(|line| line.offer.is_none()) {
        Sold::default()
    } else {
        let sold = read(&mut tx, tenant, active, items).await?;
        sold.composition(items)?;
        sold
    };
    // What the cart held before the rule stays until the order; the buyer can still change the rest of the cart.
    let mut articles = sold.articles(items);
    articles.retain(|id| added.iter().any(|line| line.id == *id));
    by_offer::admit(&mut tx, tenant, active, &articles).await?;
    Ok(tx.commit().await?)
}

/// The reserved times of the lines an edit adds or changes, each with the quantity the line then has.
fn booked<'a>(stored: &[Item], items: &'a [Item]) -> Vec<(&'a str, i32)> {
    let held = |line: &Item| {
        stored.iter().any(|item| {
            item.id == line.id && item.offer == line.offer && item.quantity == line.quantity
        })
    };
    (items.iter().filter(|line| !held(line)))
        .filter_map(|line| {
            let time = line.offer.as_ref()?.subject.id.strip_prefix("alloc:")?;
            Some((time, i32::try_from(line.quantity).unwrap_or(i32::MAX)))
        })
        .collect()
}

/// Whether a line is something the cart did not hold before, or more of it.
fn extends(stored: &[Item], line: &Item) -> bool {
    !stored.iter().any(|item| {
        item.id == line.id && item.offer == line.offer && item.quantity >= line.quantity
    })
}

impl Sold {
    /// The products the lines buy as goods of the buyer's choice, by themselves or as the free part of an offer.
    fn articles(&self, items: &[Item]) -> Vec<String> {
        let chosen = |index: usize| {
            (self.parts.iter())
                .find(|part| part.index == index)
                .is_none_or(|part| self.offers[part.offer].price_product(&part.spec).is_none())
        };
        (items.iter().enumerate())
            .filter(|(index, _)| chosen(*index))
            .map(|(_, item)| item.id.clone())
            .collect()
    }

    /// The composition an order buys. It is ordered on its own, because the order follows its lock.
    pub(super) fn composition(&self, items: &[Item]) -> Result<Option<(&OnSale, &ModelLock)>> {
        let Some((offer, lock)) = self
            .offers
            .iter()
            .find_map(|offer| Some((offer, offer.composition.as_ref()?)))
        else {
            return Ok(None);
        };
        let whole = |item: &Item| {
            (item.offer.as_ref()).is_some_and(|stated| offer_id(&stated.offer_id) == offer.id)
        };
        if !items.iter().all(whole) {
            return Err(conflict(ALONE));
        }
        offer.admits_choice(&self.lines())?;
        Ok(Some((offer, lock)))
    }

    /// Refuse a time in which access of an offer would be over before it begins.
    fn admits_access(&self, items: &[Item], now: i64) -> Result<()> {
        for (index, offer) in self.offers.iter().enumerate() {
            let own = self.parts.iter().filter(|part| part.offer == index);
            let lines: Vec<_> = own
                .map(|part| {
                    let stated = items[part.index].offer.as_ref();
                    (&part.spec, stated.and_then(|stated| stated.term))
                })
                .collect();
            access_window::admit(&offer.says.in_time(), &lines, now)?;
        }
        Ok(())
    }

    /// The published lines the cart holds.
    fn lines(&self) -> BTreeSet<&str> {
        let lines = self.parts.iter().map(|part| part.spec.line_id.as_str());
        lines.collect()
    }

    /// The lock an order of this composition follows: the published one, or one of its own when the offer left a choice to the
    /// buyer or adds a part later.
    pub(super) fn agreed(&self, offer: &OnSale, published: &ModelLock) -> Result<ModelLock> {
        if offer.open.is_empty() {
            Ok(published.clone())
        } else {
            relations::taken(published, &self.lines())
        }
    }

    /// How often an offer is bought, by offer and chosen time. Refuses a purchase that leaves out a part of an offer or takes
    /// its parts in different quantities.
    fn units(&self) -> Result<BTreeMap<(usize, &str), i64>> {
        let mut bought: BTreeMap<(usize, &str), BTreeMap<&str, i64>> = BTreeMap::new();
        for part in &self.parts {
            *bought
                .entry((part.offer, part.slot.as_str()))
                .or_default()
                .entry(part.spec.line_id.as_str())
                .or_default() += i64::from(part.quantity);
        }
        bought
            .into_iter()
            .map(|(purchase, lines)| {
                let units = lines.values().copied().next().unwrap_or_default();
                self.offers[purchase.0].admits_parts(&lines.keys().copied().collect())?;
                if lines.values().all(|quantity| *quantity == units) {
                    Ok((purchase, units))
                } else {
                    Err(conflict(WHOLE))
                }
            })
            .collect()
    }

    /// Refuse a window that is not the one the published line books, and a composition without its reservations.
    pub(super) fn admits_windows(
        &self,
        items: &[Item],
        windows: &BTreeMap<String, AllocationRow>,
    ) -> Result<()> {
        for part in &self.parts {
            if part.spec.resource_type != "capacity_window" {
                continue;
            }
            let item = &items[part.index];
            let Some(stated) = &item.offer else { continue };
            let offer = &self.offers[part.offer];
            if offer.composition.is_some() && !stated.subject.id.starts_with("alloc:") {
                return Err(conflict(RESERVE));
            }
            // A rented thing without a pool is not counted per window.
            let Some(window) = windows.get(&part.line_id) else {
                continue;
            };
            let same = stated.term.is_some_and(|term| {
                term.start_epoch_secs == window.starts_at && term.end_epoch_secs == window.ends_at
            });
            if !same
                || window.resource_key != offer.resource(&part.spec)
                || i64::from(window.quantity) != i64::from(item.quantity)
            {
                return Err(conflict(TIME));
            }
        }
        Ok(())
    }

    /// Refuse an order that leaves out a part of an offer, or whose calculated price differs from what an offer states itself.
    pub(super) fn admits_prices(
        &self,
        currency: &str,
        prices: impl FnOnce() -> Result<Vec<LinePrice>>,
    ) -> Result<()> {
        let units = self.units()?;
        if units.is_empty() {
            return Ok(());
        }
        let prices = prices()?;
        for ((offer, slot), units) in units {
            let parts: Vec<&LinePrice> = self
                .parts
                .iter()
                .filter(|part| part.offer == offer && part.slot == slot)
                .flat_map(|part| prices.iter().filter(|price| price.line == part.index))
                .collect();
            self.offers[offer].admits_price(currency, units, &parts)?;
        }
        Ok(())
    }

    /// The published access terms of an order line. Each unit bought brings its own uses; the time runs once for all of them.
    pub(super) fn access(&self, line_id: &str) -> Result<AccessTerms> {
        let mut parts = self.parts.iter().filter(|part| part.line_id == line_id);
        let Some(first) = parts.next() else {
            return Ok(AccessTerms::default());
        };
        let units = parts.fold(first.quantity, |sum, part| {
            sum.saturating_add(part.quantity)
        });
        let terms = self.offers[first.offer].access(&first.spec)?;
        Ok(terms.for_units(units))
    }
}

/// What an order sold that a fact brings later: the version of the offer, and how often it was bought.
pub(crate) struct SoldOnce {
    offer: OnSale,
    units: u32,
}

/// The offer a line of an order names; the order keeps more beside it, such as the name its buyer read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SoldRef {
    offer_id: String,
    offer_version: u32,
    line_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SoldLine {
    #[serde(deserialize_with = "lenient")]
    offer: Option<SoldRef>,
    #[serde(deserialize_with = "lenient")]
    quantity: u32,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SoldCart {
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<SoldLine>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SoldOrder {
    #[serde(deserialize_with = "lenient")]
    cart: SoldCart,
}

/// How many units of a line of an offer an order bought.
fn units_of(lines: &[SoldLine], line_id: &str) -> u32 {
    (lines.iter())
        .filter(|line| (line.offer.as_ref()).is_some_and(|own| own.line_id == line_id))
        .map(|line| line.quantity)
        .sum()
}

/// The version of an offer a line of an order names; nothing when the shop sold it without publishing it.
async fn version_named(
    conn: &mut PgConnection,
    tenant: &str,
    named: &SoldRef,
) -> Result<Option<OnSale>> {
    let id = offer_id(&named.offer_id);
    let sold = PgKernelStore::offer_versions_in_conn(&mut *conn, tenant, &id)
        .await
        .map_err(map_kernel_err)?
        .into_iter()
        .find(|offer| i64::from(offer.offer_version) == i64::from(named.offer_version));
    match sold {
        Some(sold) => of_version(conn, tenant, &[], sold).await,
        None => Ok(None),
    }
}

/// The terms of the access an order gives, by line, also of a line that a fact brings later. Terms the shop has changed since
/// are not those of the order.
pub(crate) async fn agreed_access(
    conn: &mut PgConnection,
    tenant: &str,
    document: &Value,
) -> Result<BTreeMap<String, AccessTerms>> {
    let lines = view::<SoldOrder>(document).cart.line_items;
    let mut read = BTreeSet::new();
    let mut agreed = BTreeMap::new();
    for named in lines.iter().filter_map(|line| line.offer.as_ref()) {
        if !read.insert((&named.offer_id, named.offer_version)) {
            continue;
        }
        let Some(offer) = version_named(&mut *conn, tenant, named).await? else {
            continue;
        };
        for line in (offer.lines.iter()).filter(|line| line.commitment == "grant_access") {
            let units = match units_of(&lines, &line.line_id) {
                // What comes later comes as often as the offer was bought.
                0 => units_of(&lines, &named.line_id),
                units => units,
            };
            agreed.insert(line.line_id.clone(), offer.access(line)?.for_units(units));
        }
    }
    Ok(agreed)
}

/// What an order follows that a subscription places for another period: a lock of the parts its lines name, and the version of
/// the offer they name, also when that version is no longer on sale. An offer that lends, books time or bills use and says no
/// more about its parts than their order renews by its lines: a period cannot keep the order of such parts.
pub(crate) async fn agreed_again(
    conn: &mut PgConnection,
    tenant: &str,
    document: &Value,
) -> Result<Option<(ModelLock, (String, i32))>> {
    let lines = view::<SoldOrder>(document).cart.line_items;
    let named: Vec<&SoldRef> = lines
        .iter()
        .filter_map(|line| line.offer.as_ref())
        .collect();
    let Some(first) = named.first() else {
        return Ok(None);
    };
    let Some(offer) = version_named(conn, tenant, first).await? else {
        return Ok(None);
    };
    let Some(published) = &offer.composition else {
        return Ok(None);
    };
    let more = offer.says.relations.iter().any(|one| one.kind.is_more());
    if !more && !relations::repeated(&published.definition.parameters)? {
        return Ok(None);
    }
    let lines = named.iter().map(|line| line.line_id.as_str()).collect();
    let agreed = relations::taken(published, &lines)?;
    Ok(Some((agreed, (offer.id.clone(), offer.version))))
}

impl SoldOnce {
    /// Read from an order document what its composition was sold as. Terms the shop has changed since are not those of the
    /// order.
    pub(crate) async fn of(
        conn: &mut PgConnection,
        tenant: &str,
        document: &Value,
    ) -> Result<Option<Self>> {
        let order: SoldOrder = view(document);
        let lines = order.cart.line_items;
        let Some(first) = lines.iter().find_map(|line| line.offer.as_ref()) else {
            return Ok(None);
        };
        let units = units_of(&lines, &first.line_id);
        let offer = version_named(conn, tenant, first).await?;
        Ok(offer.map(|offer| Self { offer, units }))
    }

    /// The subject and the terms of the access a line of the offer gives.
    pub(crate) fn access(&self, line: &str) -> Result<Option<(String, AccessTerms)>> {
        let Some(line) = self.offer.lines.iter().find(|own| own.line_id == line) else {
            return Ok(None);
        };
        let (source, kind, id) = self.offer.own_subject(line);
        let terms = self.offer.access(line)?.for_units(self.units);
        Ok(Some((format!("{source}:{kind}:{id}"), terms)))
    }
}

#[cfg(test)]
#[path = "sale_tests.rs"]
mod tests;
