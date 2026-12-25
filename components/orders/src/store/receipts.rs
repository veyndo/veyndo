//! Idempotent immutable invoices/delivery notes with transactional per-shop number ranges.
use crate::domain::order_patches::strip_cart_token;
use crate::domain::receipt_text::PRINT;
use crate::ports::Payments;
use crate::service::older_orders::{self, Reader};
use crate::store::company;
use crate::types::events::ReceiptCreated;
use crate::types::order_document::OrderControl;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::document_slot::field;
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, hash, uid};

/// The receipts issued for an order, newest first.
pub async fn list(a: &State, t: &str, id: &str) -> Result<Value> {
    let rows = sqlx::query_as!(
        ListedReceipt,
        r#"SELECT id,kind,number,locale,created_at::text AS "created!" FROM order_receipts WHERE tenant=$1 AND order_id=$2 ORDER BY created_at DESC LIMIT 100"#,
        t,
        id
    )
    .fetch_all(&a.db)
    .await?;
    Ok(
        json!({"elements":rows.iter().map(|r|json!({"id":r.id,"kind":r.kind,"number":r.number,"locale":r.locale,"createdAt":r.created,"pdfPath":format!("/api/merchant/receipts/{}/pdf",r.id)})).collect::<Vec<_>>() }),
    )
}

/// One issued receipt of an order, as the receipt list shows it; columns checked at compile time.
struct ListedReceipt {
    id: String,
    kind: String,
    number: String,
    locale: String,
    created: String,
}
/// The parts of an original invoice a cancellation repeats.
#[derive(Deserialize, Default)]
#[serde(default)]
struct OriginalInvoice {
    seller: Value,
    order: Value,
    number: Value,
    print: Value,
}

/// A receipt request: its idempotency key, kind, language, the order revision it was shown and what it refers to.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReceiptRequest {
    #[serde(deserialize_with = "lenient")]
    request_key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    locale: Option<String>,
    reference_id: Value,
    delivery_index: Value,
    revision: Value,
}

