//! Merchant GraphQL schema: products, prices, stock, categories, orders and customers through native operations.
use super::Call;
use super::document::{Media, document, plain, read, whole};
use super::loaders::MerchantCategories;
use async_graphql::dataloader::DataLoader;
use async_graphql::{ComplexObject, InputObject, Json, Object, Result};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;

fn call<'c>(ctx: &'c async_graphql::Context<'_>) -> &'c Arc<Call> {
    ctx.data_unchecked::<Arc<Call>>()
}

/// The operation input of a typed GraphQL argument; absent optional fields stay absent.
fn args_of(value: &impl Serialize) -> Value {
    let mut value = json!(value);
    if let Value::Object(fields) = &mut value {
        fields.retain(|_, v| !v.is_null());
    }
    value
}

/// Categories of IDs through the batch loader: one `merchant.categories` read for a whole response.
async fn categories(
    ctx: &async_graphql::Context<'_>,
    ids: &[String],
) -> Result<Vec<MerchantCategory>> {
    let found = ctx
        .data_unchecked::<DataLoader<MerchantCategories>>()
        .load_many(ids.iter().cloned())
        .await?;
    Ok(ids.iter().filter_map(|id| found.get(id).cloned()).collect())
}

document! {
    /// A product row of the merchant list with its base price, stock and variant count.
    MerchantProduct {
        id: Option<String> = "id",
        active: Option<bool> = "active",
        product_number: Option<String> = "product_number" | "productNumber",
        parent_id: Option<String> = "parent_id",
        name: Option<String> = "name",
        description: Option<String> = "description",
        price: Option<f64> = "price",
        list_price: Option<Json<Value>> = "list_price",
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
        category_ids: Vec<String> = "categoryIds",
        variant_count: Option<i64> = "variantCount",
        revision: Option<i64> = "revision",
    }
}
#[ComplexObject]
impl MerchantProduct {
    /// The complete row as `merchant.products` returned it.
    async fn document(&self) -> Json<Value> {
        whole(self)
    }
    /// The assigned categories; all rows of a page load in one category read.
    async fn categories(&self, ctx: &async_graphql::Context<'_>) -> Result<Vec<MerchantCategory>> {
        categories(ctx, &self.category_ids).await
    }
}
document! {
    /// One page of `merchant.products`.
    MerchantProductPage {
        elements: Vec<MerchantProduct> = "elements",
        has_more: Option<bool> = "hasMore",
        next_cursor: Option<String> = "nextCursor",
        limit: Option<i64> = "limit",
    }
}
document! {
    /// Catalogue placement of an editable product.
    ProductCatalog {
        active: Option<bool> = "active",
        parent_id: Option<String> = "parentId",
        product_number: Option<String> = "productNumber",
        category_ids: Vec<String> = "categoryIds",
        sales_channel_ids: Vec<String> = "salesChannelIds",
        options: Option<Json<Value>> = "options",
    }
}
document! {
    /// Prices, stock and purchase rules of an editable product; `stock` belongs to the aggregate `revision`.
    ProductCommerce {
        price: Option<f64> = "price",
        list_price: Option<Json<Value>> = "listPrice",
        reference_price: Option<Json<Value>> = "referencePrice",
        regulation_price: Option<Json<Value>> = "regulationPrice",
        advanced_prices: Option<Json<Value>> = "advancedPrices",
        tax_rate: Option<f64> = "taxRate",
        stock: Option<i64> = "stock",
        min_purchase: Option<i64> = "minPurchase",
        max_purchase: Option<i64> = "maxPurchase",
        purchase_steps: Option<i64> = "purchaseSteps",
        delivery_days: Option<i64> = "deliveryDays",
        properties: Option<Json<Value>> = "properties",
        media: Vec<Media> = "media",
    }
}
document! {
    /// The editor document of one product with both clocks: `revision` (stock CAS) and `contentRevision`.
    MerchantProductContent {
        id: Option<String> = "id",
        revision: Option<i64> = "revision",
        content_revision: Option<i64> = "contentRevision",
        main_locale: Option<String> = "mainLocale",
        available_locales: Vec<String> = "availableLocales",
        catalog: Option<ProductCatalog> = "catalog",
        commerce: Option<ProductCommerce> = "commerce",
        translations: Option<Json<Value>> = "translations",
        extra: Option<Json<Value>> = "extra",
        channels: Option<Json<Value>> = "channels",
    }
}
#[ComplexObject]
impl MerchantProductContent {
    /// The complete editor document; send it back, changed, to `productSave`.
    async fn document(&self) -> Json<Value> {
        whole(self)
    }
    /// The assigned categories, read with the other categories of this response.
    async fn categories(&self, ctx: &async_graphql::Context<'_>) -> Result<Vec<MerchantCategory>> {
        let ids = self
            .catalog
            .as_ref()
            .map(|c| c.category_ids.clone())
            .unwrap_or_default();
        categories(ctx, &ids).await
    }
}
document! {
    /// A category of the merchant tree; `data` holds activity, type and translations.
    MerchantCategory {
        id: Option<String> = "id",
        parent_id: Option<String> = "parentId",
        position: Option<i64> = "position",
        revision: Option<i64> = "revision",
        data: Option<Json<Value>> = "data",
        path: Vec<String> = "path",
        child_count: Option<i64> = "childCount",
        active_child_count: Option<i64> = "activeChildCount",
    }
}
document! {
    /// A bounded part of the category tree, or the whole tree when `complete`.
    MerchantCategoryPage {
        elements: Vec<MerchantCategory> = "elements",
        main_locale: Option<String> = "mainLocale",
        next_cursor: Option<String> = "nextCursor",
        complete: Option<bool> = "complete",
    }
}
document! {
    /// An order with its states and totals.
    Order {
        id: Option<String> = "id",
        order_number: Option<String> = "orderNumber",
        revision: Option<i64> = "revision",
        state: Option<String> = "state",
        payment_state: Option<String> = "paymentState",
        delivery_state: Option<String> = "deliveryState",
        created_at: Option<String> = "createdAt",
        customer_email: Option<String> = "customerEmail",
        currency: Option<String> = "currency",
        price: Option<Json<Value>> = "price",
        line_items: Option<Json<Value>> = "lineItems",
        deliveries: Option<Json<Value>> = "deliveries",
        transactions: Option<Json<Value>> = "transactions",
    }
}
document! {
    /// One page of `merchant.orders`.
    OrderPage {
        elements: Vec<Order> = "elements",
        has_more: Option<bool> = "hasMore",
        next_cursor: Option<String> = "nextCursor",
    }
}
document! {
    /// A customer with profile, group and default addresses.
    MerchantCustomer {
        id: Option<String> = "id",
        email: Option<String> = "email",
        customer_number: Option<String> = "customerNumber",
        customer_group: Option<String> = "customerGroup",
        company: Option<String> = "company",
        active: Option<bool> = "active",
        guest: Option<bool> = "guest",
        created_at: Option<String> = "createdAt",
        revision: Option<i64> = "revision",
        profile: Option<Json<Value>> = "profile",
        default_billing_address_id: Option<String> = "defaultBillingAddressId",
        default_shipping_address_id: Option<String> = "defaultShippingAddressId",
    }
}
document! {
    /// One page of `merchant.customers`.
    CustomerPage {
        elements: Vec<MerchantCustomer> = "elements",
        has_more: Option<bool> = "hasMore",
        next_cursor: Option<String> = "nextCursor",
    }
}
plain!(
    MerchantProductPage,
    ProductCatalog,
    ProductCommerce,
    MerchantCategory,
    MerchantCategoryPage,
    Order,
    OrderPage,
    MerchantCustomer,
    CustomerPage
);

