//! Customer reads for the shop component's operator views and settings guards: counts and customer group references, and
//! which names and numbers of a text belong to customers before the text leaves the shop.
use sqlx::PgConnection;
use std::collections::BTreeSet;
use veyndo_core::document_release::name_keys;
use veyndo_core::{Result, State};

/// Customers of all shops outside `excluded`.
pub async fn count_outside(conn: &mut PgConnection, excluded: &[String]) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM customers WHERE NOT (tenant=ANY($1))"#,
        excluded
    )
    .fetch_one(conn)
    .await?)
}

/// Customers per shop among `tenants`; shops without customers are left out.
pub async fn count_by_shop(a: &State, tenants: &[String]) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT tenant,count(*) AS "count!" FROM customers WHERE tenant=ANY($1) GROUP BY tenant"#,
        tenants
    )
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(|r| (r.tenant, r.count))
    .collect())
}

/// Whether a customer of the shop belongs to a group outside `groups`.
pub async fn outside_groups(tx: &mut PgConnection, t: &str, groups: &[String]) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM customers WHERE tenant=$1 AND NOT(group_name=ANY($2))) AS "used!""#,
        t,
        groups
    )
    .fetch_one(tx)
    .await?)
}

/// What these customers are called, by their ID: their name, or their address where they gave none.
pub async fn names(
    conn: &mut PgConnection,
    t: &str,
    ids: &[String],
) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT id AS "id!", coalesce(nullif(concat_ws(' ', profile->>'firstName', profile->>'lastName'),''),
                  nullif(profile->>'name',''), email) AS "name!"
           FROM customers WHERE tenant=$1 AND id=ANY($2)"#,
        t,
        ids
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name))
    .collect())
}

/// Customers one statement reads while names are compared.
const NAMED: i64 = 5000;

/// The names among `names` that a customer, a customer's address or their company has. Names are compared in the forms
/// `name_keys` gives them, which no collation of the database knows, so the shop's names are read page by page.
pub async fn named(
    conn: &mut PgConnection,
    t: &str,
    names: &BTreeSet<String>,
) -> Result<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    let mut after = (String::new(), String::new());
    while !names.is_empty() {
        let rows = sqlx::query!(
            r#"
            SELECT email AS "email!", id AS "id!", name, first, last, company FROM (
                SELECT email, '' AS id, profile->>'name' AS name, profile->>'firstName' AS first,
                    profile->>'lastName' AS last, company FROM customers WHERE tenant=$1
                UNION ALL
                SELECT email, id, data->>'name', data->>'firstName', data->>'lastName', data->>'company'
                FROM customer_addresses WHERE tenant=$1
            ) people WHERE (email,id)>($2,$3) ORDER BY email,id LIMIT $4
            "#,
            t,
            after.0,
            after.1,
            NAMED
        )
        .fetch_all(&mut *conn)
        .await?;
        for row in &rows {
            let part = |text: &Option<String>| text.clone().unwrap_or_default();
            let whole = format!("{} {}", part(&row.first), part(&row.last));
            let turned = format!("{} {}", part(&row.last), part(&row.first));
            for name in [part(&row.name), whole, turned, part(&row.company)] {
                let known = name_keys(&name).into_iter();
                found.extend(known.filter(|key| names.contains(key)));
            }
        }
        let Some(last) = rows.last().filter(|_| rows.len() as i64 == NAMED) else {
            break;
        };
        after = (last.email.clone(), last.id.clone());
    }
    Ok(found)
}

/// The ids and customer numbers among `ids`.
pub async fn known(conn: &mut PgConnection, t: &str, ids: &[String]) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT id AS "id!" FROM customers WHERE tenant=$1 AND id=ANY($2) UNION SELECT customer_number FROM customers WHERE tenant=$1 AND customer_number=ANY($2)"#,
        t,
        ids
    )
    .fetch_all(conn)
    .await?)
}
