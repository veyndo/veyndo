//! Order-exchange page reads: orders by ID, external reference, state, number and time window with offset paging, for protocol adapters such as onX.
use serde_json::Value;
use veyndo_core::{Result, State};

/// The filters an exchange protocol pages orders by; empty lists and `None` bounds do not filter.
/// Times are RFC 3339 texts the adapter validated.
#[derive(Default)]
pub struct ExchangeFilter {
    pub ids: Vec<String>,
    pub external_ids: Vec<String>,
    pub states: Vec<String>,
    pub numbers: Vec<String>,
    pub created_min: Option<String>,
    pub created_max: Option<String>,
    pub updated_min: Option<String>,
    pub updated_max: Option<String>,
    pub sort: ExchangeSort,
    pub limit: i64,
    pub offset: i64,
}

/// The order of an exchange page.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum ExchangeSort {
    CreatedAsc,
    #[default]
    CreatedDesc,
    UpdatedAsc,
    UpdatedDesc,
}

/// One order of an exchange page: the stored document without the cart token and its times.
pub struct ExchangeOrder {
    pub data: Value,
    pub created: String,
    pub updated: String,
}

/// One page of the shop's orders; an order's update time is its latest activity, else its creation.
pub async fn page(a: &State, t: &str, f: &ExchangeFilter) -> Result<Vec<ExchangeOrder>> {
    let sort = match f.sort {
        ExchangeSort::CreatedAsc => 0,
        ExchangeSort::CreatedDesc => 1,
        ExchangeSort::UpdatedAsc => 2,
        ExchangeSort::UpdatedDesc => 3,
    };
    Ok(sqlx::query_as!(
        ExchangeOrder,
        r#"WITH page AS (
            SELECT o.id,o.data #- '{cart,token}' AS data,o.created_at,
                   coalesce((SELECT max(x.created_at) FROM order_activity x WHERE x.tenant=o.tenant AND x.order_id=o.id),o.created_at) AS updated_at
            FROM orders o
            WHERE o.tenant=$1
              AND (cardinality($2::text[])=0 OR o.id=ANY($2))
              AND (cardinality($3::text[])=0 OR o.data->'external'->>'orderId'=ANY($3))
              AND (cardinality($4::text[])=0 OR o.data->>'state'=ANY($4))
              AND (cardinality($5::text[])=0 OR o.data->>'orderNumber'=ANY($5))
              AND ($6::text IS NULL OR o.created_at>=$6::text::timestamptz)
              AND ($7::text IS NULL OR o.created_at<=$7::text::timestamptz))
        SELECT data AS "data!",to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS "created!",to_char(updated_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS "updated!"
        FROM page
        WHERE ($8::text IS NULL OR updated_at>=$8::text::timestamptz) AND ($9::text IS NULL OR updated_at<=$9::text::timestamptz)
        ORDER BY CASE WHEN $10=0 THEN created_at END ASC,CASE WHEN $10=1 THEN created_at END DESC,
                 CASE WHEN $10=2 THEN updated_at END ASC,CASE WHEN $10=3 THEN updated_at END DESC,id
        LIMIT $11 OFFSET $12"#,
        t,
        &f.ids,
        &f.external_ids,
        &f.states,
        &f.numbers,
        f.created_min.as_deref(),
        f.created_max.as_deref(),
        f.updated_min.as_deref(),
        f.updated_max.as_deref(),
        sort,
        f.limit,
        f.offset
    )
    .fetch_all(&a.db)
    .await?)
}
