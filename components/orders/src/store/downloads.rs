//! The downloadable files of paid orders: a customer's list, and one file for its customer or its guest cart. Columns checked at compile time.
use crate::ports::accounts;
use serde_json::Value;
use veyndo_core::{Result, State};

/// A file of one of the customer's orders.
pub struct OwnedDownload {
    pub id: String,
    pub title: Value,
    pub filename: String,
    pub order_id: String,
    /// The product the file belongs to.
    pub product_id: String,
    /// The order, which decides whether its payment unlocks the file.
    pub data: Value,
}

/// The files of the customer's orders, newest order first (at most 200).
pub async fn owned(a: &State, tenant: &str, email: &str) -> Result<Vec<OwnedDownload>> {
    let Some(customer) = accounts()?.id_by_email(a, tenant, email).await? else {
        return Ok(Vec::new());
    };
    Ok(sqlx::query_as!(
        OwnedDownload,
        r#"SELECT a.id,a.title,a.filename,a.product_id,o.id AS order_id,o.data FROM order_downloads d JOIN product_assets a ON a.tenant=d.tenant AND a.id=d.asset_id JOIN orders o ON o.tenant=d.tenant AND o.id=d.order_id WHERE d.tenant=$1 AND (o.data->'orderCustomer'->>'customerId')=$2 ORDER BY o.created_at DESC LIMIT 200"#,
        tenant,
        customer
    )
    .fetch_all(&a.db)
    .await?)
}

/// One file with the order it belongs to.
pub struct DownloadFile {
    pub mime: String,
    pub filename: String,
    pub content: Vec<u8>,
    /// The product the file belongs to.
    pub product_id: String,
    pub data: Value,
}

/// One file of an order without its bytes, for object delivery.
pub struct DownloadObject {
    pub mime: String,
    pub filename: String,
    pub digest: String,
    pub object_key: Option<String>,
    /// The product the file belongs to.
    pub product_id: String,
    pub data: Value,
}

/// [`file`] without the bytes: the same ownership predicate, for a signed object URL.
pub async fn file_object(
    a: &State,
    tenant: &str,
    email: Option<&str>,
    order: &str,
    asset: &str,
    cart_token: &str,
) -> Result<Option<DownloadObject>> {
    let customer = match email {
        Some(email) => accounts()?.id_by_email(a, tenant, email).await?,
        None => None,
    };
    let guest_ok = if !cart_token.is_empty() {
        if let Some(cart_id) =
            crate::store::payment_ledger::order_cart_id(&a.db, tenant, order).await?
        {
            crate::ports::carts()?
                .is_storefront_guest_token(a, tenant, &cart_id, cart_token)
                .await?
        } else {
            false
        }
    } else {
        false
    };
    Ok(sqlx::query_as!(
        DownloadObject,
        r#"SELECT a.mime,a.filename,a.digest,a.object_key,a.product_id,o.data
           FROM order_downloads d
           JOIN product_assets a ON a.tenant=d.tenant AND a.id=d.asset_id
           JOIN orders o ON o.tenant=d.tenant AND o.id=d.order_id
           WHERE d.tenant=$1 AND d.order_id=$3 AND d.asset_id=$4
             AND (($2::text IS NOT NULL AND (o.data->'orderCustomer'->>'customerId')=$2) OR $5)"#,
        tenant,
        customer,
        order,
        asset,
        guest_ok
    )
    .fetch_optional(&a.db)
    .await?)
}

/// One file of an order, for the signed-in customer (`email`) or the order's own guest cart (`cart_token`).
pub async fn file(
    a: &State,
    tenant: &str,
    email: Option<&str>,
    order: &str,
    asset: &str,
    cart_token: &str,
) -> Result<Option<DownloadFile>> {
    // The signed-in email resolves its tenant-owned stable account ID (`$2`); a guest has none.
    let customer = match email {
        Some(email) => accounts()?.id_by_email(a, tenant, email).await?,
        None => None,
    };
    let guest_ok = if !cart_token.is_empty() {
        if let Some(cart_id) =
            crate::store::payment_ledger::order_cart_id(&a.db, tenant, order).await?
        {
            crate::ports::carts()?
                .is_storefront_guest_token(a, tenant, &cart_id, cart_token)
                .await?
        } else {
            false
        }
    } else {
        false
    };
    Ok(sqlx::query_as!(
        DownloadFile,
        r#"SELECT a.mime,a.filename,a.content,a.product_id,o.data
           FROM order_downloads d
           JOIN product_assets a ON a.tenant=d.tenant AND a.id=d.asset_id
           JOIN orders o ON o.tenant=d.tenant AND o.id=d.order_id
           WHERE d.tenant=$1 AND d.order_id=$3 AND d.asset_id=$4
             AND (($2::text IS NOT NULL AND (o.data->'orderCustomer'->>'customerId')=$2) OR $5)"#,
        tenant,
        customer,
        order,
        asset,
        guest_ok
    )
    .fetch_optional(&a.db)
    .await?)
}
