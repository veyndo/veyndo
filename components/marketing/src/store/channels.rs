//! Sales channel rows and the product admission reads behind them. Channel documents are checked columns; activity, channel visibility and the company catalogue scope come from the catalog and B2B stores.
use serde_json::Value;
use veyndo_catalog::store::rule_products::{self, Admitted};
use veyndo_catalog::store::unit_scope;
use veyndo_core::access::ChannelSnapshot;
use veyndo_core::{Result, State};

/// The channel document and revision.
pub async fn snapshot(a: &State, tenant: &str, id: &str) -> Result<Option<ChannelSnapshot>> {
    Ok(sqlx::query!(
        "SELECT data,revision FROM sales_channels WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| ChannelSnapshot {
        data: r.data,
        revision: r.revision,
    }))
}

/// The channel document.
pub async fn document(a: &State, tenant: &str, id: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM sales_channels WHERE tenant=$1 AND id=$2",
        tenant,
        id
    )
    .fetch_optional(&a.db)
    .await?)
}

/// Those of `ids` that are active, under an active parent and not hidden in `channel`.
pub async fn visible(
    a: &State,
    tenant: &str,
    channel: &str,
    ids: &[String],
) -> Result<Vec<Admitted>> {
    rule_products::visible(a, tenant, channel, ids).await
}

/// The ids among `ids` that `visible` admits.
pub async fn visible_ids(
    a: &State,
    tenant: &str,
    ids: &[String],
    channel: &str,
) -> Result<Vec<String>> {
    rule_products::visible_ids(a, tenant, ids, channel).await
}

/// The ids among `ids` in the private catalogue of company unit `unit`, directly, through their parent or, for a main product, through a listed variant.
pub async fn in_unit_catalog(
    a: &State,
    tenant: &str,
    ids: &[String],
    unit: &str,
) -> Result<Vec<String>> {
    let mut tx = a.db.begin().await?;
    let listed = crate::ports::company_catalog()?
        .listed(&mut tx, tenant, unit)
        .await?;
    Ok(unit_scope::scope(&mut tx, tenant, ids, &listed)
        .await?
        .into_iter()
        .filter(|p| {
            listed.contains(&p.id)
                || p.parent_id
                    .as_ref()
                    .is_some_and(|parent| listed.contains(parent))
                || (p.parent_id.is_none() && p.variant_listed)
        })
        .map(|p| p.id)
        .collect())
}

/// The public default channel is part of shop admission even when campaigns are absent.
pub async fn seed_default(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    settings: &Value,
) -> Result<()> {
    let mut names = serde_json::json!({"en-GB":"Main storefront","de-DE":"Haupt-Verkaufskanal","es-ES":"Tienda principal","fr-FR":"Boutique principale"});
    if let Some(main) = settings.get("mainLocale").and_then(Value::as_str) {
        names
            .as_object_mut()
            .unwrap()
            .entry(main)
            .or_insert_with(|| Value::from("Main storefront"));
    }
    let data = serde_json::json!({"name": names, "kind":"storefront","active":true,
        "locales": settings.get("locales"), "productIds":[], "navigationCategoryId":null});
    sqlx::query!(
        "INSERT INTO sales_channels(tenant,id,data) VALUES($1,'default',$2) ON CONFLICT DO NOTHING",
        tenant,
        data
    )
    .execute(conn)
    .await?;
    Ok(())
}
