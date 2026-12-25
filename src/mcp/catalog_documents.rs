//! Catalog UI documents of commerce tool results: `_meta["ai.veyndo/ui"]` for MCP App hosts that announced support.
//!
//! A call announces MCP App support the stateless (2026-07-28) way: its `_meta` carries
//! `io.modelcontextprotocol/clientCapabilities` with the `io.modelcontextprotocol/ui` extension and the MCP App
//! media type. Only then does a successful result of a document tool gain a `veyndo:components/1` document plus the
//! data it binds, derived from the same answer the model sees; `content` and `structuredContent` stay unchanged.
//! Every document passes the catalog validator first (mcp-app surface, the data it ships, the shop origin); a
//! document that does not pass is left out, never sent. The view renders it through `ui://veyndo/kit/storefront`.
use super::storefront_views;
use crate::apps::mcp_views::{EXTENSION, MIME};
use crate::storefront_islands;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{header, tenant};
use veyndo_pricing::money::{Currency, Money};
use veyndo_ui_catalog::{Admission, Data, MCP_META_KEY, Node, Surface, tree, validate};

/// The tools whose results carry a document for clients that announced MCP App support.
pub(super) const TOOLS: [&str; 9] = [
    "catalog.search",
    "catalog.detail",
    "cart.create",
    "cart.quote",
    "cart.replace",
    "checkout.options",
    "merchant.order",
    "merchant.orders",
    "merchant.products",
];
/// The most list rows one document shows; the full list stays in the structured result.
const ROWS: usize = 12;

#[derive(Deserialize, Default)]
#[serde(default)]
struct CallParams {
    #[serde(rename = "_meta", deserialize_with = "lenient")]
    meta: Map<String, Value>,
}

/// Whether the `tools/call` parameters announce MCP App support (UI extension with the MCP App media type).
pub(super) fn announced(params: &Value) -> bool {
    let params: CallParams = view(params);
    params
        .meta
        .get("io.modelcontextprotocol/clientCapabilities")
        .and_then(|capabilities| capabilities.get("extensions"))
        .and_then(|extensions| extensions.get(EXTENSION))
        .and_then(|extension| extension.get("mimeTypes"))
        .and_then(Value::as_array)
        .is_some_and(|types| types.iter().any(|mime| mime == MIME))
}

/// Interface words of the documents, in the request's language.
struct Words {
    delivery: &'static str,
    payment: &'static str,
    open_in_shop: &'static str,
    total: &'static str,
    in_stock: &'static str,
    active: &'static str,
    inactive: &'static str,
}
fn words(locale: &str) -> Words {
    match locale.split(['-', '_']).next().unwrap_or("") {
        "de" => Words {
            delivery: "Lieferung",
            payment: "Zahlung",
            open_in_shop: "Im Shop ansehen",
            total: "Summe",
            in_stock: "auf Lager",
            active: "Aktiv",
            inactive: "Inaktiv",
        },
        "es" => Words {
            delivery: "Envío",
            payment: "Pago",
            open_in_shop: "Ver en la tienda",
            total: "Total",
            in_stock: "en stock",
            active: "Activo",
            inactive: "Inactivo",
        },
        "fr" => Words {
            delivery: "Livraison",
            payment: "Paiement",
            open_in_shop: "Voir dans la boutique",
            total: "Total",
            in_stock: "en stock",
            active: "Actif",
            inactive: "Inactif",
        },
        _ => Words {
            delivery: "Delivery",
            payment: "Payment",
            open_in_shop: "View in shop",
            total: "Total",
            in_stock: "in stock",
            active: "Active",
            inactive: "Inactive",
        },
    }
}

/// Localized order and payment states; an unknown state shows its identifier.
fn state_label(state: &str, locale: &str) -> String {
    let language = locale.split(['-', '_']).next().unwrap_or("");
    let label = match (language, state) {
        ("de", "open") => "Offen",
        ("de", "in_progress") => "In Bearbeitung",
        ("de", "completed") => "Abgeschlossen",
        ("de", "cancelled") => "Storniert",
        ("de", "authorized") => "Autorisiert",
        ("de", "paid") => "Bezahlt",
        ("de", "refunded") => "Erstattet",
        ("de", "failed") => "Fehlgeschlagen",
        ("es", "open") => "Abierto",
        ("es", "in_progress") => "En curso",
        ("es", "completed") => "Completado",
        ("es", "cancelled") => "Cancelado",
        ("es", "authorized") => "Autorizado",
        ("es", "paid") => "Pagado",
        ("es", "refunded") => "Reembolsado",
        ("es", "failed") => "Fallido",
        ("fr", "open") => "Ouverte",
        ("fr", "in_progress") => "En cours",
        ("fr", "completed") => "Terminée",
        ("fr", "cancelled") => "Annulée",
        ("fr", "authorized") => "Autorisé",
        ("fr", "paid") => "Payé",
        ("fr", "refunded") => "Remboursé",
        ("fr", "failed") => "Échoué",
        (_, "open") => "Open",
        (_, "in_progress") => "In progress",
        (_, "completed") => "Completed",
        (_, "cancelled") => "Cancelled",
        (_, "authorized") => "Authorized",
        (_, "paid") => "Paid",
        (_, "refunded") => "Refunded",
        (_, "failed") => "Failed",
        _ => return state.to_string(),
    };
    label.to_string()
}

