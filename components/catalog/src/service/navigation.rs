//! Public navigation is localized and restricted to the selected channel's active category ancestry; every read is bounded (levels, one level or one breadcrumb).
use crate::domain::navigation::{admissible_chain, complete_levels, entries};
use crate::ports::{Catalog, Visit};
use crate::store::categories;
use crate::types::category::{Category, NavigationQuery};
use serde_json::{Value, json};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};

fn unavailable() -> Error {
    Error(
        StatusCode::NOT_FOUND,
        "Category unavailable in this sales channel".into(),
    )
}

/// The active categories from the channel's navigation root down to `id` (root first), or
/// `None` when `id` is not part of that navigation. Reads one projected path, never the tree.
async fn ancestry(c: &Catalog, visit: &Visit, id: &str) -> Result<Option<Vec<Category>>> {
    let chain = categories::chain(&c.core, &visit.tenant, id).await?;
    Ok(admissible_chain(chain, &visit.navigation_root, id))
}

/// Refuses a category that is not part of the navigation of the visitor's sales channel.
pub async fn admit(c: &Catalog, h: &RequestContext, id: &str) -> Result<()> {
    let visit = c.shop.visit(h).await?;
    ancestry(c, &visit, id)
        .await?
        .map(|_| ())
        .ok_or_else(unavailable)
}

pub async fn list(c: &Catalog, h: &RequestContext, query: NavigationQuery) -> Result<Value> {
    if query.parent_id.is_some() && query.category_id.is_some() {
        return Err(bad("Choose parentId or categoryId"));
    }
    if query.depth.is_some_and(|d| !(1..=64).contains(&d)) {
        return Err(bad("depth must be between 1 and 64"));
    }
    let visit = c.shop.visit(h).await?;
    let main = c.shop.languages(&visit.tenant).await?.main;
    let locale = &visit.locale;
    if let Some(id) = &query.category_id {
        // The breadcrumb of one category: the root, its active ancestors and the category itself.
        let chain = ancestry(c, &visit, id).await?.ok_or_else(unavailable)?;
        return Ok(
            json!({"elements":entries(&chain, locale, &main),"locale":locale,"complete":true}),
        );
    }
    if let Some(parent) = &query.parent_id {
        // One level below a navigation category; a hidden ancestor hides the whole branch.
        let chain = ancestry(c, &visit, parent).await?.ok_or_else(unavailable)?;
        if entries(&chain, locale, &main).len() < chain.len() {
            return Ok(json!({"elements":[],"locale":locale,"complete":true}));
        }
        let children: Vec<_> =
            categories::children(&c.core, &visit.tenant, Some(parent), None, 501)
                .await?
                .into_iter()
                .filter(|n| n.data.get("active") == Some(&Value::Bool(true)))
                .collect();
        if children.len() > 500 {
            return Err(bad("Category navigation level exceeds limit"));
        }
        let counts: std::collections::HashMap<String, i32> = children
            .iter()
            .map(|n| (n.id.clone(), n.active_child_count))
            .collect();
        let level: Vec<Category> = children
            .into_iter()
            .map(|n| Category {
                id: n.id,
                parent_id: n.parent_id,
                position: n.position,
                revision: n.revision,
                data: n.data,
            })
            .collect();
        let elements: Vec<Value> = entries(&level, locale, &main)
            .into_iter()
            .map(|mut e| {
                let count = e
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| counts.get(id))
                    .copied();
                if let Some(entry) = e.as_object_mut() {
                    entry.insert("childCount".into(), json!(count.unwrap_or(0)));
                }
                e
            })
            .collect();
        return Ok(json!({"elements":elements,"locale":locale,"complete":true}));
    }
    // The navigation from the root, breadth first: a larger tree is cut after its last complete level.
    let levels = categories::active_levels(
        &c.core,
        &visit.tenant,
        &visit.navigation_root,
        query.depth.unwrap_or(64),
    )
    .await?;
    let (mut tree, complete) = complete_levels(levels, 2000);
    tree.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.id.cmp(&b.id)));
    Ok(json!({"elements":entries(&tree, locale, &main),"locale":locale,"complete":complete}))
}
