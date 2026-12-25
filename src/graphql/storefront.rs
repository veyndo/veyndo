//! Storefront GraphQL schema: each field calls the handler of the Store API route it names, with its request context.
use super::document::{
    Facets, Media, Method, Pagination, PriceCurrency, document, plain, read, whole,
};
use super::loaders::StorefrontProducts;
use super::{Call, problem};
use async_graphql::dataloader::DataLoader;
use async_graphql::{ComplexObject, InputObject, Json, Object, Result};
use axum::extract::{FromRef, Path, Query as Params, State};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use veyndo_catalog::types::catalog_page::CatalogCriteria;
use veyndo_catalog::types::category::NavigationQuery;

fn call<'c>(ctx: &'c async_graphql::Context<'_>) -> &'c Arc<Call> {
    ctx.data_unchecked::<Arc<Call>>()
}

/// Reads an owner's typed criteria from the translated GraphQL input, so the owner's own rules validate it.
fn criteria<T: serde::de::DeserializeOwned>(input: Value) -> Result<T> {
    serde_json::from_value(input).map_err(|e| {
        problem(veyndo_core::Failure::validation(
            "/input",
            format!("Invalid input: {e}"),
        ))
    })
}

document! {
    /// A storefront product or variant document, priced for the request's channel, currency and customer group.
    Product {
        id: Option<String> = "id",
        parent_id: Option<String> = "parent_id" | "parentId",
        product_number: Option<String> = "product_number" | "productNumber",
        name: Option<String> = "name",
        description: Option<String> = "description",
        category: Option<String> = "category",
        price: Option<f64> = "price",
        currency: Option<String> = "currency",
        list_price: Option<Json<Value>> = "list_price",
        reference_price: Option<Json<Value>> = "reference_price",
        regulation_price: Option<Json<Value>> = "regulation_price",
        calculated_price: Option<Json<Value>> = "calculated_price",
        advanced_prices: Option<Json<Value>> = "advanced_prices",
        tax_rate: Option<f64> = "tax_rate",
        stock: Option<i64> = "stock",
        min_purchase: Option<i64> = "min_purchase",
        max_purchase: Option<i64> = "max_purchase",
        purchase_steps: Option<i64> = "purchase_steps",
        delivery_days: Option<i64> = "delivery_days",
        options: Option<Json<Value>> = "options",
        properties: Option<Json<Value>> = "properties",
        media: Vec<Media> = "media",
        variant_label: Option<String> = "variantLabel",
        variant_count: Option<i64> = "variantCount",
        revision: Option<i64> = "revision",
    }
}
#[ComplexObject]
impl Product {
    /// The complete document as the catalogue returned it.
    async fn document(&self) -> Json<Value> {
        whole(self)
    }
    /// The parent product of a variant; all parents of one response load in one catalogue read.
    async fn parent(&self, ctx: &async_graphql::Context<'_>) -> Result<Option<Product>> {
        let Some(id) = self.parent_id.clone() else {
            return Ok(None);
        };
        ctx.data_unchecked::<DataLoader<StorefrontProducts>>()
            .load_one(id)
            .await
    }
}

