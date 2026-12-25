//! Final admission and one atomic order, cart, payment-attempt, outbox and stock commit; the product stock locks are taken last so they are held only for the stock statements and the commit; no external provider call.
use super::{Locked, Placed, Priced};
use crate::domain::admin_order::{admit_payment, order as admin_order};
use crate::domain::buyer;
use crate::domain::quote_view::{OrderRef, quote_view};
use crate::domain::review_binding::validate as validate_review;
use crate::domain::session_review::Review;
use crate::ports::Purchase;
use crate::ports::{CompanyPurchase, procurement};
use crate::ports::{PurchasePayments, payments};
use crate::service::delivery::dates_in;
use crate::store::customer_snapshot::snapshot as customer_snapshot;
use crate::store::purchase;
use crate::store::session::admit_channel;
use crate::types::events::OrderPlaced;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};
use veyndo_catalog::store::categories::of_products;
use veyndo_catalog::store::purchase_products as product_locks;
use veyndo_core::document::{merge, view};
use veyndo_core::document_slot::field;
use veyndo_core::party::{CommercialScope, PartyContext};
use veyndo_core::shop_scope::{channel, header};
use veyndo_core::store::environments::live_parent;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict, process_config, uid};
use veyndo_orders::domain::obligations::Obligation;
use veyndo_orders::domain::order_fields::order_fields;
use veyndo_orders::store::placement::{self, NewOrder};
use veyndo_pricing::domain::cart::Item;
use veyndo_pricing::domain::money::Money;
use veyndo_pricing::verified_kernel;
use veyndo_shop::types::cart::StoredCart;

/// The legal policy version a purchase froze.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct LegalSnapshot {
    policy_version: Value,
}

/// Prepares the provider payment of an external order and stores the order with it.
async fn prepare_external(
    port: &dyn PurchasePayments,
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    h: &RequestContext,
    c: &StoredCart,
    (q, order): (&Value, &mut Value),
    minor: i64,
    review: Option<&Review>,
) -> Result<()> {
    let requested_origin =
        header(h, "origin").filter(|_| quote_view(q).method().provider.is_string());
    port.prepare_payment(tx, c, order, minor, requested_origin)
        .await?;
    if let Some(review) = review {
        review.check_prepared_payment(
            &view::<OrderRef>(order).payment,
            process_config::get().strict,
        )?;
    }
    port.funding_and_risk(tx, h, c, order).await?;
    order_fields(order);
    let id = view::<OrderRef>(order).id;
    placement::update_order(tx, id.as_str(), order).await?;
    Ok(())
}

/// The review binding and the tenant policy of a business cart.
async fn admit<P: Purchase>(
    port: &P,
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    h: &RequestContext,
    locked: (&StoredCart, &P::Prepared),
    priced: &Priced<'_>,
    review: Option<&Review>,
) -> Result<()> {
    let (c, modules) = locked;
    let (q, minor) = (&priced.q, priced.minor);
    validate_review(h, c, q, minor)?;
    if let Some(review) = review {
        admit_channel(tx, c).await?;
        review.check_quote(
            q,
            &view::<LegalSnapshot>(&priced.legal_snapshot).policy_version,
            minor,
        )?;
    }
    if priced.config.is_business(&c.data.group) {
        let digest = port.policy_digest(tx, &c.tenant).await?;
        port.approve(modules, &digest, minor)?;
    }
    Ok(())
}

/// The payment admission after the company budget: merchant payment, sandbox, provider, settlement and contact data.
async fn admit_payment_contact<P: Purchase>(
    port: &P,
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    h: &RequestContext,
    c: &StoredCart,
    priced: &Priced<'_>,
) -> Result<bool> {
    let (q, minor) = (&priced.q, priced.minor);
    admit_payment(c, q)?;
    let method = quote_view(q).method();
    let external = method.mode == "app";
    if external && live_parent(tx, &c.tenant).await?.is_some() {
        return Err(bad("External payments are disabled in private sandboxes"));
    }
    if external && method.provider.is_null() {
        payments::require(priced.payments)?
            .provider_ready(&c.tenant, &priced.selected.payment_method_id)?;
    }
    // Financial providers/manual invoices require usable contact and billing data.
    // The explicit simulated demo method keeps legacy headless fixture carts compatible.
    port.settlement(h, c, q, &priced.config, minor)?;
    if !verified_kernel::checkout_contact_admissible(
        method.mode == "simulated" || (method.mode == "cash" && h.pos.is_some()),
        c.data.email.is_some(),
        priced.selected.billing_address.is_some(),
    ) {
        return Err(bad("Customer email and billing address required"));
    }
    Ok(external)
}

