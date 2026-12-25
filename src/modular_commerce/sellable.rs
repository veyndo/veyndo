//! Whether a customer can buy an offer now: each part has a product that sets its price and that the customer may see, and each time a part needs has a place to book. The storefront, the portals, the counter and Studio follow this one answer.
use super::relations::is_in;
use super::sale::{self, OnSale};
use crate::foundation::App;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_catalog::store::{catalog_reads, references};
use veyndo_checkout::domain::quote_view::digital;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
use veyndo_host::profile::CommitmentSpec;
use veyndo_inventory::store::allocations::known_pools;
use veyndo_marketing::service::channels::filter_channel;

/// What a line lacks: a product, by the name the offer gives it, or the place a time is booked at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "lacks", content = "named", rename_all = "camelCase")]
pub(super) enum Lack {
    /// Nothing is named when the offer says no product, or leaves the choice to a buyer who has none to choose from.
    Product(Option<String>),
    Place(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Missing {
    line_id: String,
    #[serde(flatten)]
    lack: Lack,
}

/// What the shop has of the things its offers name, as this customer sees it.
#[derive(Debug, Default)]
struct Stock {
    /// The names under which offers find a product: its ID or its number.
    products: BTreeSet<String>,
    /// Those of them that are downloads.
    digital: BTreeSet<String>,
    /// Whether there is any product to choose.
    goods: bool,
    places: BTreeSet<String>,
}

impl Stock {
    async fn read(a: &App, h: &RequestContext, tenant: &str, offers: &[&OnSale]) -> Result<Self> {
        if offers.is_empty() {
            return Ok(Self::default());
        }
        let lines = || offers.iter().flat_map(|offer| parts(offer));
        let named: BTreeSet<String> = lines()
            .filter_map(|(offer, line)| offer.price_product(line))
            .collect();
        let named: Vec<String> = named.into_iter().collect();
        let places: BTreeSet<&str> = lines()
            .filter(|(_, line)| books_place(line))
            .map(|(offer, line)| offer.resource(line))
            .collect();
        let places: Vec<String> = places.into_iter().map(str::to_owned).collect();
        let chooses = lines().any(|(offer, line)| offer.price_product(line).is_none());
        let mut tx = a.core.db.begin().await?;
        let known = references::known_ids(&mut tx, tenant, &named).await?;
        let goods = chooses && references::any_active(&mut tx, tenant).await?;
        let places = known_pools(&mut tx, tenant, &places).await?;
        tx.commit().await?;
        let ids: Vec<String> = known.values().cloned().collect();
        let seen = catalog_reads::by_ids(&a.core, tenant, &ids).await?;
        let seen = filter_channel(&a.core, h, seen).await?;
        let seen: BTreeMap<&str, bool> = (seen.iter())
            .map(|product| (product.id.as_str(), digital(&product.extra)))
            .collect();
        let mut stock = Self {
            goods,
            places: places.into_iter().collect(),
            ..Self::default()
        };
        for (name, id) in known {
            let Some(is_digital) = seen.get(id.as_str()) else {
                continue;
            };
            if *is_digital {
                stock.digital.insert(name.clone());
            }
            stock.products.insert(name);
        }
        Ok(stock)
    }
}

/// The lines somebody buys: all but those a later fact adds.
fn parts(offer: &OnSale) -> impl Iterator<Item = (&OnSale, &CommitmentSpec)> {
    let bought = |line: &&CommitmentSpec| !offer.comes_later(&line.line_id);
    offer
        .lines
        .iter()
        .filter(bought)
        .map(move |line| (offer, line))
}

fn books_place(line: &CommitmentSpec) -> bool {
    sale::books_time(line) && line.resource_type == "capacity_window"
}

fn lack(offer: &OnSale, line: &CommitmentSpec, stock: &Stock) -> Option<Lack> {
    let product = offer.price_product(line);
    let there = match &product {
        Some(name) => stock.products.contains(name),
        // Only a line of goods without a product of its own leaves the choice to the buyer.
        None => line.resource_type == "catalog_product" && stock.goods,
    };
    if !there {
        return Some(Lack::Product(product));
    }
    let place = offer.resource(line);
    // A model that states its own times is sold for them without counting places.
    let counted = books_place(line) && !offer.states_times();
    (counted && !stock.places.contains(place)).then(|| Lack::Place(place.to_owned()))
}

fn missing(offer: &OnSale, stock: &Stock) -> Vec<Missing> {
    parts(offer)
        .filter_map(|(_, line)| {
            Some(Missing {
                lack: lack(offer, line, stock)?,
                line_id: line.line_id.clone(),
            })
        })
        .collect()
}

/// The lines that sell a download, by their IDs: nothing of them travels, whatever the offer calls them. A page tells the price
/// of an offer by it before anything is in the cart.
fn digital_lines(offer: &OnSale, stock: &Stock) -> Vec<String> {
    let is_digital = |line: &CommitmentSpec| {
        (offer.price_product(line)).is_some_and(|name| stock.digital.contains(&name))
    };
    let lines = parts(offer).filter(|(_, line)| is_digital(line));
    lines.map(|(_, line)| line.line_id.clone()).collect()
}

/// Whether a purchase is left when nobody can take the parts that lack something: whatever everybody takes is there, and one
/// part of each choice.
pub(super) fn buyable(offer: &OnSale, missing: &[Missing]) -> bool {
    let whole = |part: &String| !missing.iter().any(|one| is_in(&one.line_id, part));
    let chosen = |line: &str| {
        let mut choices = offer.open.choices.iter().flatten();
        choices.any(|part| is_in(line, part))
    };
    missing.iter().all(|one| chosen(&one.line_id))
        && (offer.open.choices.iter()).all(|group| group.iter().any(whole))
}

/// What each of these offers lacks, in their order.
pub(super) async fn lacking(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    offers: &[&OnSale],
) -> Result<Vec<Vec<Missing>>> {
    let stock = Stock::read(a, h, tenant, offers).await?;
    Ok(offers.iter().map(|offer| missing(offer, &stock)).collect())
}

/// Says of each listed model whether this customer can buy it now, and which of its lines are downloads. A model the shop does
/// not run is no offer.
/// `explain` adds what is missing, for the merchant.
pub(super) async fn mark(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    models: &mut [Value],
    explain: bool,
) -> Result<()> {
    let mut offers = Vec::new();
    for (index, model) in models.iter().enumerate() {
        if model.get("published") == Some(&Value::Bool(true))
            && let Some(offer) = OnSale::listed(model)?
        {
            offers.push((index, offer));
        }
    }
    let known: Vec<&OnSale> = offers.iter().map(|(_, offer)| offer).collect();
    let stock = Stock::read(a, h, tenant, &known).await?;
    for model in models.iter_mut().filter_map(Value::as_object_mut) {
        model.insert("buyable".into(), json!(false));
    }
    for (index, offer) in &offers {
        let missing = missing(offer, &stock);
        let Some(model) = models[*index].as_object_mut() else {
            continue;
        };
        model.insert("buyable".into(), json!(buyable(offer, &missing)));
        let digital = digital_lines(offer, &stock);
        if !digital.is_empty() {
            model.insert("digitalLines".into(), json!(digital));
        }
        if explain {
            model.insert("missing".into(), json!(missing));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock(products: &[&str], places: &[&str]) -> Stock {
        let set = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        Stock {
            products: set(products),
            goods: !products.is_empty(),
            places: set(places),
            ..Stock::default()
        }
    }

    fn listed(model: Value) -> OnSale {
        OnSale::listed(&model).unwrap().unwrap()
    }

    fn line(id: &str, commitment: &str, kind: &str, place: Option<&str>) -> Value {
        json!({"lineId": id, "commitment": commitment, "charge": "once", "resourceType": kind, "resourceKey": place})
    }

    fn rental(parameters: Value) -> OnSale {
        listed(json!({
            "id": "rental", "offer": {"id": "offer:rental", "version": 1}, "parameters": parameters,
            "commitments": [line("asset-loan", "loan_and_return", "capacity_window", None)],
        }))
    }

    #[test]
    fn a_ticked_model_without_products_is_no_offer() {
        let offer = rental(json!({}));
        let lacks = missing(&offer, &stock(&["RW-1"], &[]));
        assert_eq!(
            json!(lacks),
            json!([{"lineId": "asset-loan", "lacks": "product", "named": "rental"}])
        );
        assert!(!buyable(&offer, &lacks));
        // A shop that has the product and the place sells it; without the place nobody can choose a time.
        let lacks = missing(&offer, &stock(&["rental"], &[]));
        assert_eq!(
            json!(lacks),
            json!([{"lineId": "asset-loan", "lacks": "place", "named": "rental"}])
        );
        assert!(!buyable(&offer, &lacks));
        assert_eq!(missing(&offer, &stock(&["rental"], &["rental"])), []);
        // A model that states its own times needs no place.
        let timed = rental(json!({"slots": [{"id": "am"}]}));
        assert_eq!(missing(&timed, &stock(&["rental"], &[])), []);
    }

    #[test]
    fn goods_of_the_buyers_choice_need_something_to_choose() {
        let goods = listed(json!({
            "id": "physical-goods", "offer": {"id": "offer:physical-goods", "version": 1}, "parameters": {},
            "commitments": [line("goods-delivery", "deliver", "catalog_product", None)],
        }));
        let lacks = missing(&goods, &stock(&[], &[]));
        assert_eq!(
            json!(lacks),
            json!([{"lineId": "goods-delivery", "lacks": "product", "named": null}])
        );
        assert_eq!(missing(&goods, &stock(&["RW-1"], &[])), []);
    }

    /// A machine with one of two things to wear, and a course that comes later.
    fn choice() -> OnSale {
        listed(json!({
            "id": "day", "offer": {"id": "offer:day@1.0.0", "version": 1},
            "commitments": [
                line("machine:loan", "loan_and_return", "capacity_window", Some("machine")),
                line("visor:box", "deliver", "catalog_product", None),
                line("suit:box", "deliver", "catalog_product", None),
                line("course:talk", "provide_service", "service_milestone", None),
            ],
            "parameters": {
                "composedOf": {"machine": {}, "visor": {}, "suit": {}, "course": {}}, "priceProducts": {"machine:loan": "m", "visor:box": "v", "suit:box": "s"},
                "relations": [{"kind": "alternative", "from": "visor", "to": "suit"},
                    {"kind": "conditional", "from": "machine", "to": "course", "condition": "damaged"}],
            },
        }))
    }

    #[test]
    fn an_offer_names_its_downloads_and_leaves_out_what_comes_later() {
        let mut shop = stock(&["m", "v", "s"], &["machine"]);
        assert_eq!(digital_lines(&choice(), &shop), [""; 0]);
        shop.digital = ["v", "course"].map(str::to_owned).into();
        assert_eq!(digital_lines(&choice(), &shop), ["visor:box"]);
    }

    #[test]
    fn one_part_of_a_choice_is_enough_and_a_later_part_is_not_asked_for() {
        let offer = choice();
        assert_eq!(offer.open.choices, [["suit", "visor"]]);
        let one = missing(&offer, &stock(&["m", "v"], &["machine"]));
        assert_eq!(
            json!(one),
            json!([{"lineId": "suit:box", "lacks": "product", "named": "s"}])
        );
        assert!(buyable(&offer, &one));
        let none = missing(&offer, &stock(&["m"], &["machine"]));
        assert_eq!(none.len(), 2);
        assert!(!buyable(&offer, &none));
        let machine = missing(&offer, &stock(&["v", "s"], &["machine"]));
        assert!(!buyable(&offer, &machine));
    }
}
