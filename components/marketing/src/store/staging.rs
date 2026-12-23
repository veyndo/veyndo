//! Rules, promotions, flows, named inputs and sales channels of a sandbox shop: copying, locked snapshot reads and release upserts, inside the caller's transaction.
use serde_json::Value;
use veyndo_core::{Result, bad};

/// The release units of one kind (`rule`, `promotion`, `flow`, `input`, `channel`) by ID, locked.
pub async fn units(
    c: &mut sqlx::PgConnection,
    t: &str,
    kind: &str,
) -> Result<Vec<(String, Value)>> {
    Ok(match kind {
        "rule" => sqlx::query!(r#"SELECT id,jsonb_build_object('name',name,'condition',condition,'active',active) AS "data!" FROM commerce_rules WHERE tenant=$1 ORDER BY id FOR UPDATE"#, t).fetch_all(&mut *c).await?.into_iter().map(|r| (r.id, r.data)).collect(),
        "promotion" => sqlx::query!("SELECT id,data FROM commerce_promotions WHERE tenant=$1 ORDER BY id FOR UPDATE", t).fetch_all(&mut *c).await?.into_iter().map(|r| (r.id, r.data)).collect(),
        "flow" => sqlx::query!("SELECT id,data FROM commerce_flows WHERE tenant=$1 ORDER BY id FOR UPDATE", t).fetch_all(&mut *c).await?.into_iter().map(|r| (r.id, r.data)).collect(),
        "input" => sqlx::query!("SELECT id,data FROM automation_inputs WHERE tenant=$1 ORDER BY id FOR UPDATE", t).fetch_all(&mut *c).await?.into_iter().map(|r| (r.id, r.data)).collect(),
        _ => sqlx::query!("SELECT id,data FROM sales_channels WHERE tenant=$1 ORDER BY id FOR UPDATE", t).fetch_all(&mut *c).await?.into_iter().map(|r| (r.id, r.data)).collect(),
    })
}

/// The release units of the rules and flows every shop is created with, as far as this shop never changed them.
pub async fn untouched(c: &mut sqlx::PgConnection, t: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(r#"SELECT 'rule:'||id AS "key!" FROM commerce_rules WHERE tenant=$1 AND revision=1 AND id IN ('default_all_orders','default_business_customers','default_cart_100')
        UNION ALL SELECT 'flow:'||id FROM commerce_flows WHERE tenant=$1 AND revision=1 AND id IN ('default_order_received','default_payment_received')"#, t).fetch_all(&mut *c).await?)
}

/// Inserts or replaces a rule.
pub async fn upsert_rule(
    c: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
    name: &Value,
    condition: &Value,
    active: Option<bool>,
) -> Result<()> {
    sqlx::query!("INSERT INTO commerce_rules(tenant,id,name,condition,active) VALUES($1,$2,$3,$4,$5) ON CONFLICT(tenant,id) DO UPDATE SET name=EXCLUDED.name,condition=EXCLUDED.condition,active=EXCLUDED.active,revision=commerce_rules.revision+1", t, id, name, condition, active).execute(&mut *c).await?;
    Ok(())
}

/// Inserts or replaces a promotion, flow, named input or channel document (`table` is one of their fixed tables).
pub async fn upsert_unit(
    c: &mut sqlx::PgConnection,
    table: &str,
    t: &str,
    id: &str,
    data: &Value,
) -> Result<()> {
    match table {
        "commerce_promotions" => sqlx::query!(
            "INSERT INTO commerce_promotions(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=commerce_promotions.revision+1",
            t,
            id,
            data
        )
        .execute(&mut *c)
        .await?,
        "commerce_flows" => sqlx::query!(
            "INSERT INTO commerce_flows(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=commerce_flows.revision+1",
            t,
            id,
            data
        )
        .execute(&mut *c)
        .await?,
        "automation_inputs" => sqlx::query!(
            "INSERT INTO automation_inputs(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=automation_inputs.revision+1",
            t,
            id,
            data
        )
        .execute(&mut *c)
        .await?,
        "sales_channels" => sqlx::query!(
            "INSERT INTO sales_channels(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=EXCLUDED.data,revision=sales_channels.revision+1",
            t,
            id,
            data
        )
        .execute(&mut *c)
        .await?,
        _ => return Err(bad("Unsupported release unit")),
    };
    Ok(())
}

/// Copies promotions, flows and sales channels into the sandbox.
pub async fn copy_promotions_flows_channels(
    c: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO commerce_promotions(tenant,id,data) SELECT $2,id,data FROM commerce_promotions WHERE tenant=$1",
        t,
        id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO commerce_flows(tenant,id,data) SELECT $2,id,data FROM commerce_flows WHERE tenant=$1",
        t,
        id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO sales_channels(tenant,id,data) SELECT $2,id,data FROM sales_channels WHERE tenant=$1",
        t,
        id
    )
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// Copies the rules, and the named inputs they and the flows use, into the sandbox.
pub async fn copy_rules(c: &mut sqlx::PgConnection, t: &str, id: &str) -> Result<()> {
    sqlx::query!("INSERT INTO commerce_rules(tenant,id,name,condition,active) SELECT $2,id,name,condition,active FROM commerce_rules WHERE tenant=$1", t, id).execute(&mut *c).await?;
    sqlx::query!("INSERT INTO automation_inputs(tenant,id,data) SELECT $2,id,data FROM automation_inputs WHERE tenant=$1", t, id).execute(&mut *c).await?;
    Ok(())
}