/// Issues one immutable receipt for the order, or returns the one the request key already issued.
pub async fn create(
    payments: &dyn Payments,
    a: &State,
    h: &RequestContext,
    t: &str,
    id: &str,
    v: &Value,
) -> Result<Value> {
    let input: ReceiptRequest = view(v);
    let key = input
        .request_key
        .as_deref()
        .or_else(|| header(h, "idempotency-key"))
        .filter(|s| (8..=128).contains(&s.len()))
        .ok_or(bad("requestKey must contain 8..128 characters"))?;
    let kind = input
        .kind
        .as_deref()
        .filter(|s| ["invoice", "delivery_note", "cancellation"].contains(s))
        .ok_or(bad("Invalid receipt kind"))?;
    let locale = input.locale.as_deref().unwrap_or("en");
    if !["en", "de", "fr", "es"].contains(&locale) {
        return Err(bad("Unsupported receipt locale"));
    }
    // Preserve existing whole-order retry identities across deployment. Package
    // selection is additive and must never alias a historical whole-order note.
    let reference = if v.get("deliveryIndex").is_some() {
        json!({"reference":input.reference_id,"deliveryIndex":input.delivery_index})
    } else {
        input.reference_id.clone()
    };
    let fingerprint = hash(&format!(
        "{id}:{kind}:{locale}:{}:{}",
        input.revision, reference
    ));
    let mut tx = a.db.begin().await?;
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
        format!("receipt:{t}:{key}")
    )
    .execute(&mut *tx)
    .await?;
    if let Some(r) = sqlx::query!(
        "SELECT id,number,fingerprint FROM order_receipts WHERE tenant=$1 AND request_key=$2",
        t,
        key
    )
    .fetch_optional(&mut *tx)
    .await?
    {
        if r.fingerprint != fingerprint {
            return Err(conflict("Receipt request key reused"));
        }
        return Ok(json!({"id":r.id,"number":r.number}));
    }
    let r=sqlx::query!(r#"SELECT data #- '{cart,token}' AS "data!",created_at::text AS created FROM orders WHERE tenant=$1 AND id=$2 FOR UPDATE"#, t, id).fetch_optional(&mut *tx).await?.ok_or(Error(StatusCode::NOT_FOUND,"Order not found".into()))?;
    let mut order: Value = r.data;
    older_orders::complete(&mut tx, t, &mut order, Reader::Merchant).await?;
    let control: OrderControl = view(&order);
    if !control.historical_import.is_null() {
        return Err(conflict(
            "Historical invoices must be imported as original documents; no new invoice may be issued",
        ));
    }
    if control.revision != input.revision {
        return Err(conflict("Order revision changed"));
    }
    let package = if let Some(index) = v.get("deliveryIndex") {
        if kind != "delivery_note" {
            return Err(bad("Only delivery notes select a package"));
        }
        let index = index
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(bad("Invalid delivery note package"))?;
        Some(
            control
                .deliveries
                .as_array()
                .and_then(|v| v.get(index))
                .ok_or(bad("Delivery note package unavailable"))?
                .clone(),
        )
    } else {
        None
    };
    let seller = company::seller(
        &mut tx,
        t,
        control.sales_channel_id.as_str().unwrap_or("default"),
    )
    .await?;
    let reference = if kind == "cancellation" {
        let ref_id = input
            .reference_id
            .as_str()
            .ok_or(bad("Original invoice reference required"))?;
        let original:Value=sqlx::query_scalar!("SELECT snapshot FROM order_receipts WHERE tenant=$1 AND order_id=$2 AND id=$3 AND kind='invoice'", t, id, ref_id).fetch_optional(&mut *tx).await?.ok_or(bad("Original invoice unavailable"))?;
        let exists:bool=sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM order_receipts WHERE tenant=$1 AND snapshot->>'referenceId'=$2 AND kind='cancellation') AS "exists!""#, t, ref_id).fetch_one(&mut *tx).await?;
        if exists {
            return Err(conflict("Invoice already cancelled"));
        }
        Some(view::<OriginalInvoice>(&original))
    } else {
        None
    };
    // A single original invoice per order; cancellation does not initiate a provider refund.
    if kind == "invoice" {
        let exists:bool=sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM order_receipts WHERE tenant=$1 AND order_id=$2 AND kind='invoice') AS "exists!""#, t, id).fetch_one(&mut *tx).await?;
        if exists {
            return Err(conflict("Invoice already exists"));
        }
    }
    let payment_instructions = if kind == "invoice" {
        payments.document_instructions(&mut tx, t, &order).await?
    } else {
        None
    };
    let number:i64=sqlx::query_scalar!(r#"INSERT INTO receipt_counters(tenant,kind,next_number) VALUES($1,$2,2) ON CONFLICT(tenant,kind) DO UPDATE SET next_number=receipt_counters.next_number+1 RETURNING next_number-1 AS "number!""#, t, kind).fetch_one(&mut *tx).await?;
    let prefix = match kind {
        "invoice" => "INV",
        "delivery_note" => "DEL",
        _ => "CAN",
    };
    let number = format!("{prefix}-{number:08}");
    let receipt = uid();
    // A cancellation takes back exactly what its invoice said.
    let print = reference.as_ref().map_or(json!(PRINT), |s| s.print.clone());
    let mut snapshot = json!({"print":print,"number":number,"kind":kind,"locale":locale,"seller":if let Some(ref original)=reference{original.seller.clone()}else{seller},"order":if let Some(ref original)=reference{original.order.clone()}else{order.clone()},"issuedAt":sqlx::query_scalar!("SELECT economic_now()::text").fetch_one(&mut *tx).await?,"referenceId":input.reference_id,"referenceNumber":reference.map(|s|s.number.clone())});
    complete_snapshot(
        &mut snapshot,
        payment_instructions,
        package.map(|delivery| (&input.delivery_index, delivery)),
    )?;
    sqlx::query!("INSERT INTO order_receipts(id,tenant,order_id,kind,number,locale,snapshot,request_key,fingerprint) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)", receipt, t, id, kind, number, locale, snapshot, key, fingerprint).execute(&mut *tx).await?;
    sqlx::query!(
        "INSERT INTO order_activity(tenant,order_id,actor,kind,data) VALUES($1,$2,$3,'receipt',$4)",
        t,
        id,
        header(h, "x-rac-user").unwrap(),
        json!({"id":receipt,"number":number,"kind":kind})
    )
    .execute(&mut *tx)
    .await?;
    let created = ReceiptCreated {
        order_id: id,
        document_id: &receipt,
        kind,
    };
    veyndo_core::events::emit(&mut *tx, t, &created).await?;
    tx.commit().await?;
    Ok(
        json!({"id":receipt,"number":number,"pdfPath":format!("/api/merchant/receipts/{receipt}/pdf")}),
    )
}