document! {
    /// One catalogue page with its cursor, the price context and, when requested, facet counts.
    ProductPage {
        elements: Vec<Product> = "elements",
        total: Option<i64> = "total",
        next_cursor: Option<String> = "nextCursor",
        has_more: Option<bool> = "hasMore",
        limit: Option<i64> = "limit",
        locale: Option<String> = "locale",
        currency_context: Option<PriceCurrency> = "currencyContext",
        available_currencies: Vec<String> = "availableCurrencies",
        facets: Option<Facets> = "facets",
        search_mode: Option<String> = "searchMode",
        listing_source: Option<String> = "listingSource",
    }
}
document! {
    /// A product detail with its variants page, quantity prices, delivery estimate and reviews.
    ProductDetail {
        product: Option<Product> = "product",
        variants: Vec<Product> = "variants",
        variants_pagination: Option<Pagination> = "variantsPagination",
        family_id: Option<String> = "familyId",
        calculated_prices: Option<Json<Value>> = "calculatedPrices",
        currency_context: Option<PriceCurrency> = "currencyContext",
        available_currencies: Vec<String> = "availableCurrencies",
        country: Option<String> = "country",
        tax_status: Option<String> = "taxStatus",
        delivery: Option<Json<Value>> = "delivery",
        reviews: Option<Json<Value>> = "reviews",
    }
}
document! {
    /// One navigation category in the request language.
    Category {
        id: Option<String> = "id",
        parent_id: Option<String> = "parentId",
        name: Option<String> = "name",
        description: Option<String> = "description",
        slug: Option<String> = "slug",
        position: Option<i64> = "position",
        #[graphql(name = "type")]
        kind: Option<String> = "type",
        url: Option<String> = "url",
    }
}
document! {
    /// The navigation tree as a flat list ordered by parent and position.
    Navigation {
        elements: Vec<Category> = "elements",
        complete: Option<bool> = "complete",
        locale: Option<String> = "locale",
    }
}
document! {
    /// The price of a cart line.
    CartLinePrice {
        unit_price: Option<f64> = "unitPrice",
        total_price: Option<f64> = "totalPrice",
        list_price: Option<Json<Value>> = "listPrice",
        reference_price: Option<Json<Value>> = "referencePrice",
        regulation_price: Option<Json<Value>> = "regulationPrice",
        calculated_taxes: Option<Json<Value>> = "calculatedTaxes",
    }
}
document! {
    /// One cart line as the cart quote priced it.
    LineItem {
        id: Option<String> = "id",
        referenced_id: Option<String> = "referencedId",
        parent_id: Option<String> = "parentId",
        product_number: Option<String> = "productNumber",
        label: Option<String> = "label",
        quantity: Option<i64> = "quantity",
        stock: Option<i64> = "stock",
        min_purchase: Option<i64> = "minPurchase",
        max_purchase: Option<i64> = "maxPurchase",
        purchase_steps: Option<i64> = "purchaseSteps",
        discount_percent: Option<f64> = "discountPercent",
        rule_id: Option<String> = "ruleId",
        price: Option<CartLinePrice> = "price",
        /// The part of a published offer the line stands for: its booked time, how it is charged and what usage costs.
        offer: Option<Json<Value>> = "offer",
        media: Vec<Media> = "media",
    }
}
#[ComplexObject]
impl LineItem {
    /// The complete line as the cart quote returned it.
    async fn document(&self) -> Json<Value> {
        whole(self)
    }
    /// The listed catalogue product of this line: the variant's parent, else the product itself. The
    /// catalogue lists families, not variants; all lines of a cart load in one catalogue read.
    async fn product(&self, ctx: &async_graphql::Context<'_>) -> Result<Option<Product>> {
        let line = self.referenced_id.clone().or_else(|| self.id.clone());
        let Some(id) = self.parent_id.clone().or(line) else {
            return Ok(None);
        };
        ctx.data_unchecked::<DataLoader<StorefrontProducts>>()
            .load_one(id)
            .await
    }
}
document! {
    /// The cart totals in the selected currency; `totalMinor` is the exact amount in minor units.
    CartPrice {
        currency: Option<String> = "currency",
        currency_scale: Option<i64> = "currencyScale",
        net_price: Option<f64> = "netPrice",
        position_price: Option<f64> = "positionPrice",
        tax: Option<f64> = "tax",
        tax_status: Option<String> = "taxStatus",
        total_minor: Option<String> = "totalMinor",
        total_price: Option<f64> = "totalPrice",
    }
}
document! {
    /// The buyer's checkout selection.
    CheckoutSelection {
        country: Option<String> = "country",
        customer_email: Option<String> = "customerEmail",
        payment_method_id: Option<String> = "paymentMethodId",
        shipping_method_id: Option<String> = "shippingMethodId",
        shipping_address_id: Option<String> = "shippingAddressId",
        billing_address_id: Option<String> = "billingAddressId",
        address: Option<Json<Value>> = "address",
        billing_address: Option<Json<Value>> = "billingAddress",
    }
}
document! {
    /// A storefront cart with its revision; pass `token` as `sw-context-token` on later requests.
    Cart {
        id: Option<String> = "id",
        token: Option<String> = "token",
        revision: Option<i64> = "revision",
        configuration_revision: Option<i64> = "configurationRevision",
        locale: Option<String> = "locale",
        customer_id: Option<String> = "customerId",
        customer_email: Option<String> = "customerEmail",
        customer_group: Option<String> = "customerGroup",
        line_items: Vec<LineItem> = "lineItems",
        price: Option<CartPrice> = "price",
        checkout: Option<CheckoutSelection> = "checkout",
        currency_context: Option<PriceCurrency> = "currencyContext",
        available_currencies: Vec<String> = "availableCurrencies",
        available_countries: Vec<String> = "availableCountries",
        available_payment_methods: Vec<Method> = "availablePaymentMethods",
        available_shipping_methods: Vec<Method> = "availableShippingMethods",
        coupon_codes: Vec<String> = "couponCodes",
        discount_total: Option<f64> = "discountTotal",
        discounts: Option<Json<Value>> = "discounts",
        /// Whether anything of the cart travels. Without it no shipping method is chosen and no delivery follows.
        requires_shipping: Option<bool> = "requiresShipping",
        deliveries: Option<Json<Value>> = "deliveries",
        selection_needs_confirmation: Option<bool> = "selectionNeedsConfirmation",
        order: Option<Json<Value>> = "order",
    }
}
document! {
    /// The signed-in customer's profile and addresses.
    Customer {
        id: Option<String> = "id",
        email: Option<String> = "email",
        customer_number: Option<String> = "customerNumber",
        customer_group: Option<String> = "customerGroup",
        guest: Option<bool> = "guest",
        profile: Option<Json<Value>> = "profile",
        addresses: Option<Json<Value>> = "addresses",
    }
}
document! {
    /// One page of the signed-in customer's orders.
    AccountOrderPage {
        elements: Option<Json<Value>> = "elements",
        next_cursor: Option<String> = "nextCursor",
        has_more: Option<bool> = "hasMore",
    }
}
plain!(
    ProductPage,
    ProductDetail,
    Category,
    Navigation,
    CartLinePrice,
    CartPrice,
    CheckoutSelection,
    Cart,
    Customer,
    AccountOrderPage
);

