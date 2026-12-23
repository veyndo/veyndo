//! The payment term of a purchase: the days its payment method grants, a company's own instead, and the date they end on.
use crate::ports::procurement;
use sqlx::PgConnection;
use veyndo_core::{RequestContext, Result};
use veyndo_shop::types::cart::StoredCart;
use veyndo_shop::types::settings::Payment;

/// Puts what the shop agreed with the company of a cart in place of its general terms.
pub(crate) async fn agreed(
    conn: &mut PgConnection,
    cart: &StoredCart,
    request: Option<&RequestContext>,
    methods: &mut [Payment],
) -> Result<()> {
    if let Some(port) = procurement::for_cart(cart, request)? {
        port.payment_terms(conn, cart, methods).await?;
    }
    Ok(())
}

/// The day a price is due by when it is agreed today, in UTC like every date of a quote.
pub(crate) async fn due_date(conn: &mut PgConnection, net_days: u16) -> Result<String> {
    Ok(sqlx::query_scalar!(
        r#"SELECT ((economic_now() AT TIME ZONE 'UTC')::date + $1::int)::text AS "day!""#,
        i32::from(net_days)
    )
    .fetch_one(conn)
    .await?)
}
