//! What the catalog component needs from other components. The server implements these; tests use their own.
use sqlx::PgConnection;
use std::sync::Arc;
use veyndo_core::localized::Languages;
use veyndo_core::{PortFuture, RequestContext, State};

/// How much of a product moved, and what its row shows afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockMove {
    pub product: String,
    pub quantity: i32,
    pub left: i32,
}

/// The kernel's books on stock. The product row is written first; every change of it is told here, on the same connection.
pub trait StockBooks: Send + Sync {
    /// An order took goods.
    fn taken<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()>;
    /// An order gave goods back.
    fn returned<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()>;
    /// Somebody set the stock.
    fn counted<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()>;
    /// The books differ from the products: count them again from what orders hold.
    fn recounted<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        moves: &'a [StockMove],
    ) -> PortFuture<'a, ()>;
}
static STOCK_BOOKS: std::sync::OnceLock<Box<dyn StockBooks>> = std::sync::OnceLock::new();
pub fn install_stock_books(books: Box<dyn StockBooks>) {
    let _ = STOCK_BOOKS.set(books);
}
pub(crate) fn stock_books() -> veyndo_core::Result<&'static dyn StockBooks> {
    STOCK_BOOKS
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Stock books unavailable"))
}

/// Who writes a review: the cart of the request and, when signed in, its customer.
pub struct Shopper {
    pub tenant: String,
    pub cart: String,
    pub customer: Option<String>,
}

/// Carts and orders as far as reviews read them.
pub trait Shoppers: Send + Sync {
    fn current<'a>(&'a self, request: &'a RequestContext) -> PortFuture<'a, Shopper>;
    /// Whether an order of this cart or this customer contains the product.
    fn bought<'a>(&'a self, shopper: &'a Shopper, product: &'a str) -> PortFuture<'a, bool>;
}

/// The content languages of a shop, owned so they can cross a port.
pub struct ContentLanguages {
    pub main: String,
    pub enabled: Vec<String>,
}

impl ContentLanguages {
    pub fn as_ref(&self) -> Languages<'_> {
        Languages {
            main: &self.main,
            enabled: &self.enabled,
        }
    }
}

/// A storefront request resolved to its shop, language and the root of its channel's navigation.
pub struct Visit {
    pub tenant: String,
    pub locale: String,
    pub navigation_root: String,
}

/// A saved category fact-query resolved to its selected locale and search text.
#[derive(Clone, Debug)]
pub struct CategoryFactQuery {
    pub node_type: String,
    pub minimum_confidence: String,
    pub locale: String,
    pub text: String,
}

/// The shop around the catalogue: its languages, its environments and its change history.
pub trait Shop: Send + Sync {
    /// Resolve a server-authorized private scope. An empty selection admits no products.
    fn private_products<'a>(
        &'a self,
        tenant: &'a str,
        unit: &'a str,
    ) -> PortFuture<'a, Vec<String>>;
    /// Product IDs matched by saved category fact queries; empty when intelligence is disabled.
    fn fact_query_products<'a>(
        &'a self,
        _tenant: &'a str,
        _queries: &'a [CategoryFactQuery],
    ) -> PortFuture<'a, Vec<String>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn languages<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, ContentLanguages>;
    /// The languages inside a transaction, share-locked so they cannot change before it commits.
    fn languages_shared<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
    ) -> PortFuture<'a, ContentLanguages>;
    /// The locales of the given language IDs, in the same order; unknown IDs are left out.
    fn locales<'a>(&'a self, languages: &'a [String]) -> PortFuture<'a, Vec<String>>;
    /// Resolves a storefront request; refuses a language the sales channel does not offer.
    fn visit<'a>(&'a self, request: &'a RequestContext) -> PortFuture<'a, Visit>;
    /// Refuses a product the visitor's sales channel or B2B catalogue does not offer.
    fn admit_product<'a>(
        &'a self,
        request: &'a RequestContext,
        product: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Whether the shop is a preview environment of a live shop.
    fn is_preview<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, bool>;
    /// Marks the changes of this transaction in the history as made by the request for `reason`.
    fn attribute<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        request: &'a RequestContext,
        reason: &'a str,
    ) -> PortFuture<'a, ()>;
}

/// Whether images can be generated right now, and with which model.
pub struct ImageProvider {
    pub configured: bool,
    pub model: String,
}

/// The image model. A call may cost money, so callers never repeat one on their own.
pub trait Images: Send + Sync {
    fn provider<'a>(&'a self) -> PortFuture<'a, ImageProvider>;
    /// Creates a PNG from the instruction, optionally starting from an image (MIME type, bytes).
    /// The call counts against the shop's share of concurrent model use.
    fn create<'a>(
        &'a self,
        tenant: &'a str,
        prompt: &'a str,
        source: Option<(String, Vec<u8>)>,
    ) -> PortFuture<'a, Vec<u8>>;
}