/// `merchant.products` criteria.
#[derive(InputObject, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProductFilter {
    search: Option<String>,
    category_id: Option<String>,
    parent_id: Option<String>,
    active: Option<bool>,
    low_stock: Option<bool>,
    preparation: Option<bool>,
    app_filter: Option<String>,
    /// `id`, `name`, `number`, `price` or `stock`.
    sort: Option<String>,
    /// `asc` or `desc`.
    direction: Option<String>,
    limit: Option<i32>,
    after: Option<String>,
}
/// `merchant.categories` criteria: exactly one of `parentId`, `search`, `ids` or `pathOf`, or none for the tree.
#[derive(InputObject, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CategoryFilter {
    parent_id: Option<String>,
    search: Option<String>,
    ids: Option<Vec<String>>,
    path_of: Option<String>,
    limit: Option<i32>,
    after: Option<String>,
}
/// `merchant.orders` criteria.
#[derive(InputObject, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OrderFilter {
    query: Option<String>,
    customer: Option<String>,
    channel_id: Option<String>,
    state: Option<String>,
    payment_state: Option<String>,
    delivery_state: Option<String>,
    from: Option<String>,
    to: Option<String>,
    app_filter: Option<String>,
    /// `created`, `number`, `customer`, `total` or `state`.
    sort: Option<String>,
    direction: Option<String>,
    limit: Option<i32>,
    after: Option<String>,
}
/// `merchant.customers` criteria.
#[derive(InputObject, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CustomerFilter {
    query: Option<String>,
    group: Option<String>,
    active: Option<bool>,
    guest: Option<bool>,
    app_filter: Option<String>,
    /// `email`, `name`, `created` or `number`.
    sort: Option<String>,
    direction: Option<String>,
    limit: Option<i32>,
    after: Option<String>,
}
/// A number of pieces of one article.
#[derive(InputObject, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PiecesInput {
    id: String,
    quantity: i32,
}
/// `merchant.order.transition`: one state change at the order revision, once per `requestKey`.
#[derive(InputObject, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OrderTransitionInput {
    id: String,
    revision: i64,
    /// `order`, `payment`, `delivery` or `return`.
    kind: String,
    state: String,
    action: Option<String>,
    delivery_index: Option<i32>,
    /// With `payment` and `refunded`: what the shop paid back itself, without a payment provider.
    amount_minor: Option<i64>,
    /// With `return`: the recorded return whose goods are back (`received`) or go into the stock (`restocked`).
    return_id: Option<String>,
    /// With `return` and `received` and no `returnId`: the pieces the buyer brought back without a withdrawal.
    positions: Option<Vec<PiecesInput>>,
    /// With `return`: those of the pieces that are back which go into the stock again.
    restock: Option<Vec<PiecesInput>>,
    /// With `positions`: `none`, `owed` or `paid`, what becomes of the price of these pieces.
    refund: Option<String>,
    /// Changes nothing and returns the order as it would be.
    preview: Option<bool>,
    request_key: Option<String>,
    tracking_code: Option<String>,
    tracking_url: Option<String>,
}