/// A checkout method as `checkout.options` answers it, already in the request's language.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Method {
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    description: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Options {
    #[serde(deserialize_with = "lenient_list")]
    shipping: Vec<Method>,
    #[serde(deserialize_with = "lenient_list")]
    payments: Vec<Method>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OrderLine {
    #[serde(deserialize_with = "lenient")]
    label: Option<String>,
    #[serde(deserialize_with = "lenient")]
    quantity: Option<u64>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct OrderCurrency {
    #[serde(deserialize_with = "lenient")]
    code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    scale: Option<u8>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct OrderMoney {
    #[serde(deserialize_with = "lenient")]
    currency: OrderCurrency,
    #[serde(deserialize_with = "lenient")]
    minor: Option<i64>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct OrderPayment {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}
/// The order fields a merchant order document shows; no customer contact data.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Order {
    #[serde(deserialize_with = "lenient")]
    order_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    payment: OrderPayment,
    #[serde(deserialize_with = "lenient")]
    money: OrderMoney,
    #[serde(deserialize_with = "lenient_list")]
    line_items: Vec<OrderLine>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Orders {
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<Order>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Products {
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<ProductRow>,
}
/// A merchant product row as `merchant.products` answers it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ProductRow {
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    product_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    stock: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    active: Option<bool>,
}

/// A method as the document shows it: its localized name and description.
#[derive(Serialize)]
struct MethodView {
    name: String,
    description: String,
}
/// An order as the document shows it: number, localized states, line texts and the total.
#[derive(Serialize)]
struct OrderView {
    number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment: Option<String>,
    lines: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    total: Option<String>,
}
/// A merchant product row as the document shows it.
#[derive(Serialize)]
struct ProductView {
    name: String,
    detail: String,
    status: &'static str,
}

fn order_view(order: &Order, locale: &str, w: &Words) -> Option<OrderView> {
    let number = order
        .order_number
        .clone()
        .filter(|n| !n.trim().is_empty())?;
    let total = match (
        &order.money.currency.code,
        order.money.currency.scale,
        order.money.minor,
    ) {
        (Some(code), Some(scale), Some(minor)) => Currency::new(code, scale).ok().map(|currency| {
            format!(
                "{}: {} {code}",
                w.total,
                Money::new(minor, currency).decimal()
            )
        }),
        _ => None,
    };
    let lines = order
        .line_items
        .iter()
        .filter_map(|line| {
            Some(format!(
                "{} × {}",
                line.quantity.unwrap_or(1),
                line.label.as_deref()?
            ))
        })
        .take(ROWS)
        .collect();
    Some(OrderView {
        number,
        state: order.state.as_deref().map(|s| state_label(s, locale)),
        payment: order
            .payment
            .state
            .as_deref()
            .map(|s| state_label(s, locale)),
        lines,
        total,
    })
}

/// One order as a card: number, state badges, lines when `detail`, and the total.
fn order_card(order: &OrderView, at: &str, detail: bool) -> Node {
    let mut badges = Node::new("Stack").prop("direction", "row").prop("gap", "2");
    for (key, tone, present) in [
        ("state", "neutral", order.state.is_some()),
        ("payment", "accent", order.payment.is_some()),
    ] {
        if present {
            badges = badges.child(
                Node::new("Badge")
                    .bind("text", &format!("{at}/{key}"))
                    .prop("tone", tone),
            );
        }
    }
    let mut card = Node::new("Card")
        .bind("title", &format!("{at}/number"))
        .child(badges);
    if detail {
        for index in 0..order.lines.len() {
            card = card.child(Node::new("Text").bind("text", &format!("{at}/lines/{index}")));
        }
    }
    if order.total.is_some() {
        card = card.child(Node::new("Text").bind("text", &format!("{at}/total")));
    }
    card
}

/// A Card listing method names, with descriptions in muted text.
fn method_card(title: &str, key: &str, methods: &[MethodView]) -> Node {
    let mut card = Node::new("Card").prop("title", title);
    for (index, method) in methods.iter().enumerate() {
        card = card.child(Node::new("Text").bind("text", &format!("/{key}/{index}/name")));
        if !method.description.trim().is_empty() {
            card = card.child(
                Node::new("Text")
                    .bind("text", &format!("/{key}/{index}/description"))
                    .prop("tone", "muted"),
            );
        }
    }
    card
}

/// The CartSummary of a cart view: every host-data prop bound where the view has it.
fn cart_summary(cart: &storefront_islands::CartView) -> Node {
    let mut node = Node::new("CartSummary");
    let present = [
        ("currency", true),
        ("lines", true),
        ("subtotal", cart.subtotal.is_some()),
        ("discounts", true),
        ("shipping", cart.shipping.is_some()),
        ("tax", cart.tax.is_some()),
        ("total", true),
        // The view of the main release knows one delivery and refuses a prop it does not know.
        ("delivery", cart.deliveries.len() == 1),
        ("deliveries", cart.deliveries.len() > 1),
    ];
    for (key, _) in present.into_iter().filter(|(_, present)| *present) {
        node = node.bind(key, &format!("/cart/{key}"));
    }
    node.prop("priceKind", cart.price_kind)
}

fn methods(list: &[Method]) -> Vec<MethodView> {
    list.iter()
        .filter_map(|m| {
            Some(MethodView {
                name: m.name.clone().filter(|n| !n.trim().is_empty())?,
                description: m.description.clone().unwrap_or_default(),
            })
        })
        .take(ROWS)
        .collect()
}

fn product_view(p: &ProductRow, w: &Words) -> Option<ProductView> {
    let name = p.name.clone().filter(|n| !n.trim().is_empty())?;
    let mut parts = p
        .product_number
        .clone()
        .into_iter()
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>();
    if let Some(stock) = p.stock {
        parts.push(format!("{stock} {}", w.in_stock));
    }
    let status = if p.active.unwrap_or(true) {
        w.active
    } else {
        w.inactive
    };
    Some(ProductView {
        name,
        detail: parts.join(" · "),
        status,
    })
}

/// The document and its data for a tool answer, or `None` when the answer has nothing to show.
fn document(
    name: &str,
    answer: &Value,
    locale: &str,
    shop: &str,
    origin: Option<&str>,
) -> Option<(Value, Value)> {
    let w = words(locale);
    match name {
        "catalog.detail" => {
            let island = storefront_views::summary(answer, locale, origin)?;
            let mut root = Node::new("Stack").child(
                Node::new("ProductSummary")
                    .bind("product", "/product")
                    .prop("priceKind", island.price_kind),
            );
            if let Some(url) = storefront_views::product_link(shop, &island.product.id, origin) {
                root = root.child(
                    Node::new("LinkButton")
                        .prop("label", w.open_in_shop)
                        .prop("href", url),
                );
            }
            Some((tree(root), json!({"product": island.product})))
        }
        "catalog.search" => {
            let cards = storefront_views::cards(answer, locale, shop, origin)
                .into_iter()
                .take(ROWS)
                .collect::<Vec<_>>();
            if cards.is_empty() {
                return None;
            }
            let root = Node::new("Stack")
                .prop("gap", "3")
                .children(cards.iter().enumerate().map(|(index, card)| {
                    Node::new("ProductCard")
                        .bind("product", &format!("/products/{index}/product"))
                        .prop("priceKind", card.price_kind)
                }));
            let products = cards
                .iter()
                .map(|card| json!({"product": card.product}))
                .collect::<Vec<_>>();
            Some((tree(root), json!({"products": products})))
        }
        "cart.create" | "cart.quote" | "cart.replace" => {
            let cart = storefront_views::cart(answer, locale, origin)?;
            Some((tree(cart_summary(&cart)), json!({"cart": cart})))
        }
        "checkout.options" => {
            let options: Options = view(answer);
            let (shipping, payments) = (methods(&options.shipping), methods(&options.payments));
            if shipping.is_empty() && payments.is_empty() {
                return None;
            }
            let mut root = Node::new("Stack").prop("gap", "3");
            if !shipping.is_empty() {
                root = root.child(method_card(w.delivery, "shipping", &shipping));
            }
            if !payments.is_empty() {
                root = root.child(method_card(w.payment, "payments", &payments));
            }
            Some((
                tree(root),
                json!({"shipping": shipping, "payments": payments}),
            ))
        }
        "merchant.order" => {
            let order = order_view(&view(answer), locale, &w)?;
            Some((
                tree(order_card(&order, "/order", true)),
                json!({"order": order}),
            ))
        }
        "merchant.orders" => {
            let page: Orders = view(answer);
            let orders = page
                .elements
                .iter()
                .filter_map(|o| order_view(o, locale, &w))
                .take(ROWS)
                .collect::<Vec<_>>();
            if orders.is_empty() {
                return None;
            }
            let root = Node::new("Stack").prop("gap", "3").children(
                orders
                    .iter()
                    .enumerate()
                    .map(|(index, order)| order_card(order, &format!("/orders/{index}"), false)),
            );
            Some((tree(root), json!({"orders": orders})))
        }
        "merchant.products" => {
            let page: Products = view(answer);
            let rows = page
                .elements
                .iter()
                .filter_map(|p| product_view(p, &w))
                .take(ROWS)
                .collect::<Vec<_>>();
            if rows.is_empty() {
                return None;
            }
            let root = Node::new("Stack")
                .prop("gap", "2")
                .children(rows.iter().enumerate().map(|(index, row)| {
                    let at = format!("/products/{index}");
                    let mut card = Node::new("Card")
                        .bind("title", &format!("{at}/name"))
                        .child(Node::new("Badge").bind("text", &format!("{at}/status")));
                    if !row.detail.is_empty() {
                        card = card.child(
                            Node::new("Text")
                                .bind("text", &format!("{at}/detail"))
                                .prop("tone", "muted"),
                        );
                    }
                    card
                }));
            Some((tree(root), json!({"products": rows})))
        }
        _ => None,
    }
}

/// The validated payload for a tool answer: document, data, locale and shop origins; `None` when nothing passes.
pub(super) fn payload(
    name: &str,
    answer: &Value,
    locale: &str,
    shop: &str,
    origin: Option<&str>,
) -> Option<Value> {
    let (document, data) = document(name, answer, locale, shop, origin)?;
    let origins = origin.map(str::to_string).into_iter().collect::<Vec<_>>();
    let admission = Admission {
        data: Data::Values(&data),
        origins: &origins,
        ..Admission::new(Surface::McpApp)
    };
    let report = validate(&document, &admission);
    if !report.ok() {
        tracing::warn!(tool = name, problems = %report.summary(), "catalog document withheld");
        return None;
    }
    Some(json!({"document": document, "data": data, "locale": locale, "origins": origins}))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AnswerLocale {
    #[serde(deserialize_with = "lenient")]
    locale: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ToolResult {
    is_error: bool,
    structured_content: Value,
}

/// Adds the document payload to a successful result of a document tool.
pub(super) fn attach(h: &RequestContext, name: &str, result: &mut Value, origin: Option<&str>) {
    if !TOOLS.contains(&name) {
        return;
    }
    let typed: ToolResult = view(result);
    let Ok(shop) = tenant(h) else { return };
    if typed.is_error {
        return;
    }
    let answer: AnswerLocale = view(&typed.structured_content);
    let locale = header(h, "x-commerce-locale")
        .or(answer.locale.as_deref())
        .unwrap_or("en-GB")
        .to_string();
    if let Some(payload) = payload(name, &typed.structured_content, &locale, &shop, origin)
        && let Some(meta) = result
            .as_object_mut()
            .map(|r| r.entry("_meta").or_insert_with(|| json!({})))
            .and_then(Value::as_object_mut)
    {
        meta.insert(MCP_META_KEY.into(), payload);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order() -> Value {
        json!({"orderNumber":"ATELIE-1","state":"open","payment":{"state":"authorized"},
            "money":{"currency":{"code":"EUR","scale":2},"minor":2500},
            "orderCustomer":{"email":"ada@example.test"},
            "lineItems":[{"label":"Field Notes","quantity":2}]})
    }

    #[test]
    fn only_calls_announcing_the_ui_extension_get_documents() {
        let announce = json!({"_meta":{"io.modelcontextprotocol/clientCapabilities":
            {"extensions":{EXTENSION:{"mimeTypes":[MIME]}}}}});
        assert!(announced(&announce));
        assert!(!announced(&json!({})));
        assert!(!announced(
            &json!({"_meta":{"io.modelcontextprotocol/clientCapabilities":
            {"extensions":{EXTENSION:{"mimeTypes":["text/html"]}}}}})
        ));
    }

    #[test]
    fn every_document_tool_yields_a_validated_document() {
        let origin = Some("https://shop.example");
        let detail = json!({"product":{"id":"coat","name":"Coat","media":[{"url":"/media/coat.webp"}],"stock":3,"price":249.0,"currency":"EUR"},
            "currencyContext":{"code":"EUR"},"calculatedPrices":[{"price":{"unitPrice":249.0}}],"taxStatus":"gross"});
        let summary = payload("catalog.detail", &detail, "de-DE", "s", origin).unwrap();
        assert_eq!(summary["document"]["format"], "veyndo-ui/1");
        assert_eq!(
            summary["data"]["product"]["image"],
            "https://shop.example/media/coat.webp"
        );
        assert_eq!(summary["origins"], json!(["https://shop.example"]));
        assert_eq!(
            summary["document"]["root"]["children"][1]["props"]["label"],
            "Im Shop ansehen"
        );
        let listing = json!({"currencyContext":{"code":"EUR"},"elements":[
            {"id":"bag","name":"Bag","price":10.0,"calculated_price":{"unitPrice":12.0},"stock":1}]});
        let cards = payload("catalog.search", &listing, "en-GB", "s", origin).unwrap();
        assert_eq!(
            cards["document"]["root"]["children"][0]["props"]["product"]["path"],
            "/products/0/product"
        );
        let cart = json!({"locale":"de-DE","lineItems":[{"id":"coat","label":"Coat","quantity":1,
            "price":{"unitPrice":249.0,"totalPrice":249.0}}],"price":{"currency":"EUR","totalPrice":249.0,"taxStatus":"gross"}});
        let summary = payload("cart.quote", &cart, "en-GB", "s", None).unwrap();
        assert_eq!(summary["document"]["root"]["component"], "CartSummary");
        // The view of the main release refuses a prop it does not know, so one delivery stays where it looks for it.
        let bound = |windows: Value| {
            let mut cart = cart.clone();
            cart["deliveries"] = windows;
            let summary = payload("cart.quote", &cart, "en-GB", "s", None).unwrap();
            let props = &summary["document"]["root"]["props"];
            [
                props.get("delivery").is_some(),
                props.get("deliveries").is_some(),
            ]
        };
        let window = |day: &str| json!({"shippingMethod":{"id":"standard"},"deliveryDate":{"earliest":day,"latest":day}});
        assert_eq!(bound(json!([])), [false, false]);
        assert_eq!(bound(json!([window("2026-12-29")])), [true, false]);
        let several = json!([window("2026-12-29"), window("2027-01-12")]);
        assert_eq!(bound(several), [false, true]);
        let options = json!({"shipping":[{"name":"Pickup","description":""},{"name":"Standard","description":"2-4 days"}],
            "payments":[{"name":"Invoice"}]});
        let methods = payload("checkout.options", &options, "es-ES", "s", None).unwrap();
        assert_eq!(
            methods["document"]["root"]["children"][0]["props"]["title"],
            "Envío"
        );
        let detail = payload("merchant.order", &order(), "en-GB", "s", None).unwrap();
        assert_eq!(detail["data"]["order"]["total"], "Total: 25.00 EUR");
        assert_eq!(detail["data"]["order"]["lines"], json!(["2 × Field Notes"]));
        // Customer contact data stays in the structured result; the document carries none.
        assert!(!detail.to_string().contains("ada@example.test"));
        let orders = payload(
            "merchant.orders",
            &json!({"elements":[order(), {"orderNumber":""}]}),
            "de-DE",
            "s",
            None,
        )
        .unwrap();
        assert_eq!(orders["data"]["orders"].as_array().unwrap().len(), 1);
        assert_eq!(orders["data"]["orders"][0]["payment"], "Autorisiert");
        let products = json!({"elements":[{"name":"Form Chair","product_number":"chair","stock":20,"active":true}]});
        let rows = payload("merchant.products", &products, "fr-FR", "s", None).unwrap();
        assert_eq!(rows["data"]["products"][0]["detail"], "chair · 20 en stock");
        assert!(payload("checkout.complete", &order(), "en-GB", "s", None).is_none());
        assert!(
            payload(
                "merchant.orders",
                &json!({"elements":[]}),
                "en-GB",
                "s",
                None
            )
            .is_none()
        );
    }

    #[test]
    fn a_document_that_fails_validation_is_withheld() {
        // Markup in a product name would pass into a Card title: the validator refuses it, so nothing is sent.
        let products = json!({"elements":[{"name":"<img src=x onerror=alert(1)>","stock":1}]});
        assert!(payload("merchant.products", &products, "en-GB", "s", None).is_none());
    }
}
