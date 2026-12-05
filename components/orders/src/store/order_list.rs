//! Parameter-bound global order filters and stable tuple cursors; query text never becomes SQL.
use crate::types::list_criteria::Criteria;
use sqlx::postgres::PgRow;
use sqlx::{Postgres, QueryBuilder};
use veyndo_core::{Result, State};

/// The order-side search text exactly as the `order_search_text` index (orders/0006) stores it.
const SEARCH_TEXT: &str = "lower(coalesce(x.data->>'orderNumber','')||' '||coalesce(x.data->'orderCustomer'->>'email','')||' '||coalesce(x.data->'orderCustomer'->>'name','')||' '||coalesce(x.data->'orderCustomer'->>'firstName','')||' '||coalesce(x.data->'orderCustomer'->>'lastName','')||' '||coalesce(x.data->'billingAddress'->>'name',''))";

/// One page plus one row; `extensions` appends the predicate of admitted app filters.
pub async fn rows(
    a: &State,
    t: &str,
    c: &Criteria,
    n: i64,
    extensions: &(dyn Fn(&mut QueryBuilder<Postgres>) + Sync),
) -> Result<Vec<PgRow>> {
    let (sort, direction) = c.sort_for("orders")?;
    let mut q = QueryBuilder::<Postgres>::new(
        "SELECT o.data #- '{cart,token}' AS data,o.custom,o.created_at::text AS created,coalesce(o.data->'orderCustomer'->>'email',c.data->>'email') AS email FROM orders o JOIN carts c ON c.tenant=o.tenant AND c.id=o.cart_id WHERE o.tenant=",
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
    let customer = "coalesce(o.data->'orderCustomer'->>'email',c.data->>'email','')||' '||coalesce(o.data->'orderCustomer'->>'name','')||' '||coalesce(o.data->'orderCustomer'->>'firstName','')||' '||coalesce(o.data->'orderCustomer'->>'lastName','')||' '||coalesce(o.data->'billingAddress'->>'name','')";
    // Text filters first narrow the orders through the `order_search_text` trigram index, plus the
    // orders without an order email (their email falls back to the cart, which the index cannot
    // see); the exact `strpos` predicates below still decide, so the result is unchanged.
    for text in [&c.query, &c.customer] {
        if !text.is_empty() {
            // Lower-casing in SQL keeps the pattern identical to the `lower()` of the exact predicate.
            // Uncorrelated (bound tenant) and collected into one array first, so PostgreSQL reads
            // the candidates by primary key instead of scanning every order to join them.
            q.push(" AND o.id=ANY(ARRAY(SELECT x.id FROM orders x WHERE x.tenant=")
                .push_bind(t.to_string())
                .push(format!(" AND {SEARCH_TEXT} LIKE '%'||replace(replace(replace(lower("))
                .push_bind(text.clone())
                .push("),'\\','\\\\'),'%','\\%'),'_','\\_')||'%' UNION ALL SELECT x.id FROM orders x WHERE x.tenant=")
                .push_bind(t.to_string())
                .push(" AND (x.data->'orderCustomer'->>'email') IS NULL))");
        }
    }
    if !c.query.is_empty() {
        q.push(format!(
            " AND strpos(lower(coalesce(o.data->>'orderNumber','')||' '||{customer}),lower("
        ))
        .push_bind(c.query.clone())
        .push("))>0");
    }
    if !c.customer.is_empty() {
        q.push(format!(" AND strpos(lower({customer}),lower("))
            .push_bind(c.customer.clone())
            .push("))>0");
    }
    for (value, field) in [
        (&c.state, "o.data->>'state'"),
        (&c.payment_state, "o.data->'payment'->>'state'"),
        (
            &c.channel_id,
            "coalesce(o.data->>'salesChannelId',c.data->>'salesChannel','default')",
        ),
    ] {
        if !value.is_empty() {
            q.push(format!(" AND {field}=")).push_bind(value.clone());
        }
    }
    if !c.delivery_state.is_empty() {
        q.push(" AND EXISTS(SELECT 1 FROM jsonb_array_elements(o.data->'deliveries') d WHERE d->>'state'=").push_bind(c.delivery_state.clone()).push(")");
    }
    if let Some(from) = &c.from {
        q.push(" AND o.created_at>=")
            .push_bind(format!("{from}T00:00:00Z"))
            .push("::timestamptz");
    }
    if let Some(to) = &c.to {
        q.push(" AND o.created_at<(")
            .push_bind(format!("{to}T00:00:00Z"))
            .push("::timestamptz+interval '1 day')");
    }
    extensions(&mut q);
    q.push(format!(
        " ORDER BY {sort} {direction},o.id {direction} LIMIT "
    ))
    .push_bind(n + 1);
    Ok(q.build().fetch_all(&a.db).await?)
}
