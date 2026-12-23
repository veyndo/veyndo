//! Storefront product detail: family, context prices per quantity tier, gallery, properties, delivery window and review aggregates.
use crate::domain::cart_quote::{normalized_quantity, quote};
use crate::domain::quote_view::quote_view;
use crate::domain::tax_lines::tax_products;
use crate::ports::policy;
use crate::store::cart_load;
use crate::store::tax_conditions::{conditional, tax_settings_for_cart};
use axum::Json;
use axum::extract::{Path, Query, State as Shared};
use serde::Serialize;
use serde_json::{Value, json};
use veyndo_catalog::ports::Catalog;
use veyndo_catalog::service::catalog_reads;
use veyndo_catalog::store::purchase_products as product_reviews;
use veyndo_catalog::types::catalog_page::CatalogCriteria;
use veyndo_core::document::merge;
use veyndo_core::shop_scope::{channel, header, tenant};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, economic_time};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::service::conversion as currencies;
use veyndo_shop::Settings;
use veyndo_shop::domain::checkout_selection::resolve_selection;
use veyndo_shop::service::language::language_context;
use veyndo_shop::service::read_cache::settings;
use veyndo_shop::types::cart::{Cart, Item, StoredCart, selection};
use veyndo_shop::types::settings::CheckoutSelection;

/// Tax settings for a visitor: rule conditions are settled on the visitor's cart when one exists.
async fn visitor_taxes(
    c: &Catalog,
    cart: Option<&StoredCart>,
    chain: &[String],
    s: &Settings,
) -> Result<Settings> {
    if let Some(cart) = cart
        && conditional(s)
    {
        let ids = cart
            .data
            .items
            .iter()
            .map(|i| i.id.clone())
            .collect::<Vec<_>>();
        let ps = catalog_reads::for_cart(c, &cart.tenant, chain, &ids).await?;
        return tax_settings_for_cart(&mut *c.core.db.begin().await?, cart, &ps, s).await;
    }
    Ok(s.clone())
}

/// A one-line preview cart that prices a product at one quantity for the visitor's group and currency.
fn preview_cart(
    tenant: &str,
    id: &str,
    qty: u32,
    group: &str,
    currency: &str,
    cart: Option<&StoredCart>,
) -> StoredCart {
    let data = Cart {
        admin_actor: None,
        coupons: vec![],
        pos_actor: None,
        pos_discount: None,
        b2b: None,
        currency: currency.into(),
        sales_channel: "default".into(),
        app_configurations: cart
            .filter(|c| c.status == "open")
            .map(|c| c.data.app_configurations.clone())
            .unwrap_or_default(),
        items: vec![Item {
            id: id.into(),
            quantity: qty,
            offer: None,
        }],
        group: group.into(),
        email: None,
        customer_id: None,
        company: None,
        session: String::new(),
        buyer: None,
        order: None,
        locale: String::new(),
        channel: "preview".into(),
        checkout: None,
    };
    StoredCart {
        id: "preview".into(),
        tenant: tenant.into(),
        token: String::new(),
        revision: 0,
        status: "preview".into(),
        data,
    }
}

/// The unit price at the minimum purchase and at every advanced-price tier of the visitor's group.
fn price_tiers(
    t: &str,
    p: &Product,
    priced: &[Product],
    group: &str,
    config: &Settings,
    currency: &str,
    cart: Option<&StoredCart>,
) -> Result<Vec<Value>> {
    let tier_group = if p.advanced_prices.iter().any(|tier| tier.rule_id == group) {
        group
    } else if config.is_business(group) {
        "business"
    } else {
        "consumer"
    };
    let mut quantities = vec![p.min_purchase];
    quantities.extend(
        p.advanced_prices
            .iter()
            .filter(|tier| tier.rule_id == tier_group)
            .map(|tier| tier.quantity_start),
    );
    quantities.sort();
    quantities.dedup();
    let mut tiers = vec![];
    for requested in quantities {
        let qty = normalized_quantity(p, requested)?;
        let preview = preview_cart(t, &p.id, qty, group, currency, cart);
        let q = quote(&preview, priced, config)?;
        let line = quote_view(&q).first_line();
        tiers.push(
            json!({"quantity":qty,"price":line.price,"discountPercent":line.discount_percent}),
        );
    }
    Ok(tiers)
}

/// Approved reviews and their aggregate over the whole family, independently of variant pagination.
/// Public catalog content: both reads may come from the read replica within its lag bound.
async fn reviews(a: &State, t: &str, family: &str) -> Result<Value> {
    let reads = a.db.replica_reads();
    let rows = product_reviews::published_reviews(&reads, t, family).await?;
    let stats = product_reviews::review_summary(&reads, t, family).await?;
    Ok(
        json!({"count":stats.count,"average":stats.rating,"elements":rows.iter().map(|r|json!({"id":r.id,"author":r.author,"rating":r.rating,"title":r.title,"content":r.content,"verifiedPurchase":r.verified,"demo":r.demo,"imported":r.imported,"time":r.time})).collect::<Vec<_>>()}),
    )
}

