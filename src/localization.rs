//! Shop locale resolution, translated catalog hydration and non-mutating merchant quote.
use super::{commerce, currencies, marketing};
use crate::cart_storage::load_cart;
use crate::foundation::App;
use crate::foundation::merchant;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use std::collections::HashMap;
use veyndo_checkout::domain::cart_quote::normalized_quantity;
use veyndo_checkout::domain::cart_quote::quote;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::shop_scope::tenant;
use veyndo_pricing::catalog::Product;
use veyndo_shop::types::cart::Cart;
use veyndo_shop::types::cart::Item;
use veyndo_shop::types::cart::StoredCart;

pub(super) async fn language_context(a: &App, h: &RequestContext) -> Result<(String, Vec<String>)> {
    veyndo_shop::service::language::language_context(&a.core, h).await
}
pub(super) async fn localize_products(
    a: &App,
    t: &str,
    chain: &[String],
    ps: Vec<Product>,
) -> Result<Vec<Product>> {
    veyndo_catalog::service::catalog_reads::localize(
        &axum::extract::FromRef::from_ref(a),
        t,
        chain,
        ps,
    )
    .await
}
pub(super) async fn context_info(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let (locale, chain) = language_context(&a, &h).await?;
    let (settings, _) =
        commerce::scoped_config(&a, &tenant(&h)?, marketing::channel_id(&h)).await?;
    let cart = if header(&h, "sw-context-token").is_some() {
        Some(load_cart(&a, &h).await?)
    } else {
        None
    };
    let currency = settings
        .currencies
        .selected(&currencies::requested(&h, cart.as_ref()))?;
    Ok(Json(
        json!({"locale":locale,"mainLocale":settings.main_locale,"languageIdChain":chain,"availableLocales":settings.locales,"currency":currency.code,"currencyContext":currencies::context(&settings.currencies,currency),"currencies":settings.currencies.enabled,"taxStates":["gross","net"]}),
    ))
}
/// A localized price preview for a product, quantity and customer group.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct QuotePreview {
    #[serde(deserialize_with = "lenient")]
    product_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    quantity: Option<u64>,
    #[serde(deserialize_with = "lenient")]
    customer_group: Option<String>,
}

pub(super) async fn preview_quote(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: QuotePreview = view(&v);
    let t = merchant(&a, &h)?;
    let (locale, chain) = language_context(&a, &h).await?;
    let id = input
        .product_id
        .as_deref()
        .ok_or(bad("Product ID required"))?;
    let ps = commerce::cart_products(
        &a,
        &t,
        &chain,
        &[Item {
            id: id.into(),
            quantity: 1,
            offer: None,
        }],
    )
    .await?;
    let product = ps
        .iter()
        .find(|p| p.id == id)
        .ok_or(bad("Unknown product"))?;
    let requested = input
        .quantity
        .filter(|q| *q > 0 && *q <= 10000)
        .ok_or(bad("Quantity must be 1..10000"))? as u32;
    let group = input.customer_group.as_deref().unwrap_or("consumer");
    let (settings, _) = commerce::config(&a, &t).await?;
    if !settings.customer_groups.iter().any(|g| g.id == group) {
        return Err(bad("Unknown customer group"));
    }
    let quantity = normalized_quantity(product, requested)?;
    let c = StoredCart {
        id: "preview".into(),
        tenant: t,
        token: String::new(),
        revision: 0,
        status: "preview".into(),
        data: Cart {
            admin_actor: None,
            coupons: vec![],
            pos_actor: None,
            pos_discount: None,
            b2b: None,
            currency: String::new(),
            sales_channel: "default".into(),
            app_configurations: HashMap::new(),
            items: vec![Item {
                id: id.into(),
                quantity,
                offer: None,
            }],
            group: group.into(),
            email: None,
            customer_id: None,
            company: None,
            session: String::new(),
            buyer: None,
            order: None,
            locale: locale.clone(),
            channel: "preview".into(),
            checkout: None,
        },
    };
    Ok(Json(
        json!({"locale":locale,"requestedQuantity":requested,"effectiveQuantity":quantity,"quote":quote(&c,&ps,&settings)?,"sideEffects":false}),
    ))
}