fn page_size(limit: Option<i32>, default: i32) -> usize {
    limit.unwrap_or(default).clamp(1, 200) as usize
}

pub(crate) struct Query;
#[Object]
impl Query {
    /// Products with price and stock (`merchant.products`, `GET /api/merchant/products`).
    #[graphql(
        complexity = "page_size(input.as_ref().and_then(|i| i.limit), 50) * child_complexity + 1"
    )]
    async fn products(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: Option<ProductFilter>,
    ) -> Result<MerchantProductPage> {
        let v = call(ctx)
            .operation("merchant.products", args_of(&input.unwrap_or_default()))
            .await?;
        Ok(read(v))
    }
    /// The editor document of one product (`merchant.product.content`, `GET /api/merchant/products/{id}`).
    async fn product(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
    ) -> Result<MerchantProductContent> {
        let v = call(ctx)
            .operation("merchant.product.content", json!({"id":id}))
            .await?;
        Ok(read(v))
    }
    /// Part of the category tree (`merchant.categories`, `GET /api/merchant/categories`).
    #[graphql(
        complexity = "page_size(input.as_ref().and_then(|i| i.limit), 200) * child_complexity + 1"
    )]
    async fn categories(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: Option<CategoryFilter>,
    ) -> Result<MerchantCategoryPage> {
        let filter = input.unwrap_or_default();
        let mut args = args_of(&filter);
        if let (Some(ids), Value::Object(fields)) = (&filter.ids, &mut args) {
            fields.insert("ids".into(), json!(ids.join(",")));
        }
        let v = call(ctx).operation("merchant.categories", args).await?;
        Ok(read(v))
    }
    /// Orders (`merchant.orders`, `GET /api/merchant/orders`).
    #[graphql(
        complexity = "page_size(input.as_ref().and_then(|i| i.limit), 50) * child_complexity + 1"
    )]
    async fn orders(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: Option<OrderFilter>,
    ) -> Result<OrderPage> {
        let v = call(ctx)
            .operation("merchant.orders", args_of(&input.unwrap_or_default()))
            .await?;
        Ok(read(v))
    }
    /// One order (`merchant.order`, `GET /api/merchant/orders/{id}`).
    async fn order(&self, ctx: &async_graphql::Context<'_>, id: String) -> Result<Order> {
        let v = call(ctx)
            .operation("merchant.order", json!({"id":id}))
            .await?;
        Ok(read(v))
    }
    /// Customers (`merchant.customers`, `GET /api/merchant/customers`).
    #[graphql(
        complexity = "page_size(input.as_ref().and_then(|i| i.limit), 50) * child_complexity + 1"
    )]
    async fn customers(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: Option<CustomerFilter>,
    ) -> Result<CustomerPage> {
        let v = call(ctx)
            .operation("merchant.customers", args_of(&input.unwrap_or_default()))
            .await?;
        Ok(read(v))
    }
    /// One customer by ID or email (`merchant.customer`, `GET /api/merchant/customers/{email}`).
    async fn customer(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
    ) -> Result<MerchantCustomer> {
        let v = call(ctx)
            .operation("merchant.customer", json!({"id":id}))
            .await?;
        Ok(read(v))
    }
}

