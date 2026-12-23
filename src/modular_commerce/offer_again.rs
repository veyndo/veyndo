//! What was bought or saved before, as a cart takes it today: an article as the article it was, and an offer whole and in the version that is on sale.
//!
//! An earlier line names a product, a quantity and the part of the offer it stood for. Everything else a cart line of an
//! offer states is read from the published version, and the cart checks it against that version like any other line. An
//! offer that cannot be chosen without the buyer is refused with the reason; `frontend/src/shared/i18n/offer-errors-i18n.ts`
//! holds the translations.
use super::sale::{self, OnSale};
use super::shop_settings;
use std::collections::BTreeMap;
use veyndo_catalog::store::references::known_ids;
use veyndo_core::{Result, State, StatusCode, bad, conflict};
use veyndo_host::profile::CommitmentSpec;
use veyndo_kernel::terms::UsageTariff;
use veyndo_orders::store::commerce_models::list_model_definitions;
use veyndo_pricing::domain::cart::Item;
use veyndo_pricing::domain::offer::{
    ChargeKind, ChargeTiming, CommitmentKind, OfferLineRef, SubjectRef,
};
use veyndo_shop::domain::cart_lines::EarlierLine;

const MOST_LINES: usize = 100;
const NOT_SOLD: &str = "This offer is no longer sold, so it cannot be ordered again";
const NEEDS_TIME: &str =
    "This offer is booked for a time; choose the time in the shop to order it again";
const CHOOSE: &str =
    "The parts of this offer have changed; choose it in the shop to order it again";

/// The cart lines that buy `earlier` again. An offer is added whole, so naming one of its parts is enough.
pub(crate) async fn lines(a: &State, tenant: &str, earlier: Vec<EarlierLine>) -> Result<Vec<Item>> {
    if earlier.len() > MOST_LINES {
        return Err(bad("Maximum 100 distinct items"));
    }
    if earlier.iter().all(|line| line.offer.is_none()) {
        return Ok(earlier.into_iter().map(article).collect());
    }
    let (settings, _) = shop_settings(a, tenant).await?;
    let mut tx = a.db.begin().await?;
    let defs = list_model_definitions(&mut tx, tenant).await?;
    let mut offers: Vec<OnSale> = Vec::new();
    for line in &earlier {
        let Some(part) = &line.offer else { continue };
        let id = sale::offer_id(&part.offer_id);
        if offers.iter().any(|offer| offer.id == id) {
            continue;
        }
        let shop = (defs.as_slice(), settings.active_business_models.as_slice());
        let found = sale::on_sale(&mut tx, tenant, shop, &id).await;
        let found = match found {
            // Withdrawn, or the shop sells another version of the model than the offer names.
            Err(refused) if refused.0 == StatusCode::CONFLICT => return Err(conflict(NOT_SOLD)),
            found => found?.ok_or_else(|| conflict(NOT_SOLD))?,
        };
        offers.push(found);
    }
    let named: Vec<String> = offers
        .iter()
        .flat_map(|offer| {
            offer
                .lines
                .iter()
                .filter_map(|line| offer.price_product(line))
        })
        .collect();
    let known = known_ids(&mut tx, tenant, &named).await?;
    tx.commit().await?;
    let mut items = Vec::new();
    let mut added = Vec::new();
    for line in &earlier {
        let Some(part) = &line.offer else {
            items.push(article(line.clone()));
            continue;
        };
        let id = sale::offer_id(&part.offer_id);
        if added.contains(&id) {
            continue;
        }
        if let Some(offer) = offers.iter().find(|offer| offer.id == id) {
            items.extend(whole(tenant, offer, &earlier, line.quantity, &known)?);
        }
        added.push(id);
    }
    Ok(items)
}

fn article(line: EarlierLine) -> Item {
    Item {
        id: line.id,
        quantity: line.quantity,
        offer: None,
    }
}

