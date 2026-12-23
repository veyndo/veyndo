//! Where orders refer to a delivery or payment method, and the order counts, amounts, timelines, recent documents, receipt identity and order lookup the shop component's operator and settings views show; and which words name an order before a text leaves the shop.
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::party::PartyRef;

/// Orders whose snapshot at `snapshot` or checkout selection `selection` names the method; with a channel, only orders of that channel's carts.
pub async fn method_orders(
    tx: &mut PgConnection,
    tenant: &str,
    snapshot: &[&str],
    id: &str,
    channel: Option<&str>,
    selection: &str,
) -> Result<i64> {
    let Some(channel) = channel else {
        return Ok(sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM orders o WHERE o.tenant=$1 AND (o.data #>> $2::text[]=$3 OR o.data->'cart'->'checkout'->>$4=$3)"#,
            tenant,
            snapshot as &[&str],
            id,
            selection
        )
        .fetch_one(tx)
        .await?);
    };
    let carts: Vec<String> = sqlx::query_scalar!(
        "SELECT o.cart_id FROM orders o WHERE o.tenant=$1 AND (o.data #>> $2::text[]=$3 OR o.data->'cart'->'checkout'->>$4=$3)",
        tenant,
        snapshot as &[&str],
        id,
        selection
    )
    .fetch_all(&mut *tx)
    .await?;
    crate::ports::carts()?
        .count_in_channel(tx, tenant, &carts, channel)
        .await
}

/// Orders of the last `days` days of all shops outside `excluded`.
pub async fn count_outside(conn: &mut PgConnection, days: i64, excluded: &[String]) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM orders o WHERE created_at>=current_date-($1::integer-1)*interval '1 day' AND NOT (tenant=ANY($2))"#,
        days as i32,
        excluded
    )
    .fetch_one(conn)
    .await?)
}

/// Orders of the last `days` days per shop among `tenants`; shops without orders are left out.
pub async fn count_by_shop(
    a: &veyndo_core::State,
    tenants: &[String],
    days: i64,
) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT tenant,count(*) AS "count!" FROM orders WHERE tenant=ANY($1) AND created_at>=current_date-($2::integer-1)*interval '1 day' GROUP BY tenant"#,
        tenants,
        days as i32
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.tenant, r.count))
    .collect())
}

/// The amounts per currency of all shops outside `excluded`, or of `tenant`, for a window of `days`.
pub async fn amounts(
    conn: &mut PgConnection,
    days: i64,
    tenant: Option<&str>,
    excluded: &[String],
) -> Result<Vec<veyndo_shop::store::operator_metrics::Amounts>> {
    Ok(sqlx::query_as!(
        veyndo_shop::store::operator_metrics::Amounts,
        r#"SELECT coalesce(data->'cart'->'price'->>'currency','EUR') AS "currency!", count(*) AS "orders!", coalesce(sum((data->'cart'->'price'->>'totalPrice')::numeric) FILTER(WHERE data->>'state' NOT IN ('cancelled','canceled')),0)::text AS "booked!", coalesce(sum((data->'cart'->'price'->>'totalPrice')::numeric) FILTER(WHERE data->'payment'->>'provider'='simulated' AND data->>'state' NOT IN ('cancelled','canceled')),0)::text AS "simulated!", coalesce(sum(CASE WHEN data#>>'{payment,capturedMinor}' IS NOT NULL THEN (data#>>'{payment,capturedMinor}')::numeric/power(10::numeric,coalesce((data#>>'{cart,price,currencyScale}')::int,2)) ELSE (data->'cart'->'price'->>'totalPrice')::numeric END) FILTER(WHERE data->'payment'->>'realMoneyCharged'='true' AND data->'payment'->>'state' IN ('captured','partially_captured','captured_late','partially_refunded','refunded')),0)::text AS "captured!" FROM orders o WHERE created_at>=current_date-($1::integer-1)*interval '1 day' AND NOT (tenant=ANY($3)) AND ($2::text IS NULL OR tenant=$2) GROUP BY 1 ORDER BY 1"#,
        days as i32,
        tenant,
        excluded
    )
    .fetch_all(conn)
    .await?)
}

/// The orders of a shop per day for the last `days` days, oldest first.
pub async fn timeline(
    a: &veyndo_core::State,
    tenant: &str,
    days: i64,
) -> Result<Vec<veyndo_shop::store::operator_metrics::Day>> {
    Ok(sqlx::query_as!(
        veyndo_shop::store::operator_metrics::Day,
        r#"SELECT d::date::text AS "day!",count(o.id) AS "orders!" FROM generate_series(current_date-($2::integer-1)*interval '1 day',current_date,interval '1 day') d LEFT JOIN orders o ON o.tenant=$1 AND o.created_at>=d AND o.created_at<d+interval '1 day' GROUP BY d ORDER BY d"#,
        tenant,
        days as i32
    )
    .fetch_all(&a.db)
    .await?)
}

