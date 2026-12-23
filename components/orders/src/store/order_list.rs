//! Parameter-bound global order filters and stable tuple cursors; query text never becomes SQL.
use crate::types::list_criteria::Criteria;
use serde_json::Value;
use sqlx::{Postgres, QueryBuilder, Row};
use veyndo_core::{Result, State};

/// The order-side search text exactly as the `order_search_text` index (orders/0006) stores it.
const SEARCH_TEXT: &str = "lower(coalesce(x.data->>'orderNumber','')||' '||coalesce(x.data->'orderCustomer'->>'email','')||' '||coalesce(x.data->'orderCustomer'->>'name','')||' '||coalesce(x.data->'orderCustomer'->>'firstName','')||' '||coalesce(x.data->'orderCustomer'->>'lastName','')||' '||coalesce(x.data->'billingAddress'->>'name',''))";

/// Projected row returned by `rows`, with legacy missing email backfilled via checkout's `OrderCarts` port.
pub struct OrderRow {
    pub data: Value,
    pub custom: Option<Value>,
    pub created: String,
    pub email: Option<String>,
}

/// Legacy orders missing `orderCustomer.email` fall back to the cart email via the `order_without_email` index.
async fn cart_email_filters(
    a: &State,
    t: &str,
    c: &Criteria,
) -> Result<(Option<Vec<String>>, Option<Vec<String>>)> {
    if c.query.is_empty() && c.customer.is_empty() {
        return Ok((None, None));
    }
    let legacy_cart_ids: Vec<String> = sqlx::query_scalar!(
        "SELECT DISTINCT cart_id FROM orders WHERE tenant=$1 AND (data->'orderCustomer'->>'email') IS NULL",
        t
    )
    .fetch_all(&a.db)
    .await?;
    let legacy_emails = if legacy_cart_ids.is_empty() {
        Vec::new()
    } else {
        crate::ports::carts()?
            .emails_of(a, t, &legacy_cart_ids)
            .await?
    };
    let matching = |needle: &str| {
        let lower = needle.to_lowercase();
        legacy_emails
            .iter()
            .filter(|(_, email)| {
                email
                    .as_deref()
                    .is_some_and(|e| e.to_lowercase().contains(&lower))
            })
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>()
    };
    Ok((
        (!c.query.is_empty()).then(|| matching(&c.query)),
        (!c.customer.is_empty()).then(|| matching(&c.customer)),
    ))
}