/// The order document before its lines touch stock: quote, payment state, lifecycle, money, legal, company and customer.
fn order_document(
    c: &StoredCart,
    priced: &Priced<'_>,
    id: &str,
    number: &str,
    reader: CartReader<'_>,
    review: Option<&Review>,
) -> Result<Value> {
    let mut cart = priced.q.clone();
    if let Some(zone) = reader.time_zone {
        // The buyer's own day of a booked time; the reviewed cart named it without knowing where they are.
        dates_in(field(&mut cart, "deliveries")?, zone)?;
    }
    let quoted = quote_view(&cart);
    let simulated = quoted.method().mode == "simulated";
    merge(&mut cart, reader)?;
    let mut order = json!({"id":id,"orderNumber":number,"cart":cart,"state":"placed","channel":c.data.channel,"revision":1,"deliveries":quoted.deliveries,"payment":{"method":quoted.payment_method,"provider":if simulated{"simulated"}else{"manual"},"state":if simulated{"authorized"}else{"pending"},"realMoneyCharged":false},"customerGroup":c.data.group});
    if let Some(review) = review {
        merge(
            &mut order,
            CheckoutSession {
                checkout_session_id: review.session(),
            },
        )?;
    }
    Ok(order)
}

/// The language and the time zone the buyer read the cart in, so that a message about the order names its times as they did.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CartReader<'a> {
    locale: Option<&'a String>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "zone_name")]
    time_zone: Option<Tz>,
}

fn zone_name<S: Serializer>(zone: &Option<Tz>, to: S) -> std::result::Result<S::Ok, S::Error> {
    zone.map(|zone| zone.name()).serialize(to)
}

/// The time zone a client states, if it is one; an unknown name never stops a purchase.
fn stated_zone(h: &RequestContext) -> Option<Tz> {
    header(h, "x-commerce-time-zone")?.parse().ok()
}

/// The checkout session that placed an order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckoutSession<'a> {
    checkout_session_id: &'a str,
}

/// The exact minor total a purchase froze into its quote price.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FrozenTotal {
    total_minor: String,
}

/// The money, currency, legal and company terms an order is placed under.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderTerms<'a> {
    money: &'a Money,
    currency_context: Value,
    legal: &'a Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    b2b: Option<OrderCompany<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    obligations: Option<Vec<Obligation>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    party_context: Option<PartyContext>,
}

/// The company purchase an order belongs to.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderCompany<'a> {
    company_id: &'a str,
    unit_id: &'a str,
    purchase_order: &'a str,
    approval_id: Option<&'a str>,
    quote_id: Option<&'a str>,
}

impl<'a> OrderCompany<'a> {
    fn of(p: &'a dyn CompanyPurchase) -> Self {
        OrderCompany {
            company_id: p.company_id(),
            unit_id: &p.context().unit_id,
            purchase_order: &p.context().purchase_order,
            approval_id: p.approval(),
            quote_id: p.context().quote_id.as_deref(),
        }
    }
}

/// How long a purchase waits for the stock locks of a product other purchases hold; a hot SKU
/// answers 503 "retry" (nothing was placed; the same idempotency key may repeat) instead of
/// parking every pooled connection behind one row.
const STOCK_LOCK_WAIT: &str = "3s";

/// Locks the priced products and parents in id order, proves that none changed its content since
/// it was priced, that each is still active and visible, and that the locked stock covers every
/// line; then allocates and takes the stock. An order of which no line takes stock proves the same
/// and takes nothing. Called last, so the row locks cover only the stock statements and the commit.
async fn take_stock(
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    h: &RequestContext,
    c: &StoredCart,
    priced: &Priced<'_>,
    order: &str,
) -> Result<()> {
    let takes = (priced.items.iter()).any(Item::requires_stock_reservation);
    let clocks = &priced.clocks;
    let ids: Vec<String> = clocks.iter().map(|(id, _)| id.clone()).collect();
    purchase::stock_lock_wait(tx, STOCK_LOCK_WAIT).await?;
    let locked = if takes {
        product_locks::lock_stock(tx, &c.tenant, &ids, channel(h)).await?
    } else {
        product_locks::lock_content(tx, &c.tenant, &ids, channel(h)).await?
    }
    .ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "This product is in high demand; retry the purchase".into(),
    ))?;
    if locked.iter().any(|r| !r.active) || locked.len() != clocks.len() {
        return Err(Error(StatusCode::NOT_FOUND, "Product unavailable".into()));
    }
    if locked
        .iter()
        .zip(clocks)
        .any(|(r, (id, clock))| r.id != *id || r.content_revision != *clock)
    {
        return Err(conflict("Product changed during checkout; review again"));
    }
    if locked.iter().any(|r| r.hidden) {
        return Err(Error(
            StatusCode::NOT_FOUND,
            "Product hidden in this sales channel".into(),
        ));
    }
    if !takes {
        return Ok(());
    }
    super::price::check_stock(&priced.items, |id| {
        locked
            .iter()
            .find(|r| r.id == id)
            .map(|r| i64::from(r.stock))
    })?;
    priced
        .stock
        .reserve(tx, &c.tenant, order, &priced.items)
        .await
}

