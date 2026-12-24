//! Lookups in the global language registry for components below the shop.
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::Result;

/// The ID of a registered locale.
pub async fn id_of(conn: &mut PgConnection, locale: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar!("SELECT id FROM languages WHERE locale=$1", locale)
            .fetch_optional(conn)
            .await?,
    )
}

/// Every registered locale by the ID texts of this installation are stored under.
pub async fn registered(conn: &mut PgConnection) -> Result<BTreeMap<String, String>> {
    let rows = sqlx::query!("SELECT id,locale FROM languages")
        .fetch_all(conn)
        .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.locale)).collect())
}

/// Every registered locale, a parent before its variants.
pub async fn all(conn: &mut PgConnection) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar!("SELECT locale FROM languages ORDER BY length(locale),locale")
            .fetch_all(conn)
            .await?,
    )
}
