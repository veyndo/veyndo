//! Which products a shop sells in an offer only. The price of a product that an offer lends or books by is the price of a time, so nobody buys the product without one. The merchant can say otherwise for each product.
//!
//! An offer that delivers the same product as goods says that it is sold as well. The cart, the order, the storefront and
//! Studio follow this one answer; `frontend/src/shared/i18n/offer-errors-i18n.ts` holds the translations of the refusals.
use super::offer_versions::every_offer;
use super::sale::{self, OnSale};
use super::{BusinessModelRef, shop_settings, sold};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_catalog::store::references::{known_ids, sold_alone};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, conflict};
use veyndo_orders::store::commerce_models::{StoredModelDefinition, list_model_definitions};

const TIMED: &str = "This product is sold for a time; choose the time in its offer";
const IN_OFFER: &str = "This product is not sold on its own; choose it in its offer";

/// How the offers of a shop use the price of one product.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Use {
    /// What the offers call the product: its ID or its number.
    pub names: BTreeSet<String>,
    /// The offers with a part at this price.
    pub offers: BTreeSet<String>,
    booked: bool,
    delivered: bool,
    /// What the merchant said; nothing while the offers decide.
    stated: Option<bool>,
}

impl Use {
    /// Whether the price is the price of a time and of nothing else.
    pub(super) fn timed(&self) -> bool {
        self.booked && !self.delivered
    }

    /// Whether somebody can buy the product without an offer.
    pub(super) fn alone(&self) -> bool {
        self.stated.unwrap_or(!self.timed())
    }

    fn join(&mut self, other: Self) {
        self.names.extend(other.names);
        self.offers.extend(other.offers);
        self.booked |= other.booked;
        self.delivered |= other.delivered;
    }
}

/// What the offers say of each product, by the name they use for it.
fn uses<'a>(offers: impl IntoIterator<Item = &'a OnSale>) -> BTreeMap<String, Use> {
    let mut named: BTreeMap<String, Use> = BTreeMap::new();
    for offer in offers {
        for line in &offer.lines {
            let Some(product) = offer.price_product(line) else {
                continue;
            };
            let delivered = line.commitment == "deliver";
            named.entry(product.clone()).or_default().join(Use {
                names: [product].into(),
                offers: [offer.id.clone()].into(),
                booked: !delivered && sale::books_time(line),
                delivered,
                stated: None,
            });
        }
    }
    named
}

/// The products these offers sell parts at the price of, by product ID.
pub(super) async fn products<'a>(
    conn: &mut PgConnection,
    tenant: &str,
    offers: impl IntoIterator<Item = &'a OnSale>,
) -> Result<BTreeMap<String, Use>> {
    let named = uses(offers);
    let names: Vec<String> = named.keys().cloned().collect();
    let mut known = known_ids(&mut *conn, tenant, &names).await?;
    let mut found: BTreeMap<String, Use> = BTreeMap::new();
    for (name, used) in named {
        // An offer can name one product by its ID and another by its number.
        if let Some(id) = known.remove(&name) {
            found.entry(id).or_default().join(used);
        }
    }
    let ids: Vec<String> = found.keys().cloned().collect();
    for (id, stated) in sold_alone(conn, tenant, &ids).await? {
        if let Some(used) = found.get_mut(&id) {
            used.stated = Some(stated);
        }
    }
    Ok(found)
}

/// Every offer that says how a product is sold: the ones the shop published, on sale or not, and the built-in models it runs.
pub(super) async fn offers(
    conn: &mut PgConnection,
    tenant: &str,
    (defs, active): (&[StoredModelDefinition], &[BusinessModelRef]),
) -> Result<Vec<OnSale>> {
    let own = every_offer(conn, tenant, (defs, active)).await?;
    let mut offers: Vec<OnSale> = own.into_iter().map(|(offer, _)| offer).collect();
    for model in active {
        let id = sale::offer_id(&model.id);
        if sold::is_own(defs, &model.id) || offers.iter().any(|offer| offer.id == id) {
            continue;
        }
        offers.extend(OnSale::implied(defs, active, id)?);
    }
    Ok(offers)
}

/// A listed model, as far as it says whether customers can buy it and by which offer.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Listed {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    buyable: bool,
    #[serde(deserialize_with = "lenient")]
    offer: ListedOffer,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct ListedOffer {
    #[serde(deserialize_with = "lenient")]
    id: String,
}