fn build_party_context(
    c: &StoredCart,
    h: &RequestContext,
    company: Option<&str>,
    prepared_locale: Option<&String>,
    priced: &Priced<'_>,
) -> PartyContext {
    PartyContext {
        economic_party: buyer::economic_party(c, company),
        acting_actor: buyer::acting_actor(c, h.agent_purchase.is_some()),
        scope: CommercialScope {
            channel: c.data.sales_channel.clone(),
            locale: prepared_locale.cloned().unwrap_or_else(|| "en-US".into()),
            region: priced
                .selected
                .billing_address
                .as_ref()
                .map(|a| a.country.clone())
                .unwrap_or_else(|| "DE".into()),
            currency: priced.money.currency().code().into(),
        },
    }
}

/// Commits the order with its stock, company budget, promotion uses, downloads, payment and outbox event.
pub(super) async fn run<P: Purchase>(
    port: &P,
    h: &RequestContext,
    key: &str,
    locked: Locked<P::Prepared>,
    mut priced: Priced<'_>,
    review: Option<&Review>,
) -> Result<Placed> {
    let Locked {
        mut tx,
        cart: mut c,
        prepared,
        fingerprint,
    } = locked;
    admit(port, &mut tx, h, (&c, &prepared.modules), &priced, review).await?;
    let minor = priced.minor;
    merge(
        field(&mut priced.q, "price")?,
        FrozenTotal {
            total_minor: minor.to_string(),
        },
    )?;
    let total = u64::try_from(minor).map_err(|_| bad("Invalid company total"))?;
    let procurement = match procurement::for_cart(&c, Some(h))? {
        Some(port) => Some(port.check_locked(&mut tx, h, &c, &priced.q, total).await?),
        None => None,
    };
    let external = admit_payment_contact(port, &mut tx, h, &c, &priced).await?;
    let customer = customer_snapshot(&mut tx, &c, &priced.selected).await?;
    let id = uid();
    // Explicit simulated authorization: no external money is charged.
    let prefix = veyndo_orders::store::company::order_prefix(&mut tx, &c.tenant).await?;
    let number = veyndo_orders::domain::company_model::order_number(&prefix, &id);
    let mut order = order_document(
        &c,
        &priced,
        &id,
        &number,
        CartReader {
            locale: prepared.locale_chain.first(),
            time_zone: stated_zone(h),
        },
        review,
    )?;
    port.bind_order(&mut tx, &c.tenant, &mut order).await?;
    admin_order(&c, &mut order)?;
    let has_typed_offers = priced.items.iter().any(|i| i.offer.is_some());
    let obligations =
        has_typed_offers.then(|| Obligation::from_items(&c.tenant, &id, &priced.items));
    let company = procurement.as_deref().map(CompanyPurchase::company_id);
    let party_context = has_typed_offers
        .then(|| build_party_context(&c, h, company, prepared.locale_chain.first(), &priced));
    merge(
        &mut order,
        OrderTerms {
            money: &priced.money,
            currency_context: quote_view(&priced.q).currency_context,
            legal: &priced.legal_snapshot,
            b2b: procurement.as_deref().map(OrderCompany::of),
            obligations,
            party_context,
        },
    )?;
    if let (Some(order), Some(customer)) = (order.as_object_mut(), customer.as_object()) {
        order.extend(customer.clone());
    }
    port.settle(&mut tx, h, &c, &mut order).await?;
    order_fields(&mut order);
    placement::insert_order(
        &mut tx,
        &NewOrder {
            id: &id,
            tenant: &c.tenant,
            cart: &c.id,
            key,
            fingerprint: &fingerprint,
            data: &order,
        },
    )
    .await?;
    if let Some(purchase) = procurement {
        purchase.record(&mut tx, &c, &id).await?;
    }
    if let Some(promotions) = priced.promotions {
        promotions
            .record(&mut tx, &c.tenant, &id, &priced.q)
            .await?;
    }
    let products: Vec<String> = priced.items.iter().map(|i| i.id.clone()).collect();
    priced
        .downloads
        .grant(&mut tx, &c.tenant, &products, &id)
        .await?;
    if external {
        // The provider and the risk check read the addresses the order was placed with.
        let mut bought = c.clone();
        bought.data.checkout = Some(priced.selected.clone());
        prepare_external(
            payments::require(priced.payments)?,
            &mut tx,
            h,
            &bought,
            (&priced.q, &mut order),
            minor,
            review,
        )
        .await?;
    }
    if h.agent_purchase.is_some() {
        let categories = of_products(&mut tx, &c.tenant, &products).await?;
        payments::require(priced.payments)?
            .admit_agent(
                &mut tx,
                h,
                &c,
                &order,
                (minor, priced.money.currency().code()),
                &categories,
            )
            .await?;
    }
    c.data.order = Some(order.clone());
    purchase::complete_cart(&mut tx, &c.id, &json!(c.data)).await?;
    if !external {
        // The variant's purchase counter is an outbox projection (cognition lane), not a hot row here.
        purchase::reward_exposure(&mut tx, &c.tenant, &c.data.session, &id).await?;
    }
    let placed = OrderPlaced {
        order_id: &id,
        total_minor: minor,
    };
    veyndo_core::events::emit(&mut *tx, &c.tenant, &placed).await?;
    if h.pos.is_some() {
        // The buyer stands at the till: what is paid leaves with them.
        let taken =
            veyndo_orders::service::transitions::taken_along(&mut tx, h, (&c.tenant, &id)).await?;
        order = taken.unwrap_or(order);
        c.data.order = Some(order.clone());
    }
    port.fence(&mut tx).await?;
    take_stock(&mut tx, h, &c, &priced, &id).await?;
    tx.commit().await?;
    Ok(Placed {
        order,
        cart: c,
        method: priced.selected.payment_method_id,
    })
}

