//! The price a page shows for a product is the one the cart of its reader will charge. That depends on what the cart holds:
//! goods are taxed where they go, a purchase of which nothing travels by the address of the invoice.
use crate::domain::cart_quote::quote;
use crate::domain::quote_view::{digital, quote_view};
use crate::domain::tax_lines::{conditional, tax_products, taxed_alike};
use crate::domain::travel::{invoiced, requires_shipping, undelivered};
use crate::store::tax_conditions::tax_settings_for_cart;
use serde_json::{Value, json};
use veyndo_catalog::ports::Catalog;
use veyndo_catalog::service::catalog_reads;
use veyndo_core::{Result, economic_time};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::service::conversion::product_price;
use veyndo_pricing::types::currency::Definition;
use veyndo_shop::Settings;
use veyndo_shop::domain::checkout_selection::resolve_selection;
use veyndo_shop::types::cart::{Cart, Item, StoredCart, selection};
use veyndo_shop::types::settings::CheckoutSelection;

/// Who reads a page: the shop, the languages, and the cart if the reader has one.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    pub tenant: &'a str,
    pub chain: &'a [String],
    pub cart: Option<&'a StoredCart>,
}

impl Reader<'_> {
    /// The customer group whose prices count.
    pub fn group(&self) -> &str {
        self.cart.map_or("consumer", |cart| &cart.data.group)
    }

    /// A one-line preview cart that prices a product at one quantity for the reader's group and currency.
    pub fn preview(&self, id: &str, quantity: u32, currency: &str) -> StoredCart {
        let data = Cart {
            admin_actor: None,
            coupons: vec![],
            pos_actor: None,
            pos_discount: None,
            b2b: None,
            currency: currency.into(),
            sales_channel: "default".into(),
            app_configurations: self
                .cart
                .filter(|cart| cart.status == "open")
                .map(|cart| cart.data.app_configurations.clone())
                .unwrap_or_default(),
            items: vec![Item {
                id: id.into(),
                quantity,
                offer: None,
            }],
            group: self.group().into(),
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
            tenant: self.tenant.into(),
            token: String::new(),
            revision: 0,
            status: "preview".into(),
            data,
        }
    }

    /// The tax settings for a cart: rule conditions are settled on it.
    async fn taxes(
        &self,
        c: &Catalog,
        cart: Option<&StoredCart>,
        lines: &[Product],
        s: &Settings,
    ) -> Result<Settings> {
        match cart {
            Some(cart) if conditional(s) => {
                tax_settings_for_cart(&mut *c.core.db.begin().await?, cart, lines, s).await
            }
            _ => Ok(s.clone()),
        }
    }
}

/// The products of a page at the prices of its reader.
pub struct ShownPrices<'a> {
    reader: Reader<'a>,
    settings: &'a Settings,
    /// Each product at the price the cart charges for it beside what it holds.
    pub products: Vec<Product>,
    chosen: CheckoutSelection,
    elsewhere: Option<Elsewhere>,
}

/// The prices of a reader whose goods are taxed in one place and whose invoice is taxed in another.
struct Elsewhere {
    /// The selection of a purchase of which nothing travels.
    undelivered: CheckoutSelection,
    /// Whether something in the open cart travels, so that a download is priced with it.
    goods: bool,
    /// Each product at the price of the other kind of purchase: one of which nothing travels, for a download without goods in
    /// the cart one with a delivery.
    products: Vec<Product>,
}

impl Elsewhere {
    /// Whether the product, bought by itself, is priced as a purchase of which nothing travels.
    fn stays(&self, p: &Product) -> bool {
        !self.goods && digital(&p.extra)
    }
}

/// Prices the products of a page. A reader whose addresses are taxed alike costs no further read.
pub async fn shown_prices<'a>(
    c: &Catalog,
    reader: Reader<'a>,
    products: &[Product],
    settings: &'a Settings,
) -> Result<ShownPrices<'a>> {
    let Reader {
        tenant,
        chain,
        cart,
    } = reader;
    let today = economic_time::now(&c.core.db, tenant).await?.date_naive();
    let chosen = cart.map_or_else(CheckoutSelection::defaults, |cart| selection(&cart.data));
    let chosen = resolve_selection(chosen, reader.group(), settings);
    let mut other = cart.and_then(|cart| undelivered(&cart.data, &settings.countries));
    if let Some(counts) = &other
        && taxed_alike(&chosen, &invoiced(counts.clone()), settings, today)?
    {
        other = None;
    }
    let lines = match cart {
        Some(cart) if other.is_some() || conditional(settings) => {
            let ids: Vec<String> = cart.data.items.iter().map(|i| i.id.clone()).collect();
            catalog_reads::for_cart(c, tenant, chain, &ids).await?
        }
        _ => vec![],
    };
    let taxes = reader.taxes(c, cart, &lines, settings).await?;
    let mut shown = ShownPrices {
        reader,
        settings,
        products: tax_products(products, &chosen, &taxes, today)?,
        chosen,
        elsewhere: None,
    };
    if let (Some(cart), Some(undelivered)) = (cart, other) {
        let mut counted = cart.clone();
        counted.data.checkout = Some(undelivered.clone());
        let taxes = reader.taxes(c, Some(&counted), &lines, settings).await?;
        let place = invoiced(undelivered.clone());
        let mut elsewhere = Elsewhere {
            undelivered,
            // What was ordered is no part of the next purchase.
            goods: cart.status == "open"
                && !cart.data.items.is_empty()
                && requires_shipping(&cart.data.items, &lines),
            products: vec![],
        };
        let mut priced = tax_products(products, &place, &taxes, today)?;
        for (own, other) in shown.products.iter_mut().zip(&mut priced) {
            if elsewhere.stays(own) {
                std::mem::swap(own, other);
            }
        }
        elsewhere.products = priced;
        shown.elsewhere = Some(elsewhere);
    }
    Ok(shown)
}

impl ShownPrices<'_> {
    /// The selection the price of a product goes by.
    pub fn selection(&self, p: &Product) -> &CheckoutSelection {
        match &self.elsewhere {
            Some(elsewhere) if elsewhere.stays(p) => &elsewhere.undelivered,
            _ => &self.chosen,
        }
    }

    /// `withoutDelivery`, or `withDelivery` where the product by itself goes without one: what it costs in an offer that is
    /// bought in the other way. The page knows its offers and picks the price; the cart decides by its lines. Nothing is said
    /// where that is the same price.
    pub fn elsewhere(&self, id: &str, currency: &Definition) -> Result<Value> {
        let own = self.products.iter().position(|p| p.id == id);
        let (Some(elsewhere), Some(at)) = (&self.elsewhere, own) else {
            return Ok(json!({}));
        };
        let (own, p) = (&self.products[at], &elsewhere.products[at]);
        if (own.price, own.tax_rate) == (p.price, p.tax_rate) {
            return Ok(json!({}));
        }
        let preview = self.reader.preview(id, p.min_purchase, &currency.code);
        let q = quote(&preview, std::slice::from_ref(p), self.settings)?;
        let priced = json!({
            "price":product_price(p, &self.settings.currencies, currency)?,"tax_rate":p.tax_rate,
            "calculated_price":quote_view(&q).first_line().price,
        });
        Ok(if elsewhere.stays(own) {
            json!({ "withDelivery": priced })
        } else {
            json!({ "withoutDelivery": priced })
        })
    }
}
