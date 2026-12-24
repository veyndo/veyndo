//! The cognition outbox lane: the experiment purchase reward of a placed order, the knowledge projection of models, apps, experiments and runs, and the exactly-once local observation projection (owned by the intelligence component); the payment kind of an order is read here.
use serde_json::Value;
use veyndo_core::Result;
pub(crate) async fn project(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    event: i64,
    kind: &str,
    data: &Value,
) -> Result<()> {
    rewards(tx, t, kind, data).await?;
    super::knowledge_origins::project(tx, t, kind, data).await?;
    veyndo_intelligence::store::observations::project(
        tx,
        t,
        event,
        kind,
        data,
        crate::payments::external,
    )
    .await
}

/// The order whose purchase the lane counts.
#[derive(serde::Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PlacedOrder {
    order_id: Option<String>,
}

/// Counts the purchase of a placed order for the experiment variant its exposure was rewarded
/// with. Exactly once: the lane acknowledges the event in this same transaction.
async fn rewards(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    kind: &str,
    data: &Value,
) -> Result<()> {
    if kind != "order.placed" {
        return Ok(());
    }
    let Some(order) = veyndo_core::document::view::<PlacedOrder>(data).order_id else {
        return Ok(());
    };
    let Some(cart) = veyndo_orders::store::placement::cart_of(tx, t, &order).await? else {
        return Ok(());
    };
    if let Some(variant) =
        veyndo_checkout::store::purchase::rewarded_variant(tx, t, &cart, &order).await?
    {
        veyndo_intelligence::store::policy_outcomes::count_purchase(tx, t, &variant).await?;
    }
    Ok(())
}