/// Every part of an offer for `quantity` units of it.
fn whole(
    tenant: &str,
    offer: &OnSale,
    earlier: &[EarlierLine],
    quantity: u32,
    known: &BTreeMap<String, String>,
) -> Result<Vec<Item>> {
    let timed = |line: &CommitmentSpec| {
        line.requires_slot
            || matches!(
                line.commitment.as_str(),
                "reserve_window" | "loan_and_return"
            )
    };
    if offer.lines.iter().any(timed) {
        return Err(conflict(NEEDS_TIME));
    }
    let version = u32::try_from(offer.version).map_err(|_| conflict(NOT_SOLD))?;
    offer
        .lines
        .iter()
        .map(|line| {
            let product = match offer.price_product(line) {
                Some(name) => known.get(&name).cloned(),
                // Goods without a product of their own: the buyer chose one.
                None => earlier
                    .iter()
                    .find(|past| {
                        past.offer.as_ref().is_some_and(|part| {
                            sale::offer_id(&part.offer_id) == offer.id
                                && part.line_id == line.line_id
                        })
                    })
                    .map(|past| past.id.clone())
                    .filter(|_| line.resource_type == "catalog_product"),
            };
            let (Some(product), Some(charge)) = (product, charge(offer, line)) else {
                return Err(conflict(CHOOSE));
            };
            Ok(Item {
                quantity,
                offer: Some(OfferLineRef {
                    line_id: line.line_id.clone(),
                    offer_id: offer.id.clone(),
                    offer_version: version,
                    subject: subject(tenant, offer, line, &product),
                    commitment: commitment(line),
                    charge,
                    term: None,
                }),
                id: product,
            })
        })
        .collect()
}

fn commitment(line: &CommitmentSpec) -> CommitmentKind {
    match line.commitment.as_str() {
        "deliver" => CommitmentKind::Deliver,
        "grant_access" => CommitmentKind::GrantAccess,
        "meter_usage" => CommitmentKind::ProcessUsage,
        code => CommitmentKind::Custom { code: code.into() },
    }
}

fn charge(offer: &OnSale, line: &CommitmentSpec) -> Option<ChargeKind> {
    let timing = match line.timing.as_deref() {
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
            timing: timing?,
        },
        "usage" => {
            let (unit, included) = counted(offer, line);
            ChargeKind::Metered {
                unit,
                included,
                timing: timing?,
            }
        }
        _ => return None,
    })
}

/// The unit a usage line counts and how much of it is included: by its own tariff, else by what the offer states.
fn counted(offer: &OnSale, line: &CommitmentSpec) -> (String, u64) {
    let tariff = line
        .tariff
        .clone()
        .and_then(|tariff| serde_json::from_value::<UsageTariff>(tariff).ok());
    if let Some((unit, included)) =
        tariff.and_then(|tariff| Some((tariff.unit?, tariff.included_units)))
    {
        return (unit, included);
    }
    let stated = offer.parameters().get("metering");
    let unit = stated
        .and_then(|terms| terms.get("unit"))
        .and_then(serde_json::Value::as_str)
        .filter(|unit| !unit.is_empty());
    let included = stated
        .and_then(|terms| terms.get("included"))
        .and_then(serde_json::Value::as_u64);
    match (unit, included) {
        (Some(unit), Some(included)) => (unit.to_string(), included),
        _ => (
            line.resource_key.clone().unwrap_or_else(|| "unit".into()),
            0,
        ),
    }
}