/// Selected values of one facet group.
#[derive(InputObject, Serialize)]
pub(crate) struct FacetSelection {
    group: String,
    values: Vec<String>,
}
/// Facet filters: values of one group match any, groups match all.
#[derive(InputObject, Default)]
pub(crate) struct FacetFilters {
    #[graphql(default)]
    properties: Vec<FacetSelection>,
    #[graphql(default)]
    options: Vec<FacetSelection>,
}
/// The criteria of `POST /store-api/product`; the catalogue validates every bound.
#[derive(InputObject, Default)]
pub(crate) struct ProductSearch {
    search: Option<String>,
    category_id: Option<String>,
    category: Option<String>,
    ids: Option<Vec<String>>,
    limit: Option<i32>,
    after: Option<String>,
    /// `id`, `relevance`, `price-asc`, `price-desc`, `newest`, `bestseller` or `name-asc`.
    sort: Option<String>,
    filters: Option<FacetFilters>,
    min_price: Option<String>,
    max_price: Option<String>,
    available: Option<bool>,
    /// Count facets and the exact total (listing projection).
    facets: Option<bool>,
}
impl ProductSearch {
    fn page_size(input: &Option<ProductSearch>) -> usize {
        input
            .as_ref()
            .and_then(|i| i.limit)
            .unwrap_or(50)
            .clamp(1, 100) as usize
    }
    fn body(self) -> Value {
        let groups = |list: Vec<FacetSelection>| {
            list.into_iter()
                .map(|s| (s.group, s.values))
                .collect::<BTreeMap<_, _>>()
        };
        let filters = self.filters.unwrap_or_default();
        let mut body = json!({
            "search": self.search, "categoryId": self.category_id, "category": self.category,
            "ids": self.ids, "limit": self.limit, "after": self.after, "sort": self.sort,
            "minPrice": self.min_price, "maxPrice": self.max_price, "available": self.available,
            "facets": self.facets.unwrap_or(false),
            "filters": {"properties": groups(filters.properties), "options": groups(filters.options)},
        });
        if let Value::Object(fields) = &mut body {
            fields.retain(|_, value| !value.is_null());
        }
        body
    }
}

/// One cart line by product (or variant) ID and quantity.
#[derive(InputObject)]
pub(crate) struct CartItemInput {
    product_id: String,
    quantity: u32,
}
/// The checkout choices of `PUT /store-api/checkout/context`; omitted fields keep the current choice.
#[derive(InputObject, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CheckoutSelectionInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    country: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    customer_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_method_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shipping_method_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shipping_address_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_address_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<Json<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    billing_address: Option<Json<Value>>,
}

