//! What a shop knows about the values of a document. Before a document leaves: the names of its customers, companies
//! and team, the ids and numbers of its records, and its own name and addresses; only what the document mentions comes
//! back. Before one is taken over: whether the values chosen for its named inputs exist. Each owner answers for its own
//! rows.
use crate::commerce;
use crate::foundation::App;
use crate::modular_commerce::relations::names_partner;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use veyndo_core::document_release::{Lookup, Own, name_keys};
use veyndo_core::store::tenants;
use veyndo_core::{Error, Result};
use veyndo_shop::domain::customer_groups;
use veyndo_shop::types::settings::Settings;

/// Names shorter than this are ordinary words of any text.
const NAME: usize = 4;

/// Looks up everything the documents mention.
pub(crate) async fn of(a: &App, t: &str, documents: &[&Value]) -> Result<Own> {
    let lookup = Lookup::of(documents);
    let ids: Vec<String> = lookup.records.iter().cloned().collect();
    let mut own = Own::default();
    let mut records: HashMap<String, String> = HashMap::new();
    let mut keep = |kind: &str, found: Vec<String>| {
        for id in found {
            records.entry(id).or_insert_with(|| kind.to_owned());
        }
    };
    // Owners that take a connection of their own answer before the transaction opens.
    let team = veyndo_identity::store::members::list(a, t).await?;
    let groups = commerce::config(a, t).await?.0.customer_groups.clone();
    let mut tx = a.core.db.begin().await?;
    let conn = &mut *tx;
    keep(
        "product",
        veyndo_catalog::store::references::known_ids(conn, t, &ids)
            .await?
            .into_keys()
            .collect(),
    );
    keep(
        "order",
        veyndo_orders::store::references::known(conn, t, &ids).await?,
    );
    keep(
        "customer",
        veyndo_customers::store::references::known(conn, t, &ids).await?,
    );
    let mut automations = veyndo_marketing::store::references::known(conn, t, &ids).await?;
    // Every shop has a sales channel of this name.
    automations.retain(|id| id != "default");
    keep("automation", automations);
    let everywhere: Vec<_> = customer_groups::defaults()
        .into_iter()
        .map(|g| g.id)
        .collect();
    let groups = groups.into_iter().map(|group| group.id);
    keep(
        "customerGroup",
        groups
            .filter(|id| lookup.records.contains(id) && !everywhere.contains(id))
            .collect(),
    );
    own.names = veyndo_customers::store::references::named(conn, t, &lookup.names)
        .await?
        .into_iter()
        .collect();
    // Whoever ordered without an account, or for somebody else, is named by the order alone.
    own.names
        .extend(veyndo_orders::store::references::named(conn, t, &lookup.names).await?);
    let mut people: Vec<String> = team.into_iter().map(|member| member.name).collect();
    #[cfg(feature = "b2b")]
    if crate::project::module_for_shop(t, "b2b") {
        for (id, name) in veyndo_b2b::store::references::names(conn, t).await? {
            keep("company", vec![id]);
            people.push(name);
        }
    }
    // A saved flow names its values itself, and such a name can repeat the value.
    own.inputs = veyndo_marketing::store::inputs::of_shop(&mut *conn, t)
        .await?
        .into_iter()
        .filter_map(|(name, input)| Some((name, input.value?)))
        .collect();
    let mut names: Vec<_> = people.iter().flat_map(|name| name_keys(name)).collect();
    names.retain(|name| lookup.names.contains(name));
    own.names.extend(names);
    let mut shop = vec![t.to_owned()];
    shop.extend(tenants::name(&mut *conn, t).await?);
    for address in veyndo_shop::store::hosted_bindings::addresses(conn, t).await? {
        let host = address.split("://").last().unwrap_or(&address);
        shop.extend(host.split(['/', ':']).next().map(str::to_owned));
    }
    tx.commit().await?;
    own.shop = shop.into_iter().map(|name| name.to_lowercase()).collect();
    own.shop.retain(|name| name.chars().count() >= NAME);
    own.records = records;
    Ok(own)
}

/// Refuses a value for a named input that names nothing in this shop. Returns the inputs of kinds nobody can look up;
/// a person checks those.
pub(crate) async fn chosen(
    a: &App,
    t: &str,
    kinds: &BTreeMap<String, String>,
    values: &BTreeMap<String, String>,
) -> Result<Vec<String>> {
    let settings = commerce::config(a, t).await?.0;
    let mut tx = a.core.db.begin().await?;
    let unchecked = chosen_in(&mut tx, (t, &settings), kinds, values).await?;
    tx.commit().await?;
    Ok(unchecked)
}
/// The same as the caller's transaction sees the shop. It takes no other connection.
pub(crate) async fn chosen_in(
    tx: &mut sqlx::PgConnection,
    (t, settings): (&str, &Settings),
    kinds: &BTreeMap<String, String>,
    values: &BTreeMap<String, String>,
) -> Result<Vec<String>> {
    let mut unchecked = vec![];
    for (name, kind) in kinds {
        let Some(value) = values.get(name) else {
            continue;
        };
        let one = std::slice::from_ref(value);
        let found = match kind.as_str() {
            "product" => !veyndo_catalog::store::references::known_ids(&mut *tx, t, one)
                .await?
                .is_empty(),
            "category" => veyndo_catalog::store::categories::exists(&mut *tx, t, value).await?,
            "rule" | "salesChannel" => {
                !veyndo_marketing::store::references::known(&mut *tx, t, one)
                    .await?
                    .is_empty()
            }
            "customerGroup" => settings.customer_groups.iter().any(|g| g.id == *value),
            "shippingMethod" => settings.shipping.iter().any(|s| s.id == *value),
            "paymentMethod" => settings.payments.iter().any(|p| p.id == *value),
            "taxRate" => settings.taxes.iter().any(|t| t.id == *value),
            "partner" if names_partner(value) => {
                unchecked.push(name.clone());
                true
            }
            "partner" => {
                return Err(Error::validation(
                    &format!("/inputs/{name}"),
                    format!(
                        "{name} names who is paid: the reference of a partner without spaces, which is no mail address and not this shop"
                    ),
                ));
            }
            _ => {
                unchecked.push(name.clone());
                !value.trim().is_empty()
            }
        };
        if !found {
            return Err(Error::validation(
                &format!("/inputs/{name}"),
                format!("This shop has no {kind} {value}; choose another value for {name}"),
            ));
        }
    }
    Ok(unchecked)
}