pub(crate) struct Mutation;
#[Object]
impl Mutation {
    /// Creates a product from an editor document (`merchant.product.create`, `POST /api/merchant/products`).
    async fn product_create(
        &self,
        ctx: &async_graphql::Context<'_>,
        product: Json<Value>,
    ) -> Result<Json<Value>> {
        let v = call(ctx)
            .operation("merchant.product.create", json!({"product":product.0}))
            .await?;
        Ok(Json(v))
    }
    /// Saves an editor document (`merchant.product.save`, `PUT /api/merchant/products/{id}`). Prices and content
    /// need the read `contentRevision` or `revision`; an explicit `commerce.stock` needs the aggregate `revision`.
    async fn product_save(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
        product: Json<Value>,
    ) -> Result<Json<Value>> {
        let v = call(ctx)
            .operation(
                "merchant.product.save",
                json!({"id":id,"product":product.0}),
            )
            .await?;
        Ok(Json(v))
    }
    /// Creates a category (`merchant.category.create`, `POST /api/merchant/categories`).
    async fn category_create(
        &self,
        ctx: &async_graphql::Context<'_>,
        category: Json<Value>,
    ) -> Result<Json<Value>> {
        let v = call(ctx)
            .operation("merchant.category.create", json!({"category":category.0}))
            .await?;
        Ok(Json(v))
    }
    /// Saves a category at its revision (`merchant.category.save`, `PUT /api/merchant/categories/{id}`).
    async fn category_save(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
        category: Json<Value>,
    ) -> Result<Json<Value>> {
        let v = call(ctx)
            .operation(
                "merchant.category.save",
                json!({"id":id,"category":category.0}),
            )
            .await?;
        Ok(Json(v))
    }
    /// Moves an order, payment or delivery state (`merchant.order.transition`).
    async fn order_transition(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: OrderTransitionInput,
    ) -> Result<Json<Value>> {
        let v = call(ctx)
            .operation("merchant.order.transition", args_of(&input))
            .await?;
        Ok(Json(v))
    }
    /// Adds an internal note at the order revision (`merchant.order.note`).
    async fn order_note(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
        revision: i64,
        text: String,
    ) -> Result<Json<Value>> {
        let v = call(ctx)
            .operation(
                "merchant.order.note",
                json!({"id":id,"revision":revision,"text":text}),
            )
            .await?;
        Ok(Json(v))
    }
    /// Saves a customer document (`merchant.customer.save`, `PUT /api/merchant/customers/{email}`).
    async fn customer_save(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
        customer: Json<Value>,
    ) -> Result<Json<Value>> {
        let v = call(ctx)
            .operation(
                "merchant.customer.save",
                json!({"id":id,"customer":customer.0}),
            )
            .await?;
        Ok(Json(v))
    }
}

/// The merchant category view a loader stores.
pub(crate) fn category(raw: Value) -> MerchantCategory {
    read(raw)
}
impl MerchantCategory {
    pub(crate) fn key(&self) -> Option<&str> {
        self.id.as_deref()
    }
}