pub(crate) struct Query;
#[Object]
impl Query {
    /// A catalogue page (`POST /store-api/product`); `facets: true` adds listing-projection facet counts.
    #[graphql(complexity = "ProductSearch::page_size(&input) * child_complexity + 1")]
    async fn products(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: Option<ProductSearch>,
    ) -> Result<ProductPage> {
        let c = call(ctx);
        c.admit()?;
        let criteria: CatalogCriteria = criteria(input.unwrap_or_default().body())?;
        let page = Box::pin(crate::catalog_routes::catalog_view(
            c.app.clone(),
            c.h.clone(),
            criteria,
        ))
        .await
        .map_err(problem)?;
        Ok(read(json!(page)))
    }
    /// One product with its variants (`GET /store-api/product/{id}`).
    #[graphql(
        complexity = "variants_limit.unwrap_or(50).clamp(1, 100) as usize * child_complexity + 1"
    )]
    async fn product(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
        variants_after: Option<String>,
        variants_limit: Option<i32>,
    ) -> Result<ProductDetail> {
        let c = call(ctx);
        c.admit()?;
        let query: CatalogCriteria =
            criteria(json!({"after":variants_after,"limit":variants_limit}))?;
        let axum::Json(detail) = Box::pin(crate::commerce::product_detail(
            State(FromRef::from_ref(&c.app)),
            c.h.clone(),
            Path(id),
            Params(query),
        ))
        .await
        .map_err(problem)?;
        Ok(read(detail))
    }
    /// The navigation (`GET /store-api/navigation`): one level below `parentId`, a breadcrumb or the tree.
    async fn navigation(
        &self,
        ctx: &async_graphql::Context<'_>,
        parent_id: Option<String>,
        category_id: Option<String>,
        depth: Option<i32>,
    ) -> Result<Navigation> {
        let c = call(ctx);
        c.admit()?;
        let query = NavigationQuery {
            parent_id,
            category_id,
            depth,
        };
        let axum::Json(tree) = Box::pin(veyndo_catalog::http::categories::navigation(
            State(FromRef::from_ref(&c.app)),
            c.h.clone(),
            Params(query),
        ))
        .await
        .map_err(problem)?;
        Ok(read(tree))
    }
    /// The channel's currencies and the selected one (`GET /store-api/currencies`).
    async fn currencies(&self, ctx: &async_graphql::Context<'_>) -> Result<Json<Value>> {
        let c = call(ctx);
        c.admit()?;
        let axum::Json(v) = Box::pin(veyndo_pricing::http::currencies::discover(
            State(FromRef::from_ref(&c.app)),
            c.h.clone(),
        ))
        .await
        .map_err(problem)?;
        Ok(Json(v))
    }
    /// The cart of `sw-context-token`, or a new one without it (`GET /store-api/checkout/cart`).
    async fn cart(&self, ctx: &async_graphql::Context<'_>) -> Result<Cart> {
        let c = call(ctx);
        c.admit()?;
        let axum::Json(cart) = Box::pin(crate::cart_routes::get_cart(
            State(c.app.clone()),
            c.h.clone(),
        ))
        .await
        .map_err(problem)?;
        Ok(read(cart))
    }
    /// Countries, locales, shipping and payment methods of the cart (`GET /store-api/checkout/options`).
    async fn checkout_options(&self, ctx: &async_graphql::Context<'_>) -> Result<Json<Value>> {
        let c = call(ctx);
        c.admit()?;
        let axum::Json(v) = Box::pin(crate::commerce::options(State(c.app.clone()), c.h.clone()))
            .await
            .map_err(problem)?;
        Ok(Json(v))
    }
    /// The signed-in customer of `x-customer-token` (`GET /store-api/account/profile`).
    async fn customer(&self, ctx: &async_graphql::Context<'_>) -> Result<Customer> {
        let c = call(ctx);
        c.admit()?;
        let axum::Json(v) = Box::pin(veyndo_customers::http::account::get(
            State(FromRef::from_ref(&c.app)),
            c.h.clone(),
        ))
        .await
        .map_err(problem)?;
        Ok(read(v))
    }
    /// The signed-in customer's orders (`GET /store-api/account/orders`).
    async fn customer_orders(
        &self,
        ctx: &async_graphql::Context<'_>,
        after: Option<String>,
    ) -> Result<AccountOrderPage> {
        let c = call(ctx);
        c.admit()?;
        let page = criteria(json!({"after":after}))?;
        let axum::Json(v) = Box::pin(veyndo_orders::http::account_orders::list(
            State(FromRef::from_ref(&c.app)),
            c.h.clone(),
            Params(page),
        ))
        .await
        .map_err(problem)?;
        Ok(read(v))
    }
}