/// The context price of a product in the requested currency.
#[derive(Serialize)]
struct ContextPrice<'a> {
    price: veyndo_pricing::decimal::Decimal,
    currency: &'a str,
}

/// The option values that name a variant.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VariantLabel {
    variant_label: String,
}

/// A product as JSON with its context price in the requested currency.
fn priced_json(
    p: &Product,
    priced: &[Product],
    config: &Settings,
    currency: &veyndo_pricing::types::currency::Definition,
) -> Result<Value> {
    let mut v = json!(p);
    merge(
        &mut v,
        ContextPrice {
            price: currencies::product_price(
                priced.iter().find(|v| v.id == p.id).unwrap_or(p),
                &config.currencies,
                currency,
            )?,
            currency: &currency.code,
        },
    )?;
    Ok(v)
}

/// `GET /store-api/product/{id}`: the product with its family, prices, delivery window and reviews.
pub async fn product_detail(
    Shared(c): Shared<Catalog>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(mut criteria): Query<CatalogCriteria>,
) -> Result<Json<Value>> {
    let a = &c.core;
    let t = tenant(&h)?;
    policy()?.admit_product(a, &h, &id).await?;
    let (_, chain) = language_context(a, &h).await?;
    criteria.channel_id = channel(&h).into();
    let (cart, unit) = if header(&h, "sw-context-token").is_some() {
        let (cart, unit) = cart_load::load_scoped(a, &h).await?;
        (Some(cart), unit)
    } else {
        (None, None)
    };
    criteria.b2b_unit = unit;
    criteria.product_ids = policy()?.catalog_scope(a, &h).await?;
    let (ps, family, next_cursor) = catalog_reads::family(&c, &t, &chain, &id, &criteria).await?;
    let p = ps
        .iter()
        .find(|p| p.id == id)
        .ok_or(Error(StatusCode::NOT_FOUND, "Product not found".into()))?;
    let visible = policy()?.filter_channel(a, &h, ps.clone()).await?;
    let group = cart
        .as_ref()
        .map(|c| c.data.group.as_str())
        .unwrap_or("consumer");
    let selected = cart
        .as_ref()
        .map(|c| selection(&c.data))
        .unwrap_or_else(CheckoutSelection::defaults);
    let (config, _) = settings(a, &t, channel(&h)).await?;
    let requested = cart
        .as_ref()
        .map(|c| c.data.currency.clone())
        .unwrap_or_else(|| header(&h, "x-commerce-currency").unwrap_or("").into());
    let currency = config.currencies.selected(&requested)?;
    let selected = resolve_selection(selected, group, &config);
    let taxes = visitor_taxes(&c, cart.as_ref(), &chain, &config).await?;
    let today = economic_time::now(&a.db, &t).await?.date_naive();
    let priced = tax_products(&ps, &selected, &taxes, today)?;
    let tiers = price_tiers(
        &t,
        p,
        &priced,
        group,
        &config,
        &currency.code,
        cart.as_ref(),
    )?;
    let reviews = reviews(a, &t, &family).await?;
    let method = config.shipping.iter().find(|v| {
        v.id == selected.shipping_method_id && v.active && v.countries.contains(&selected.country)
    });
    let delivery=method.map(|method|json!({"method":method,"minDays":if method.id=="pickup"{0}else{p.delivery_days.max(method.min_days)},"maxDays":if method.id=="pickup"{0}else{p.delivery_days.max(method.max_days)}}));
    let own = priced.iter().find(|v| v.id == id).unwrap_or(p);
    let mut product = priced_json(own, &priced, &config, currency)?;
    merge(
        &mut product,
        VariantLabel {
            variant_label: veyndo_catalog::domain::option_values::display(&p.extra, &p.options),
        },
    )?;
    let variants = visible
        .iter()
        .filter(|v| v.id == family || v.parent_id.as_deref() == Some(&family))
        .map(|p| priced_json(p, &priced, &config, currency))
        .collect::<Result<Vec<_>>>()?;
    Ok(Json(
        json!({"currencyContext":currencies::context(&config.currencies,currency),"availableCurrencies":config.currencies.enabled,"product":product,"familyId":family,"variants":variants,"variantsPagination":{"nextCursor":next_cursor,"hasMore":next_cursor.is_some(),"limit":criteria.page_size()?},"calculatedPrices":tiers,"delivery":delivery,"taxStatus":if config.is_business(group){"net"}else{"gross"},"country":selected.country,"reviews":reviews}),
    ))
}
