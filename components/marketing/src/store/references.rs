//! Where rules, flows and promotions mention an ID, also through a named input, or which documents they hold, for the guards of components below marketing, and which words name one of them before a text leaves the shop.
use crate::store::inputs;
use sqlx::{PgConnection, PgExecutor};
use veyndo_core::Result;

/// Rule conditions and flow definitions that contain the ID anywhere, or name an input that holds it in this shop.
pub async fn mentions(tx: &mut PgConnection, tenant: &str, id: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM (
             SELECT condition AS data FROM commerce_rules WHERE tenant=$1 UNION ALL SELECT data FROM commerce_flows WHERE tenant=$1
           ) definition
           WHERE jsonb_path_exists(definition.data,'$.** ? (@ == $id)',jsonb_build_object('id',$2::text))
              OR EXISTS(SELECT 1 FROM automation_inputs i WHERE i.tenant=$1 AND i.data->>'value'=$2::text
                 AND jsonb_path_exists(definition.data,'$.** ? (@ == $id)',jsonb_build_object('id','input:'||(i.data->>'kind')||':'||i.id)))"#,
        tenant,
        id
    )
    .fetch_one(tx)
    .await?)
}

/// The rule conditions, flow definitions and promotion definitions of the shop, in that order, with the values of the
/// shop in place of named inputs.
pub async fn documents(tx: &mut PgConnection, tenant: &str) -> Result<Vec<serde_json::Value>> {
    let mut documents = sqlx::query_scalar!(r#"SELECT condition AS "data!" FROM commerce_rules WHERE tenant=$1 UNION ALL SELECT data FROM commerce_flows WHERE tenant=$1 UNION ALL SELECT data FROM commerce_promotions WHERE tenant=$1"#, tenant)
        .fetch_all(&mut *tx)
        .await?;
    for document in &mut documents {
        inputs::resolve(&mut *tx, tenant, document).await?;
    }
    Ok(documents)
}

/// The ids of rules, flows, promotions and sales channels among `ids`.
pub async fn known(tx: &mut PgConnection, tenant: &str, ids: &[String]) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT id AS "id!" FROM commerce_rules WHERE tenant=$1 AND id=ANY($2)
        UNION SELECT id FROM commerce_flows WHERE tenant=$1 AND id=ANY($2)
        UNION SELECT id FROM commerce_promotions WHERE tenant=$1 AND id=ANY($2)
        UNION SELECT id FROM sales_channels WHERE tenant=$1 AND id=ANY($2)
        "#,
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?)
}

/// What the merchant calls the rules, flows, promotions and sales channels among `ids`, by kind and ID (`rule:<id>`): a text,
/// or one text per language.
pub async fn names(
    db: impl PgExecutor<'_>,
    tenant: &str,
    ids: &[String],
) -> Result<Vec<(String, serde_json::Value)>> {
    Ok(sqlx::query!(
        r#"
        SELECT 'rule:'||id AS "key!", name AS "name!" FROM commerce_rules WHERE tenant=$1 AND id=ANY($2)
        UNION ALL SELECT 'flow:'||id, coalesce(data->'name','""') FROM commerce_flows WHERE tenant=$1 AND id=ANY($2)
        UNION ALL SELECT 'promotion:'||id, coalesce(data->'name','""') FROM commerce_promotions WHERE tenant=$1 AND id=ANY($2)
        UNION ALL SELECT 'channel:'||id, coalesce(data->'name','""') FROM sales_channels WHERE tenant=$1 AND id=ANY($2)
        "#,
        tenant,
        ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|row| (row.key, row.name))
    .collect())
}