/// The state catalog handlers extract when they need another component.
#[derive(Clone)]
pub struct Catalog {
    pub core: State,
    pub shoppers: Arc<dyn Shoppers>,
    pub shop: Arc<dyn Shop>,
    pub images: Arc<dyn Images>,
}

/// The shop-wide registries the catalogue writes against: content languages and sales channels.
pub trait Registries: Send + Sync {
    /// The ID of a registered locale.
    fn language_id<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        locale: &'a str,
    ) -> PortFuture<'a, Option<String>>;
    /// The IDs of all sales channels of the shop, locked until the transaction ends.
    fn lock_channels<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
    ) -> PortFuture<'a, Vec<String>>;
    /// Up to `limit` sales channels with their documents, in ID order.
    fn channels<'a>(
        &'a self,
        tenant: &'a str,
        limit: i64,
    ) -> PortFuture<'a, Vec<(String, serde_json::Value)>>;
}

static REGISTRIES: std::sync::OnceLock<Arc<dyn Registries>> = std::sync::OnceLock::new();

/// Registers the server's registries at startup; the first registration wins.
pub fn register_registries(registries: Arc<dyn Registries>) {
    let _ = REGISTRIES.set(registries);
}

/// The registered registries; before registration every call fails.
pub fn registries() -> veyndo_core::Result<&'static dyn Registries> {
    REGISTRIES.get().map(|r| &**r).ok_or_else(|| {
        veyndo_core::Error(
            veyndo_core::StatusCode::SERVICE_UNAVAILABLE,
            "Languages and sales channels are unavailable".into(),
        )
    })
}

/// One content-language chain the storefront listing is projected for.
pub struct ListingChain {
    /// The language IDs of the chain joined by commas: the key of its projected rows.
    pub key: String,
    /// The language IDs, most specific first.
    pub ids: Vec<String>,
    /// The locales of the chain, in the same order.
    pub locales: Vec<String>,
}

/// What the storefront listing of a shop is projected for: its content-language chains and the
/// currency configuration of its default sales channel.
pub struct ListingConfig {
    pub chains: Vec<ListingChain>,
    pub currencies: veyndo_pricing::types::currency::Config,
    /// Changes whenever the chains or the currency configuration change.
    pub digest: String,
}

/// The shop configuration and order sales fold the storefront listing projection depends on.
pub trait ListingSettings: Send + Sync {
    fn listing<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, ListingConfig>;
    /// Takes up to `limit` queued order sales entries inside the projection transaction.
    fn take_product_sales<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        limit: i64,
    ) -> PortFuture<'a, Vec<(String, String, i64)>>;
}

static LISTING: std::sync::OnceLock<Arc<dyn ListingSettings>> = std::sync::OnceLock::new();

/// Registers the server's listing settings at startup; the first registration wins.
pub fn register_listing(settings: Arc<dyn ListingSettings>) {
    let _ = LISTING.set(settings);
}

/// The registered listing settings; `None` before registration (reads then stay live).
pub fn listing_settings() -> Option<&'static dyn ListingSettings> {
    LISTING.get().map(|s| &**s)
}

/// The apps of the shopping surfaces a feed publishes to. The server routes each call through the
/// permission-aware app gateway to the surface's provider; the catalog never sees credentials.
pub trait FeedSurfaces: Send + Sync {
    /// Calls `action` (`map`, `push` or `diagnostics`) of the surface app installed in the shop.
    fn call<'a>(
        &'a self,
        tenant: &'a str,
        app: &'a str,
        action: &'a str,
        input: serde_json::Value,
    ) -> PortFuture<'a, serde_json::Value>;
}

/// A structured model answer and the model that gave it.
pub struct ModelAnswer {
    pub value: serde_json::Value,
    pub model: String,
}

/// The shop's configured model, for optional feed enrichment. Answers are proposals only.
pub trait FeedModel: Send + Sync {
    fn propose<'a>(
        &'a self,
        tenant: &'a str,
        choice: serde_json::Value,
        system: &'a str,
        user: String,
        schema: serde_json::Value,
    ) -> PortFuture<'a, ModelAnswer>;
}

/// The ports product feeds publish and enrich through.
pub struct FeedPorts {
    pub surfaces: Arc<dyn FeedSurfaces>,
    pub model: Arc<dyn FeedModel>,
}

static FEEDS: std::sync::OnceLock<FeedPorts> = std::sync::OnceLock::new();

/// Registers the server's feed ports at startup; the first registration wins.
pub fn register_feeds(ports: FeedPorts) {
    let _ = FEEDS.set(ports);
}

/// The registered feed ports; `None` before registration (feeds then only build and validate).
pub fn feed_ports() -> Option<&'static FeedPorts> {
    FEEDS.get()
}
