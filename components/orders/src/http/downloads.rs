//! Downloads require a paid, owned order snapshot; public attachments are served by the catalog component. With object storage the checked file is a signed redirect.
use crate::domain::returns::withdrawn_articles;
use crate::ports::accounts;
use crate::store::downloads;
use axum::Json;
use axum::extract::{Path, State as Shared};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_catalog::domain::content::translated_string;
use veyndo_catalog::service::media_objects;
use veyndo_catalog::store::order_downloads::{Article, articles};
use veyndo_catalog::types::asset::FileObject;
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::{header, session_digest, tenant};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode};
use veyndo_kernel::verified_kernel;
use veyndo_shop::service::read_cache::settings;

/// The signed-in customer of the request and their shop.
async fn customer(a: &State, h: &RequestContext) -> Result<(String, String)> {
    let t = tenant(h)?;
    let email = accounts()?.identify(a, &t, &session_digest(h)?).await?;
    Ok((t, email))
}
/// The file as an attachment response.
fn response(r: downloads::DownloadFile) -> Response {
    veyndo_catalog::http::downloads::response(veyndo_catalog::types::asset::StoredFile {
        product_id: String::new(),
        mime: r.mime,
        filename: r.filename,
        content: r.content,
    })
}
/// Whether the order's payment unlocks a file of `product`. An accepted withdrawal of the articles it comes with
/// locks it again, also while its money is still on the way back.
fn paid(o: &Value, product: &str, articles: &[Article]) -> bool {
    let sold = articles.iter().filter(|sold| sold.gets_files_of(product));
    let sold: Vec<&str> = sold.map(|sold| sold.id.as_str()).collect();
    let withdrawn = withdrawn_articles(o, &sold);
    let o: DownloadOrder = view(o);
    let state = o.payment.state.as_str().unwrap_or("");
    verified_kernel::download_admissible(
        withdrawn
            || ["cancelled", "expired", "payment_review"].contains(&o.state.as_str().unwrap_or("")),
        ["paid", "captured", "partially_refunded"].contains(&state),
        o.payment.provider == "simulated" && o.payment.state == "authorized",
    )
}

/// The order facts that unlock its downloads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct DownloadOrder {
    state: Value,
    #[serde(deserialize_with = "lenient")]
    payment: DownloadPayment,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct DownloadPayment {
    state: Value,
    provider: Value,
}
/// `GET /store-api/account/downloads`: the downloads of the customer's paid orders.
pub async fn owned(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    let (t, email) = customer(&a, &h).await?;
    let (settings, _) = settings(&a, &t, "default").await?;
    let locale = header(&h, "x-commerce-locale").unwrap_or(&settings.main_locale);
    let rows = downloads::owned(&a, &t, &email).await?;
    let products: Vec<String> = rows.iter().map(|r| r.product_id.clone()).collect();
    let sold = articles(&a, &t, &products).await?;
    Ok(Json(
        json!({"elements":rows.iter().filter(|r|paid(&r.data,&r.product_id,&sold)).map(|r|json!({"id":r.id,"title":r.title,"name":translated_string(&r.title,locale,&settings.main_locale),"filename":r.filename,"orderId":r.order_id})).collect::<Vec<_>>()}),
    ))
}
/// `GET /store-api/orders/{order}/downloads/{asset}`: one file of a paid order, for its customer or its guest cart.
pub async fn file(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path((order, asset)): Path<(String, String)>,
) -> Result<Response> {
    let t = tenant(&h)?;
    let email = if header(&h, "x-customer-token").is_some() {
        Some(customer(&a, &h).await?.1)
    } else {
        None
    };
    let token = header(&h, "sw-context-token").unwrap_or("");
    let missing = || Error(StatusCode::NOT_FOUND, "Download not found".into());
    if let Some(store) = media_objects::configured() {
        let r = downloads::file_object(&a, &t, email.as_deref(), &order, &asset, token)
            .await?
            .ok_or_else(missing)?;
        let sold = articles(&a, &t, std::slice::from_ref(&r.product_id)).await?;
        if !paid(&r.data, &r.product_id, &sold) {
            return Err(unpaid());
        }
        let file = FileObject {
            product_id: String::new(),
            mime: r.mime,
            filename: r.filename,
            digest: r.digest,
            object_key: r.object_key,
        };
        // Ownership and payment are checked above; a failed object copy falls back to streaming.
        if let Ok(url) = media_objects::private_url(&a, store, &t, &asset, &file).await {
            return Ok(media_objects::redirect(&url, "private, no-store"));
        }
    }
    let r = downloads::file(&a, &t, email.as_deref(), &order, &asset, token)
        .await?
        .ok_or_else(missing)?;
    let sold = articles(&a, &t, std::slice::from_ref(&r.product_id)).await?;
    if !paid(&r.data, &r.product_id, &sold) {
        return Err(unpaid());
    }
    Ok(response(r))
}

fn unpaid() -> Error {
    Error(
        StatusCode::FORBIDDEN,
        "Download requires a confirmed payment".into(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payment_gate() {
        let sold = [Article {
            id: "guide".into(),
            parent_id: Some("guides".into()),
        }];
        let paid = |order: Value| paid(&order, "guides", &sold);
        assert!(paid(
            json!({"state":"placed","payment":{"provider":"simulated","state":"authorized"}})
        ));
        assert!(!paid(
            json!({"state":"cancelled","payment":{"state":"captured"}})
        ));
        assert!(!paid(
            json!({"state":"placed","payment":{"provider":"paypal","state":"approved"}})
        ));
        for (whole, article, unlocked) in [
            (true, "mug", false),
            (false, "guide", false),
            (false, "mug", true),
        ] {
            let order = json!({"state":"placed","payment":{"provider":"paypal","state":"captured"},
                "cart":{"lineItems":[{"id":"guide","quantity":1},{"id":"mug","quantity":1}]},
                "returns":[{"id":"w","state":"received","whole":whole,"positions":[{"id":article,"quantity":1}]}]});
            assert_eq!(paid(order), unlocked, "{article}");
        }
    }
}
