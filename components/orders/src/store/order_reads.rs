//! Token-redacted merchant order detail with its activity, and append-only operational notes.
use crate::service::older_orders::{self, Reader};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::shop_scope::header;
use veyndo_core::{
    Error, RequestContext, Result, State, StatusCode, bad, conflict, store::history_context,
};
use veyndo_identity::store::shop_reads;

/// When the order was created, the email of its customer and its custom field values.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DetailFacts<'a> {
    created_at: &'a Option<String>,
    customer_email: &'a Option<String>,
    /// Omitted when the order has no custom values, so existing order reads stay unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    custom: &'a Option<Value>,
}

/// The latest activity of an order, newest first.
#[derive(Serialize)]
struct Activity<'a> {
    activity: Vec<ActivityEntry<'a>>,
}

/// One audited activity of an order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActivityEntry<'a> {
    id: i64,
    actor: &'a str,
    /// The person behind the actor; none for a payment provider, a customer or the system.
    actor_name: Option<&'a str>,
    kind: &'a str,
    data: &'a Value,
    created_at: &'a Option<String>,
}

/// The order without its cart token, with creation time and the customer's email.
pub async fn detail(a: &State, t: &str, id: &str) -> Result<Value> {
    let r = sqlx::query!(
        r#"SELECT data #- '{cart,token}' AS "data!",custom,created_at::text AS created,cart_id,data->'orderCustomer'->>'email' AS email FROM orders WHERE tenant=$1 AND id=$2"#,
        t,
        id
    )
    .fetch_optional(&a.db)
    .await?
    .ok_or(Error(StatusCode::NOT_FOUND, "Order not found".into()))?;
    let email = if r.email.is_some() {
        r.email
    } else {
        crate::ports::carts()?.email_of(a, t, &r.cart_id).await?
    };
    let mut v: Value = r.data;
    older_orders::complete_for_page(a, t, &mut v, Reader::Merchant).await?;
    crate::domain::order_fields::order_fields(&mut v);
    merge(
        &mut v,
        DetailFacts {
            created_at: &r.created,
            customer_email: &email,
            custom: &r.custom,
        },
    )?;
    let rows=sqlx::query!("SELECT id,actor,kind,data,created_at::text AS created FROM order_activity WHERE tenant=$1 AND order_id=$2 ORDER BY id DESC LIMIT 100", t, id).fetch_all(&a.db).await?;
    let actors: Vec<String> = rows.iter().map(|r| r.actor.clone()).collect();
    let names = shop_reads::actor_names(a, t, &actors).await?;
    merge(
        &mut v,
        Activity {
            activity: rows
                .iter()
                .map(|r| ActivityEntry {
                    id: r.id,
                    actor: &r.actor,
                    actor_name: names.get(&r.actor).map(String::as_str),
                    kind: &r.kind,
                    data: &r.data,
                    created_at: &r.created,
                })
                .collect(),
        },
    )?;
    Ok(v)
}

/// The JSON fields `note` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct NoteInput {
    #[serde(deserialize_with = "lenient")]
    text: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}