/// The transfer instructions an invoice prints.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstructedReceipt {
    payment_instructions: Value,
}

/// The delivery a delivery note covers.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PackageReceipt<'a> {
    delivery_index: &'a Value,
    delivery: Value,
}

/// Adds the transfer instructions an invoice prints and the delivery a delivery note covers to the receipt snapshot.
fn complete_snapshot(
    snapshot: &mut Value,
    instructions: Option<Value>,
    package: Option<(&Value, Value)>,
) -> Result<()> {
    if let Some(payment_instructions) = instructions {
        merge(
            &mut *snapshot,
            InstructedReceipt {
                payment_instructions,
            },
        )?;
    }
    if let Some((delivery_index, delivery)) = package {
        merge(
            snapshot,
            PackageReceipt {
                delivery_index,
                delivery,
            },
        )?;
    }
    Ok(())
}

/// The frozen snapshot of a receipt and, for an imported original, its stored document.
pub async fn stored(a: &State, t: &str, id: &str) -> Result<(Value, Option<Vec<u8>>)> {
    let r = sqlx::query!(
        "SELECT snapshot,content FROM order_receipts WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_optional(&a.db)
    .await?
    .ok_or(Error(StatusCode::NOT_FOUND, "Receipt not found".into()))?;
    Ok((r.snapshot, r.content))
}

/// Scoped immutable document export for separately consented adapters; never creates a new fiscal document.
pub async fn snapshot(a: &State, t: &str, order: &str, id: &str) -> Result<Value> {
    let mut v: Value = sqlx::query_scalar!(
        "SELECT snapshot FROM order_receipts WHERE tenant=$1 AND order_id=$2 AND id=$3",
        t,
        order,
        id
    )
    .fetch_optional(&a.db)
    .await?
    .ok_or(Error(
        StatusCode::NOT_FOUND,
        "Issued receipt not found for this order".into(),
    ))?;
    strip_cart_token(field(&mut v, "order")?)?;
    Ok(v)
}

/// The stored snapshot of one receipt of an order, as the document renderer receives it.
pub async fn stored_snapshot(a: &State, t: &str, order: &str, id: &str) -> Result<Value> {
    sqlx::query_scalar!(
        "SELECT snapshot FROM order_receipts WHERE tenant=$1 AND order_id=$2 AND id=$3",
        t,
        order,
        id
    )
    .fetch_optional(&a.db)
    .await?
    .ok_or(Error(StatusCode::NOT_FOUND, "Receipt not found".into()))
}

/// The current revision of the shop's receipt settings.
pub async fn settings_revision(a: &State, t: &str) -> Result<i64> {
    Ok(
        sqlx::query_scalar!("SELECT revision FROM receipt_settings WHERE tenant=$1", t)
            .fetch_one(&a.db)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    use super::{InstructedReceipt, PackageReceipt};
    use serde_json::json;
    use veyndo_core::document::merge;

    /// The typed receipt snapshot patches write exactly what the indexed assignments wrote.
    #[test]
    fn typed_receipt_patches_match_the_indexed_writes() {
        let base = json!({"number":"INV-00000001","kind":"invoice","order":{"id":"o1"}});
        let mut indexed = base.clone();
        indexed["paymentInstructions"] = json!({"iban":"DE00"});
        indexed["deliveryIndex"] = json!(1);
        indexed["delivery"] = json!({"positions":[]});
        let mut typed = base.clone();
        merge(
            &mut typed,
            InstructedReceipt {
                payment_instructions: json!({"iban":"DE00"}),
            },
        )
        .unwrap();
        merge(
            &mut typed,
            PackageReceipt {
                delivery_index: &json!(1),
                delivery: json!({"positions":[]}),
            },
        )
        .unwrap();
        assert_eq!(typed, indexed);
    }
}