#[cfg(test)]
mod tests {
    use super::{CartReader, CheckoutSession, FrozenTotal, OrderCompany, OrderTerms, stated_zone};
    use serde_json::json;
    use veyndo_core::document::merge;
    use veyndo_core::document_slot::field;
    use veyndo_pricing::domain::money::{Currency, Money};

    #[test]
    fn an_order_keeps_the_time_zone_of_its_buyer_and_no_other_word() {
        let stated = |zone: &str| {
            let mut h = veyndo_core::RequestContext::new();
            h.insert("x-commerce-time-zone", zone.parse().unwrap());
            stated_zone(&h)
        };
        assert_eq!(stated("Europe/Berlin"), Some(chrono_tz::Europe::Berlin));
        assert_eq!(stated("Mars/Olympus"), None);
        assert_eq!(stated_zone(&veyndo_core::RequestContext::new()), None);
        let mut cart = json!({"id": "c1"});
        let locale = "de-DE".to_string();
        let time_zone = stated("America/New_York");
        let locale = Some(&locale);
        merge(&mut cart, CartReader { locale, time_zone }).unwrap();
        assert_eq!(cart["timeZone"], "America/New_York");
    }

    /// Each typed order patch writes exactly the document the indexed assignments wrote.
    #[test]
    fn typed_order_patches_match_the_indexed_writes() {
        let money = Money::new(1250, Currency::new("EUR", 2).unwrap());
        let legal = json!({"policyVersion":"v1","consent":{"decided":false}});
        let base =
            json!({"id":"o1","cart":{"id":"c1","price":{"totalPrice":12.5}},"state":"placed"});
        let locale = "de-DE".to_string();
        for (with_locale, review, company) in [(true, true, true), (false, false, false)] {
            let locale = with_locale.then_some(&locale);
            let mut indexed = base.clone();
            if review {
                indexed["checkoutSessionId"] = json!("session-1");
            }
            indexed["cart"]["locale"] = json!(locale);
            indexed["cart"]["price"]["totalMinor"] = json!("1250");
            indexed["money"] = json!(money);
            indexed["currencyContext"] = json!({"base":"EUR"});
            indexed["legal"] = legal.clone();
            if company {
                indexed["b2b"] = json!({"companyId":"co","unitId":"u","purchaseOrder":"PO-1","approvalId":null,"quoteId":"q"});
            }
            let mut typed = base.clone();
            if review {
                merge(
                    &mut typed,
                    CheckoutSession {
                        checkout_session_id: "session-1",
                    },
                )
                .unwrap();
            }
            let time_zone = None;
            merge(
                field(&mut typed, "cart").unwrap(),
                CartReader { locale, time_zone },
            )
            .unwrap();
            merge(
                field(field(&mut typed, "cart").unwrap(), "price").unwrap(),
                FrozenTotal {
                    total_minor: "1250".into(),
                },
            )
            .unwrap();
            merge(
                &mut typed,
                OrderTerms {
                    money: &money,
                    currency_context: json!({"base":"EUR"}),
                    legal: &legal,
                    b2b: company.then_some(OrderCompany {
                        company_id: "co",
                        unit_id: "u",
                        purchase_order: "PO-1",
                        approval_id: None,
                        quote_id: Some("q"),
                    }),
                    obligations: None,
                    party_context: None,
                },
            )
            .unwrap();
            assert_eq!(typed, indexed);
        }
    }
}