/// Appends a merchant note when the order still has the revision the merchant read.
pub async fn note(a: &State, h: &RequestContext, t: &str, id: &str, v: &Value) -> Result<()> {
    let input: NoteInput = view(v);
    let text = input
        .text
        .as_deref()
        .filter(|s| !s.trim().is_empty() && s.len() <= 4000)
        .ok_or(bad("Note must contain 1..4000 characters"))?;
    let mut tx = a.db.begin().await?;
    history_context::context(&mut tx, h, "merchant").await?;
    let n=sqlx::query!("UPDATE orders SET data=jsonb_set(data,'{revision}',to_jsonb((data->>'revision')::bigint+1)) WHERE tenant=$1 AND id=$2 AND (data->>'revision')::bigint=$3", t, id, input.revision.ok_or(bad("revision required"))?).execute(&mut *tx).await?.rows_affected();
    if n != 1 {
        return Err(conflict("Order revision changed"));
    }
    sqlx::query!(
        "INSERT INTO order_activity(tenant,order_id,actor,kind,data) VALUES($1,$2,$3,'note',$4)",
        t,
        id,
        header(h, "x-rac-user").unwrap(),
        json!({"text":text})
    )
    .execute(&mut *tx)
    .await?;
    let updated_row = sqlx::query!(
        "SELECT cart_id, data FROM orders WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    crate::ports::carts()?
        .mirror_order_if_not_compact(&mut tx, t, &updated_row.cart_id, &updated_row.data)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// The latest 100 orders of the shop without cart tokens, with the derived order fields.
pub async fn recent(a: &State, t: &str) -> Result<Vec<Value>> {
    let rows = sqlx::query!(r#"SELECT data #- '{cart,token}' AS "data!" FROM orders WHERE tenant=$1 ORDER BY created_at DESC LIMIT 100"#, t)
    .fetch_all(&a.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let mut v: Value = r.data;
            crate::domain::order_fields::order_fields(&mut v);
            v
        })
        .collect())
}

/// The stored order document of one order.
pub async fn data(a: &State, t: &str, id: &str) -> Result<Value> {
    Ok(
        sqlx::query_scalar!("SELECT data FROM orders WHERE tenant=$1 AND id=$2", t, id)
            .fetch_one(&a.db)
            .await?,
    )
}

/// Waits for whoever changes the order, before the caller locks something that belongs to it.
pub async fn hold(tx: &mut sqlx::PgConnection, t: &str, id: &str) -> Result<()> {
    sqlx::query_scalar!(
        "SELECT id FROM orders WHERE tenant=$1 AND id=$2 FOR KEY SHARE",
        t,
        id
    )
    .fetch_optional(tx)
    .await?;
    Ok(())
}

/// Appends a flow note to the order activity inside the caller's transaction.
pub async fn flow_note(
    tx: &mut sqlx::PgConnection,
    t: &str,
    (order, actor): (&str, &str),
    data: &Value,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO order_activity(tenant,order_id,actor,kind,data) VALUES($1,$2,$3,'flow',$4)",
        t,
        order,
        actor,
        data
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Whether the shopper's cart or customer account already ordered the product.
pub async fn bought(
    a: &State,
    t: &str,
    (cart, customer): (&str, Option<&str>),
    product: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM orders o WHERE o.tenant=$1 AND (o.cart_id=$2 OR ($3::text IS NOT NULL AND o.data->'orderCustomer'->>'customerId'=$3)) AND EXISTS(SELECT 1 FROM jsonb_array_elements(o.data->'cart'->'lineItems') i WHERE i->>'id'=$4)) AS "exists!""#, t, cart, customer, product)
        .fetch_one(&a.db)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::{Activity, ActivityEntry, DetailFacts};
    use serde_json::json;
    use veyndo_core::document::merge;

    /// The typed detail patches write exactly what the indexed assignments wrote.
    #[test]
    fn typed_detail_patches_match_the_indexed_writes() {
        let (created, email) = (Some("2026-01-01".to_string()), None::<String>);
        let data = json!({"text":"note"});
        let mut indexed = json!({"id":"o1"});
        indexed["createdAt"] = json!(created);
        indexed["customerEmail"] = json!(email);
        indexed["activity"] = json!([{"id":7,"actor":"m","actorName":"Mia","kind":"note","data":data,"createdAt":created}]);
        let mut typed = json!({"id":"o1"});
        merge(
            &mut typed,
            DetailFacts {
                created_at: &created,
                customer_email: &email,
                custom: &None,
            },
        )
        .unwrap();
        merge(
            &mut typed,
            Activity {
                activity: vec![ActivityEntry {
                    id: 7,
                    actor: "m",
                    actor_name: Some("Mia"),
                    kind: "note",
                    data: &data,
                    created_at: &created,
                }],
            },
        )
        .unwrap();
        assert_eq!(typed, indexed);
    }
}
