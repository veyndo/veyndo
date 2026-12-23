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
use veyndo_orders::store::commerce_models::list_model_definitions;
use veyndo_pricing::domain::cart::Item;
use veyndo_pricing::domain::offer::{OfferLineRef, SubjectRef};
use veyndo_shop::domain::cart_lines::EarlierLine;

const MOST_LINES: usize = 100;
const NOT_SOLD: &str = "This offer is no longer sold, so it cannot be ordered again";
const NEEDS_TIME: &str =
    "This offer is booked for a time; choose the time in the shop to order it again";
const CHOOSE: &str =
    "The parts of this offer have changed; choose it in the shop to order it again";

/// The cart lines that buy `earlier` again. An offer is added whole: naming one of its parts is enough, unless the buyer
/// had to choose between parts.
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

/// Every part of an offer for `quantity` units of it, and of a choice the part that was taken before.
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
    let before = (earlier.iter())
        .filter_map(|past| past.offer.as_ref())
        .filter(|part| sale::offer_id(&part.offer_id) == offer.id)
        .map(|part| part.line_id.as_str())
        .collect();
    let taken = offer.taken_again(&before).ok_or_else(|| conflict(CHOOSE))?;
    if taken.iter().any(|line| timed(line)) {
        return Err(conflict(NEEDS_TIME));
    }
    let version = u32::try_from(offer.version).map_err(|_| conflict(NOT_SOLD))?;
    taken
        .into_iter()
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
            let (Some(product), Some(charge)) = (product, offer.charge(line)) else {
                return Err(conflict(CHOOSE));
            };
            Ok(Item {
                quantity,
                offer: Some(OfferLineRef {
                    line_id: line.line_id.clone(),
                    offer_id: offer.id.clone(),
                    offer_version: version,
                    subject: subject(tenant, offer, line, &product),
                    commitment: sale::promised(line),
                    charge,
                    term: None,
                }),
                id: product,
            })
        })
        .collect()
}

/// What a line is about; a time is refused before, so no line stands for a reserved window.
fn subject(tenant: &str, offer: &OnSale, line: &CommitmentSpec, product: &str) -> SubjectRef {
    let (source, resource_type, id) = match line.resource_type.as_str() {
        "catalog_product" => ("catalog", "product", product.to_string()),
        _ => offer.own_subject(line),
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