pub(crate) struct Mutation;
#[Object]
impl Mutation {
    /// A new cart (`POST /store-api/checkout/cart`); a current `sw-context-token` carries its consent forward.
    async fn cart_create(
        &self,
        ctx: &async_graphql::Context<'_>,
        session: Option<String>,
    ) -> Result<Cart> {
        let c = call(ctx);
        c.admit()?;
        let axum::Json(cart) = Box::pin(crate::cart_routes::create_cart(
            State(c.app.clone()),
            c.h.clone(),
            axum::Json(json!({"session":session})),
        ))
        .await
        .map_err(problem)?;
        Ok(read(cart))
    }
    /// Adds quantities to the cart of `sw-context-token` (`POST /store-api/checkout/cart/line-item`).
    async fn cart_add_items(
        &self,
        ctx: &async_graphql::Context<'_>,
        items: Vec<CartItemInput>,
    ) -> Result<Cart> {
        let c = call(ctx);
        c.admit()?;
        let items = items
            .into_iter()
            .map(|i| json!({"referencedId":i.product_id,"quantity":i.quantity}))
            .collect::<Vec<_>>();
        let axum::Json(cart) = Box::pin(crate::cart_routes::add_items(
            State(c.app.clone()),
            c.h.clone(),
            axum::Json(json!({"items":items})),
        ))
        .await
        .map_err(problem)?;
        Ok(read(cart))
    }
    /// Replaces all lines at the cart revision the client read (`PUT /store-api/checkout/cart`).
    async fn cart_set_items(
        &self,
        ctx: &async_graphql::Context<'_>,
        items: Vec<CartItemInput>,
        revision: i64,
    ) -> Result<Cart> {
        let c = call(ctx);
        c.admit()?;
        let items = items
            .into_iter()
            .map(|i| json!({"id":i.product_id,"quantity":i.quantity}))
            .collect::<Vec<_>>();
        let axum::Json(cart) = Box::pin(crate::cart_routes::edit_cart(
            State(c.app.clone()),
            c.h.clone(),
            axum::Json(json!({"items":items,"revision":revision})),
        ))
        .await
        .map_err(problem)?;
        Ok(read(cart))
    }
    /// Selects country, addresses, shipping and payment at the cart revision (`PUT /store-api/checkout/context`).
    async fn checkout_select(
        &self,
        ctx: &async_graphql::Context<'_>,
        revision: i64,
        checkout: CheckoutSelectionInput,
    ) -> Result<Json<Value>> {
        let c = call(ctx);
        c.admit()?;
        let axum::Json(v) = Box::pin(crate::commerce::select_checkout(
            State(c.app.clone()),
            c.h.clone(),
            axum::Json(json!({"revision":revision,"checkout":checkout})),
        ))
        .await
        .map_err(problem)?;
        Ok(Json(v))
    }
    /// A single-use checkout transfer for the cart (`POST /store-api/checkout/handoff`).
    async fn checkout_handoff(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: Option<Json<Value>>,
    ) -> Result<Json<Value>> {
        let c = call(ctx);
        c.admit()?;
        let body = input.map(|Json(v)| v).unwrap_or_else(|| json!({}));
        let axum::Json(v) = Box::pin(crate::checkout_handoff::issue(
            State(FromRef::from_ref(&c.app)),
            c.h.clone(),
            axum::Json(body),
        ))
        .await
        .map_err(problem)?;
        Ok(Json(v))
    }
    /// Places the order of the cart once per idempotency key (`POST /store-api/checkout/order`).
    async fn checkout_complete(
        &self,
        ctx: &async_graphql::Context<'_>,
        idempotency_key: String,
    ) -> Result<Json<Value>> {
        let c = call(ctx);
        c.admit()?;
        let order = Box::pin(crate::order_checkout::checkout(
            &c.app,
            &c.h,
            &idempotency_key,
        ))
        .await
        .map_err(problem)?;
        Ok(Json(order))
    }
}

/// The storefront product view a loader stores, read from the catalogue's own document.
pub(crate) fn product(raw: Value) -> Product {
    read(raw)
}
impl Product {
    pub(crate) fn key(&self) -> Option<&str> {
        self.id.as_deref()
    }
}
/// Proves the document views keep owner fields they do not type.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphql::document::OwnerDocument;
    #[test]
    fn views_read_known_keys_and_keep_the_document() {
        let raw = json!({"id":"mug","product_number":"M-1","price":"not a number","media":[{"id":"a","url":"/a"}],"extra":{"x":1}});
        let p = product(raw.clone());
        assert_eq!(p.product_number.as_deref(), Some("M-1"));
        assert_eq!(p.price, None);
        assert_eq!(p.media.len(), 1);
        assert_eq!(p.raw(), &raw);
        let body = ProductSearch {
            search: Some("cup".into()),
            filters: Some(FacetFilters {
                properties: vec![FacetSelection {
                    group: "material".into(),
                    values: vec!["oak".into()],
                }],
                options: vec![],
            }),
            ..Default::default()
        }
        .body();
        let parsed: CatalogCriteria = criteria(body).unwrap();
        assert_eq!(parsed.search.as_deref(), Some("cup"));
        assert_eq!(
            parsed.filters.properties.get("material"),
            Some(&vec!["oak".to_owned()])
        );
        assert!(!parsed.facets);
    }
}
