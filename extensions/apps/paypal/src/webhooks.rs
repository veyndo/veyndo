//! PayPal verifies webhook signatures before inbox insertion; provider reconciliation confirms monetary state.
use crate::adapter::account;
use crate::compatibility as paypal;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::Value;
use serde_json::json;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::hash;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::shop_scope::tenant;
use veyndo_payments::store::jobs::enqueue_tx;

/// Verifies a PayPal webhook signature, records the event once and schedules reconciliation of the attempt it names.
pub async fn webhook(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let c = account(&t)?;
    if c.webhook.is_empty() {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "PayPal webhook ID is not configured".into(),
        ));
    }
    let body = json!({"auth_algo":header(&h,"paypal-auth-algo").ok_or(bad("Signature header missing"))?,"cert_url":header(&h,"paypal-cert-url").ok_or(bad("Certificate header missing"))?,"transmission_id":header(&h,"paypal-transmission-id").ok_or(bad("Transmission header missing"))?,"transmission_sig":header(&h,"paypal-transmission-sig").ok_or(bad("Signature missing"))?,"transmission_time":header(&h,"paypal-transmission-time").ok_or(bad("Timestamp missing"))?,"webhook_id":c.webhook,"webhook_event":v});
    let checked = paypal::wire(
        &a,
        &t,
        reqwest::Method::POST,
        "/v1/notifications/verify-webhook-signature",
        "verify-webhook",
        Some(&body),
    )
    .await?;
    if checked["verification_status"] != "SUCCESS" {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Invalid payment webhook signature".into(),
        ));
    }
    let event = v["id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 100)
        .ok_or(bad("Event id missing"))?;
    let resource = &v["resource"];
    let order = resource["supplementary_data"]["related_ids"]["order_id"]
        .as_str()
        .or_else(|| resource["id"].as_str())
        .ok_or(bad("Provider order missing"))?;
    let mut tx = a.db.begin().await?;
    let attempt = sqlx::query_scalar::<_, String>(
        "SELECT id FROM payment_attempts WHERE tenant=$1 AND provider='paypal' AND (provider_order=$2 OR capture_id=$3)",
    )
    .bind(&t)
    .bind(order)
    .bind(refunded_capture(resource))
    .fetch_optional(&mut *tx)
    .await?;
    let mut kept = v.clone();
    if let (Some(id), Some(fields)) = (&attempt, kept.as_object_mut()) {
        // The erasure of a buyer finds the notice by the payment it is about.
        fields.insert("attemptId".into(), json!(id));
    }
    let fresh=sqlx::query("INSERT INTO payment_inbox(tenant,provider,event_id,data) VALUES($1,'paypal',$2,$3) ON CONFLICT DO NOTHING").bind(&t).bind(event).bind(&kept).execute(&mut *tx).await?.rows_affected();
    if fresh == 1
        && let Some(id) = attempt
    {
        enqueue_tx(
            &mut tx,
            &t,
            &id,
            "reconcile",
            &format!("webhook:{}", &hash(event)[..32]),
            &json!({}),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"accepted":true,"duplicate":fresh==0})))
}

/// The capture a refund notice belongs to: PayPal links it as the parent of the refund.
fn refunded_capture(resource: &Value) -> Option<&str> {
    resource["links"]
        .as_array()?
        .iter()
        .find(|link| link["rel"] == "up")?["href"]
        .as_str()?
        .split_once("/v2/payments/captures/")
        .map(|(_, id)| id)
        .filter(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
}

#[cfg(test)]
mod tests {
    use super::refunded_capture;
    use serde_json::json;

    #[test]
    fn a_refund_notice_names_its_capture_by_the_parent_link() {
        let base = "https://api.sandbox.paypal.com/v2/payments";
        let links = |up: String| json!({"id":"R-1","links":[{"rel":"self","href":format!("{base}/refunds/R-1")},{"rel":"up","href":up}]});
        let notice = links(format!("{base}/captures/CAP-1"));
        assert_eq!(refunded_capture(&notice), Some("CAP-1"));
        for wrong in [
            "/captures/CAP-1/refund",
            "/captures/",
            "/authorizations/CAP-1",
        ] {
            assert_eq!(refunded_capture(&links(format!("{base}{wrong}"))), None);
        }
        assert_eq!(refunded_capture(&json!({"id":"PAY-1"})), None);
    }
}