/// One page plus one row; `extensions` appends the predicate of admitted app filters.
pub async fn rows(
    a: &State,
    t: &str,
    c: &Criteria,
    n: i64,
    extensions: &(dyn Fn(&mut QueryBuilder<Postgres>) + Sync),
) -> Result<Vec<OrderRow>> {
    let (sort, direction) = c.sort_for("orders")?;
    let (query_carts, customer_carts) = cart_email_filters(a, t, c).await?;
    let channel_carts = if !c.channel_id.is_empty() {
        Some(
            crate::ports::carts()?
                .ids_in_sales_channel(a, t, &c.channel_id)
                .await?,
        )
    } else {
        None
    };
    let mut q = QueryBuilder::<Postgres>::new(
        "SELECT o.data #- '{cart,token}' AS data,o.custom,o.created_at::text AS created,o.cart_id,o.data->'orderCustomer'->>'email' AS email FROM orders o WHERE o.tenant=",
    );
    q.push_bind(t.to_string());
    if !c.after.is_empty() {
        q.push(format!(
            " AND ({sort},o.id) {} (SELECT {sort},o.id FROM orders o WHERE o.tenant=",
            if direction == "ASC" { ">" } else { "<" }
        ));
        q.push_bind(t.to_string())
            .push(" AND o.id=")
            .push_bind(c.after.clone())
            .push(")");
    }
    let customer = "coalesce(o.data->'orderCustomer'->>'email','')||' '||coalesce(o.data->'orderCustomer'->>'name','')||' '||coalesce(o.data->'orderCustomer'->>'firstName','')||' '||coalesce(o.data->'orderCustomer'->>'lastName','')||' '||coalesce(o.data->'billingAddress'->>'name','')";
    // Text filters first narrow the orders through the `order_search_text` trigram index, plus the
    // orders without an order email (their email falls back to the cart, which the index cannot
    // see); the exact `strpos` predicates below still decide, so the result is unchanged.
    for text in [&c.query, &c.customer] {
        if !text.is_empty() {
            q.push(" AND o.id=ANY(ARRAY(SELECT x.id FROM orders x WHERE x.tenant=")
                .push_bind(t.to_string())
                .push(format!(" AND {SEARCH_TEXT} LIKE '%'||replace(replace(replace(lower("))
                .push_bind(text.clone())
                .push("),'\\','\\\\'),'%','\\%'),'_','\\_')||'%' UNION ALL SELECT x.id FROM orders x WHERE x.tenant=")
                .push_bind(t.to_string())
                .push(" AND (x.data->'orderCustomer'->>'email') IS NULL))");
        }
    }
    if let Some(q_carts) = query_carts {
        q.push(format!(
            " AND (strpos(lower(coalesce(o.data->>'orderNumber','')||' '||{customer}),lower("
        ))
        .push_bind(c.query.clone())
        .push("))>0 OR (o.data->'orderCustomer'->>'email' IS NULL AND o.cart_id=ANY(")
        .push_bind(q_carts)
        .push(")))");
    }
    if let Some(cust_carts) = customer_carts {
        q.push(format!(" AND (strpos(lower({customer}),lower("))
            .push_bind(c.customer.clone())
            .push("))>0 OR (o.data->'orderCustomer'->>'email' IS NULL AND o.cart_id=ANY(")
            .push_bind(cust_carts)
            .push(")))");
    }
    for (value, field) in [
        (&c.state, "o.data->>'state'"),
        (&c.payment_state, "o.data->'payment'->>'state'"),
    ] {
        if !value.is_empty() {
            q.push(format!(" AND {field}=")).push_bind(value.clone());
        }
    }
    if let Some(ch_carts) = channel_carts {
        q.push(" AND (o.data->>'salesChannelId'=")
            .push_bind(c.channel_id.clone())
            .push(" OR (o.data->>'salesChannelId' IS NULL AND o.cart_id=ANY(")
            .push_bind(ch_carts)
            .push(")))");
    }
    if !c.delivery_state.is_empty() {
        q.push(" AND EXISTS(SELECT 1 FROM jsonb_array_elements(o.data->'deliveries') d WHERE d->>'state'=").push_bind(c.delivery_state.clone()).push(")");
    }
    let zone = if c.zone.is_empty() { "UTC" } else { &c.zone };
    if let Some(from) = &c.from {
        q.push(" AND o.created_at>=(")
            .push_bind(from.clone())
            .push("::timestamp AT TIME ZONE ")
            .push_bind(zone.to_owned())
            .push(")");
    }
    if let Some(to) = &c.to {
        q.push(" AND o.created_at<((")
            .push_bind(to.clone())
            .push("::timestamp+interval '1 day') AT TIME ZONE ")
            .push_bind(zone.to_owned())
            .push(")");
    }
    extensions(&mut q);
    q.push(format!(
        " ORDER BY {sort} {direction},o.id {direction} LIMIT "
    ))
    .push_bind(n + 1);
    let raw = q.build().fetch_all(&a.db).await?;
    let mut missing = Vec::new();
    for r in &raw {
        let email: Option<String> = r.try_get("email")?;
        if email.is_none() {
            missing.push(r.try_get::<String, _>("cart_id")?);
        }
    }
    let fallback: std::collections::HashMap<String, Option<String>> = if missing.is_empty() {
        std::collections::HashMap::new()
    } else {
        crate::ports::carts()?
            .emails_of(a, t, &missing)
            .await?
            .into_iter()
            .collect()
    };
    let mut out = Vec::with_capacity(raw.len());
    for r in raw {
        let cart_id: String = r.try_get("cart_id")?;
        let email = r
            .try_get::<Option<String>, _>("email")?
            .or_else(|| fallback.get(&cart_id).and_then(|e| e.clone()));
        out.push(OrderRow {
            data: r.try_get("data")?,
            custom: r.try_get("custom")?,
            created: r.try_get("created")?,
            email,
        });
    }
    Ok(out)
}