/// The newest thirty order documents without their cart token.
pub async fn recent(a: &veyndo_core::State, t: &str) -> Result<Vec<serde_json::Value>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT data #- '{cart,token}' AS "data!" FROM orders WHERE tenant=$1 ORDER BY created_at DESC LIMIT 30"#,
        t
    )
    .fetch_all(&a.db)
    .await?)
}

/// The validated business identity of a shop's receipts.
pub async fn receipt_identity(
    a: &veyndo_core::State,
    tenant: &str,
) -> Result<Option<serde_json::Value>> {
    Ok(
        sqlx::query_scalar!("SELECT data FROM receipt_settings WHERE tenant=$1", tenant)
            .fetch_optional(&a.db)
            .await?,
    )
}

/// An order found by what a person calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linked {
    pub order: String,
    pub number: String,
}

/// The one order a buyer or merchant names by its number or id; `None` when none or several match.
/// The first condition repeats the expression of the `order_search_text` index, which finds the candidates.
pub async fn find_by_reference(
    conn: &mut PgConnection,
    tenant: &str,
    reference: &str,
) -> Result<Option<Linked>> {
    let reference = reference.trim();
    if reference.is_empty() {
        return Ok(None);
    }
    let mut found = sqlx::query!(
        r#"SELECT id, coalesce(data->>'orderNumber', id) AS "number!" FROM orders
           WHERE tenant=$1 AND lower(coalesce(data->>'orderNumber','')||' '||coalesce(data->'orderCustomer'->>'email','')||' '||coalesce(data->'orderCustomer'->>'name','')||' '||coalesce(data->'orderCustomer'->>'firstName','')||' '||coalesce(data->'orderCustomer'->>'lastName','')||' '||coalesce(data->'billingAddress'->>'name',''))
                 LIKE '%'||replace(replace(replace(lower($2::text),'\','\\'),'%','\%'),'_','\_')||'%'
             AND lower(data->>'orderNumber')=lower($2)
           UNION SELECT id, coalesce(data->>'orderNumber', id) FROM orders WHERE tenant=$1 AND id=$2
           LIMIT 2"#,
        tenant,
        reference
    )
    .fetch_all(conn)
    .await?;
    if found.len() > 1 {
        return Ok(None);
    }
    Ok(found.pop().map(|row| Linked {
        order: row.id.unwrap_or_default(),
        number: row.number,
    }))
}

/// Who bought an order, as the server recorded it.
pub struct RecordedBuyer {
    pub tenant: String,
    pub order: String,
    pub company: Option<String>,
    pub account: Option<String>,
    pub cart: Option<String>,
}

impl RecordedBuyer {
    /// The reference agreements name this buyer by.
    pub fn reference(&self) -> Option<String> {
        PartyRef::buyer(
            &self.tenant,
            self.company.as_deref(),
            self.account.as_deref(),
            self.cart.as_deref(),
        )
        .map(|buyer| buyer.reference())
    }
}

/// The recorded buyers of these orders; an order that does not exist is left out.
pub async fn recorded_buyers(
    conn: &mut PgConnection,
    tenants: &[String],
    ids: &[String],
) -> Result<Vec<RecordedBuyer>> {
    Ok(sqlx::query_as!(
        RecordedBuyer,
        r#"SELECT o.tenant AS "tenant!", o.id AS "order!", o.data->'b2b'->>'companyId' AS company,
                  o.data->'orderCustomer'->>'customerId' AS account, o.data->'cart'->>'id' AS cart
           FROM orders o
           JOIN unnest($1::text[], $2::text[]) AS p(tenant, id) ON o.tenant = p.tenant AND o.id = p.id"#,
        tenants,
        ids
    )
    .fetch_all(conn)
    .await?)
}

/// Subset of `(tenant, order_id)` pairs that currently exist in `orders`.
pub async fn existing_pairs(
    conn: &mut PgConnection,
    tenants: &[String],
    ids: &[String],
) -> Result<Vec<(String, String)>> {
    if tenants.is_empty() || ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query!(
        r#"SELECT o.tenant AS "tenant!", o.id AS "id!"
           FROM orders o
           JOIN unnest($1::text[], $2::text[]) AS p(tenant, id)
             ON o.tenant = p.tenant AND o.id = p.id"#,
        tenants,
        ids
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| (r.tenant, r.id))
    .collect())
}

/// The order ids and order numbers among `ids`.
pub async fn known(conn: &mut PgConnection, tenant: &str, ids: &[String]) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id AS "id!" FROM orders WHERE tenant=$1 AND id=ANY($2) UNION SELECT data->>'orderNumber' FROM orders WHERE tenant=$1 AND data->>'orderNumber'=ANY($2)"#,
        tenant,
        ids
    )
    .fetch_all(conn)
    .await?)
}