/// The products a visitor finds in the catalogue and buys in an offer only, each with the listed model to buy it in. None is
/// named while no offer with it can be bought.
pub(super) async fn told(a: &App, tenant: &str, models: &[Value]) -> Result<Vec<Value>> {
    let (settings, _) = shop_settings(&a.core, tenant).await?;
    let active = &settings.active_business_models;
    let mut tx = a.core.db.begin().await?;
    let defs = list_model_definitions(&mut tx, tenant).await?;
    if defs.is_empty() && active.is_empty() {
        return Ok(Vec::new());
    }
    let offers = offers(&mut tx, tenant, (&defs, active)).await?;
    let used = products(&mut tx, tenant, &offers).await?;
    tx.commit().await?;
    let listed: Vec<Listed> = models.iter().map(view).collect();
    Ok(used
        .iter()
        .filter(|(_, used)| !used.alone())
        .map(|(id, used)| {
            let model = (listed.iter())
                .find(|model| model.buyable && used.offers.contains(&model.offer.id));
            json!({"id": id, "model": model.and_then(|model| model.id.as_ref()), "timed": used.timed()})
        })
        .collect())
}

/// Refuse products, by ID, that somebody wants to buy without the offer they are sold in.
pub(super) async fn admit(
    conn: &mut PgConnection,
    tenant: &str,
    active: &[BusinessModelRef],
    wanted: &[String],
) -> Result<()> {
    if wanted.is_empty() {
        return Ok(());
    }
    let stated = sold_alone(&mut *conn, tenant, wanted).await?;
    if stated.values().any(|alone| !alone) {
        return Err(conflict(IN_OFFER));
    }
    if wanted.iter().all(|id| stated.contains_key(id)) {
        return Ok(());
    }
    let defs = list_model_definitions(&mut *conn, tenant).await?;
    if defs.is_empty() && active.is_empty() {
        return Ok(());
    }
    let offers = offers(&mut *conn, tenant, (&defs, active)).await?;
    let used = products(conn, tenant, &offers).await?;
    let timed = |id: &String| used.get(id).is_some_and(|one| !one.alone());
    if wanted.iter().any(timed) {
        return Err(conflict(TIMED));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(id: &str, lines: &[(&str, &str, &str, bool)], products: Value) -> OnSale {
        let lines: Vec<Value> = (lines.iter())
            .map(|(line, commitment, kind, slot)| {
                json!({"lineId": line, "commitment": commitment, "charge": "once", "resourceType": kind, "requiresSlot": slot})
            })
            .collect();
        let model = json!({"id": id, "offer": {"id": format!("offer:{id}"), "version": 1}, "commitments": lines,
            "parameters": {"composedOf": {}, "priceProducts": products}});
        OnSale::listed(&model).unwrap().unwrap()
    }

    #[test]
    fn the_price_of_a_time_is_no_article() {
        let hire = offer(
            "hire",
            &[
                ("machine:loan", "loan_and_return", "capacity_window", true),
                ("room:slot", "reserve_window", "capacity_window", true),
                ("box:goods", "deliver", "catalog_product", false),
                ("pass:access", "grant_access", "entitlement", false),
            ],
            json!({"machine:loan": "day", "room:slot": "hour", "box:goods": "box", "pass:access": "pass"}),
        );
        let used = uses([&hire]);
        let alone = |name: &str| used[name].alone();
        assert!(!alone("day") && !alone("hour"));
        // An access right and goods need no date.
        assert!(alone("box") && alone("pass"));
        assert_eq!(used["day"].offers, ["offer:hire".to_owned()].into());
    }

    #[test]
    fn a_product_one_offer_lends_and_another_delivers_is_sold_as_well() {
        let lent = offer(
            "lent",
            &[("kit:loan", "loan_and_return", "capacity_window", true)],
            json!({"kit:loan": "kit"}),
        );
        let bought = offer(
            "bought",
            &[("kit:goods", "deliver", "catalog_product", false)],
            json!({"kit:goods": "kit"}),
        );
        assert!(!uses([&lent])["kit"].alone());
        let both = uses([&lent, &bought]);
        assert!(both["kit"].alone() && both["kit"].offers.len() == 2);
    }

    #[test]
    fn the_merchant_has_the_last_word() {
        let said = |stated: Option<bool>, booked: bool| Use {
            stated,
            booked,
            ..Use::default()
        };
        assert!(said(Some(true), true).alone());
        assert!(!said(Some(false), false).alone());
        assert!(!said(None, true).alone());
        assert!(said(None, false).alone());
    }
}
