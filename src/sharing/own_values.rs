//! What the shop itself knows about the words of a document before any of them leaves it: the names of its customers,
//! companies and team, the ids and numbers of its records, and its own name and addresses. Each owner answers for its
//! own rows; only what the document mentions comes back.
use crate::commerce;
use crate::foundation::App;
use serde_json::Value;
use std::collections::HashMap;
use veyndo_core::Result;
use veyndo_core::document_release::{Lookup, Own, name_key};
use veyndo_core::store::tenants;
use veyndo_shop::domain::customer_groups;

/// Names shorter than this are ordinary words of any text.
const NAME: usize = 4;

/// Looks up everything the documents mention.
pub(super) async fn of(a: &App, t: &str, documents: &[&Value]) -> Result<Own> {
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
        veyndo_catalog::store::references::known(conn, t, &ids).await?,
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
    let mut people: Vec<String> = team.into_iter().map(|member| member.name).collect();
    #[cfg(feature = "b2b")]
    if crate::project::module_for_shop(t, "b2b") {
        for (id, name) in veyndo_b2b::store::references::names(conn, t).await? {
            keep("company", vec![id]);
            people.push(name);
        }
    }
    let mut names: Vec<_> = people.iter().map(|name| name_key(name)).collect();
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