/// What a line is about; a time is refused before, so no line stands for a reserved window.
fn subject(tenant: &str, offer: &OnSale, line: &CommitmentSpec, product: &str) -> SubjectRef {
    let model = &offer.model_id;
    let key = |fallback: String| line.resource_key.clone().unwrap_or(fallback);
    let (source, resource_type, id) = match line.resource_type.as_str() {
        "catalog_product" => ("catalog", "product", product.to_string()),
        "entitlement" => (
            "orders",
            "entitlement",
            key(format!("ent-{model}-{}", line.line_id)),
        ),
        "meter" => ("orders", "meter", key(format!("meter-{model}"))),
        "service_milestone" => ("orders", "service_milestone", key(line.line_id.clone())),
        "agreement" => ("orders", "agreement", key(format!("agr-{model}"))),
        _ => ("orders", "item", key(line.line_id.clone())),
    };
    SubjectRef {
        tenant: tenant.into(),
        source: source.into(),
        resource_type: resource_type.into(),
        id,
        version: "1".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{CHOOSE, NEEDS_TIME, whole};
    use crate::modular_commerce::sale::OnSale;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use veyndo_shop::domain::cart_lines::EarlierLine;

    /// A built-in model as the shop sells it without publishing it.
    fn builtin(id: &str) -> OnSale {
        OnSale::implied(&[], &[], format!("offer:{id}"))
            .unwrap()
            .unwrap()
    }

    fn bought(lines: Value) -> Vec<EarlierLine> {
        serde_json::from_value(lines).unwrap()
    }

    /// Every product name the offer states is an ID of the shop.
    fn catalogue(offer: &OnSale) -> BTreeMap<String, String> {
        (offer.lines.iter())
            .filter_map(|line| offer.price_product(line))
            .map(|name| (name.clone(), format!("id-{name}")))
            .collect()
    }

    fn again(offer: &OnSale, earlier: Value) -> Result<Value, String> {
        whole("t", offer, &bought(earlier), 2, &catalogue(offer))
            .map(|items| json!(items))
            .map_err(|refused| refused.1)
    }

    #[test]
    fn an_offer_comes_back_whole_from_one_of_its_parts() {
        let sold = builtin("marketplace");
        let earlier = json!([{"id": "vase", "quantity": 2, "offer": {"lineId": "partner-delivery", "offerId": "offer:marketplace"}}]);
        assert_eq!(
            again(&sold, earlier).unwrap(),
            json!([
                {"id": "vase", "quantity": 2, "offer": {"lineId": "partner-delivery", "offerId": "offer:marketplace", "offerVersion": 1,
                    "subject": {"tenant": "t", "source": "catalog", "resourceType": "product", "id": "vase", "version": "1"},
                    "commitment": {"kind": "deliver"}, "charge": {"kind": "once"}}},
                {"id": "id-agr-marketplace", "quantity": 2, "offer": {"lineId": "partner-split", "offerId": "offer:marketplace", "offerVersion": 1,
                    "subject": {"tenant": "t", "source": "orders", "resourceType": "agreement", "id": "agr-marketplace", "version": "1"},
                    "commitment": {"kind": "custom", "code": "split_settlement"}, "charge": {"kind": "once"}}}
            ])
        );
    }

    #[test]
    fn usage_and_services_keep_what_the_model_says() {
        let line = |id: &str| again(&builtin(id), json!([])).unwrap()[0]["offer"].clone();
        let usage = line("usage-billing");
        assert_eq!(usage["commitment"], json!({"kind": "process_usage"}));
        assert_eq!(usage["charge"]["kind"], "metered");
        assert_eq!(usage["subject"]["id"], "meter-usage-billing");
        let service = line("services");
        assert_eq!(
            service["charge"],
            json!({"kind": "milestone", "schedule": "acceptance"})
        );
        assert_eq!(service["subject"]["id"], "service-milestone");
    }

    #[test]
    fn what_only_the_buyer_can_choose_is_refused_with_the_reason() {
        for timed in ["booking-capacity", "rental"] {
            let said = again(&builtin(timed), json!([{"id": "room", "quantity": 1}]));
            assert_eq!(said.unwrap_err(), NEEDS_TIME, "{timed}");
        }
        // The goods of the model name no product, and the earlier line was about another part.
        let other = json!([{"id": "vase", "quantity": 1, "offer": {"lineId": "other", "offerId": "offer:physical-goods"}}]);
        assert_eq!(
            again(&builtin("physical-goods"), other).unwrap_err(),
            CHOOSE
        );
        // The product that prices the access is gone.
        let gone = whole("t", &builtin("digital-access"), &[], 1, &BTreeMap::new());
        assert_eq!(gone.unwrap_err().1, CHOOSE);
    }
}
