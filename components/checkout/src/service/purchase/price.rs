//! The authoritative quote: an unlocked product snapshot with its content clocks and channel admission, a fail-fast stock check, locked settings, contract prices, taxes, promotions, app hooks and the cashier discount; the product locks come last, in `commit`.
//!
//! The settings are locked before anything of a product. A release and a recording of the shop keep the same order. Products and their texts are read
//! without a lock: `commit` proves by the content clock of each product that neither changed.
use super::{Locked, Priced};
use crate::domain::cart_quote::quote_with;
use crate::domain::quote_view::quote_view;
use crate::domain::tax_lines::tax_products;
use crate::domain::travel::{counted, requires_shipping, taxed};
use crate::ports::procurement;
use crate::ports::{LockedQuote, Purchase};
use crate::ports::{Pricing, without_promotions};
use crate::ports::{offer_terms, validate_condition};
use crate::service::delivery::{dates_conn, enrich};
use crate::store::admin_order::admit_products;
use crate::store::legal_snapshot::snapshot as legal_snapshot;
use crate::store::payment_terms::agreed;
use crate::store::product_snapshot::snapshot as product_snapshot;
use crate::store::selected_customer::check as check_customer;
use crate::store::tax_conditions::tax_settings_for_cart;
use veyndo_catalog::store::purchase_products as product_locks;
use veyndo_core::shop_scope::{channel, header};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict, economic_time};
use veyndo_pricing::cart::Item;
use veyndo_pricing::catalog::Product;
use veyndo_pricing::service::conversion::amount;
use veyndo_pricing::verified_kernel;
use veyndo_shop::domain::geography::validate_address;
use veyndo_shop::store::settings::scoped_locked;
use veyndo_shop::types::cart::StoredCart;

/// Reads the cart's products and their parents without locks and checks that each is active and
/// visible in the channel; returns them with the content clocks `commit` proves under its locks.
async fn priced_products(
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    h: &RequestContext,
    c: &StoredCart,
) -> Result<(Vec<Product>, Vec<(String, i64)>)> {
    let ids: Vec<String> = c.data.items.iter().map(|i| i.id.clone()).collect();
    let parents = product_locks::parents(tx, &c.tenant, &ids).await?;
    let mut all = ids;
    all.extend(parents);
    all.sort();
    all.dedup();
    let rows = product_locks::snapshot(tx, &c.tenant, &all).await?;
    if rows.iter().any(|r| !r.active) {
        return Err(Error(StatusCode::NOT_FOUND, "Product unavailable".into()));
    }
    let read: Vec<String> = rows.iter().map(|r| r.product.id.clone()).collect();
    if product_locks::hidden(tx, &c.tenant, &read, channel(h)).await? {
        return Err(Error(
            StatusCode::NOT_FOUND,
            "Product hidden in this sales channel".into(),
        ));
    }
    let clocks = rows
        .iter()
        .map(|r| (r.product.id.clone(), r.content_revision))
        .collect();
    Ok((rows.into_iter().map(|r| r.product).collect(), clocks))
}

/// Every line that requires stock reservation still has the stock it asks for, by the stock each product holds.
pub(super) fn check_stock(items: &[Item], stock: impl Fn(&str) -> Option<i64>) -> Result<()> {
    for i in items {
        if !i.requires_stock_reservation() {
            continue;
        }
        let held = stock(&i.id).ok_or(bad("Unknown product"))?;
        if !u64::try_from(held)
            .is_ok_and(|stock| verified_kernel::stock_admissible(stock, u64::from(i.quantity)))
        {
            return Err(conflict("Insufficient stock"));
        }
    }
    Ok(())
}

/// Prices the locked cart; nothing it reads can change before the order commits.
pub(super) async fn run<'a, P: Purchase>(
    port: &'a P,
    h: &RequestContext,
    locked: &mut Locked<P::Prepared>,
) -> Result<Priced<'a>> {
    let c = &locked.cart;
    let tx = &mut locked.tx;
    let (rows, clocks) = priced_products(tx, h, c).await?;
    // Fail fast without waiting for a lock: a sold-out SKU rejects here; `commit` decides on locked stock.
    let items = c.data.items.clone();
    check_stock(&items, |id| {
        rows.iter().find(|p| p.id == id).map(|p| i64::from(p.stock))
    })?;
    // Configuration cannot change between this price calculation and order commit.
    let (config, settings_revision) =
        scoped_locked(tx, &c.tenant, &c.data.sales_channel, &validate_condition).await?;
    let mut ps = product_snapshot(
        tx,
        c,
        rows,
        &locked.prepared.language_chain,
        &locked.prepared.locale_chain,
    )
    .await?;
    admit_products(tx, c).await?;
    if let Some(port) = procurement::for_cart(c, Some(h))? {
        port.prices(tx, c, &mut ps).await?;
    }
    if c.data.admin_actor.is_some() {
        check_customer(tx, c).await?;
    }
    let code = config.currencies.selected(&c.data.currency)?.code.clone();
    if let Some(requested) = header(h, "x-commerce-currency")
        && requested != code
    {
        return Err(conflict("Checkout currency changed; review again"));
    }
    let payments = port.payments();
    let config = match payments {
        Some(provider) => provider.methods_locked(tx, c, &code, config).await?,
        None => {
            if h.agent_purchase.is_some()
                || c.data
                    .checkout
                    .as_ref()
                    .is_some_and(|s| s.payment_funding.is_some())
            {
                return Err(conflict("Checkout requires a payment provider"));
            }
            let mut local = config;
            crate::ports::payments::without_provider(&mut local.payments);
            local
        }
    };
    let mut config = config;
    agreed(tx, c, Some(h), &mut config.payments).await?;
    if h.pos.is_some() {
        port.register_locked(tx, h, c).await?;
    }
    let legal_snapshot = legal_snapshot(tx, c, &config, &ps).await?;
    let selected = counted(&c.data, &ps, &config.countries);
    // From here on the cart is the one the buyer reviewed: with the choices that count.
    let mut bought = c.clone();
    bought.data.checkout = Some(selected.clone());
    let c = &bought;
    for address in [&selected.address, &selected.billing_address]
        .into_iter()
        .flatten()
    {
        validate_address(
            &address.country,
            &address.country_state_id,
            &config.country_definitions,
        )?;
    }
    port.configurations_locked(tx, c, &locked.prepared.modules)
        .await?;
    if selected.shipping_method_id != "pickup"
        && selected.address.is_none()
        && requires_shipping(&c.data.items, &ps)
    {
        return Err(bad("Delivery address required"));
    }
    let taxes = tax_settings_for_cart(tx, c, &ps, &config).await?;
    let today = economic_time::now(&mut **tx, &c.tenant).await?.date_naive();
    let place = taxed(&c.data, &ps, &config.countries);
    let priced = tax_products(&ps, &place, &taxes, today)?;
    let terms = offer_terms(tx, c, &config.main_locale).await?;
    let base = enrich(
        quote_with(c, &priced, &config, &terms)?,
        c,
        &priced,
        &config,
        settings_revision,
    )?;
    let promotions = port.promotions();
    let promoted = match promotions {
        Some(provider) => provider.quote(tx, c, base, Pricing::Purchase).await?,
        None => without_promotions(&c.data.coupons, base)?,
    };
    let q = enrich(promoted, c, &priced, &config, settings_revision)?;
    let lockedq = LockedQuote {
        cart: c,
        products: &priced,
        settings: &config,
        revision: settings_revision,
    };
    let mut q = port
        .adjust_locked(tx, lockedq, q, &locked.prepared.modules)
        .await?;
    dates_conn(tx, &mut q).await?;
    let currency = config.currencies.selected(&c.data.currency)?;
    let money = amount(
        quote_view(&q)
            .price
            .total_price
            .as_f64()
            .ok_or(bad("Invalid total"))?,
        &currency.code,
        currency.scale,
    )?;
    let minor = money.minor();
    Ok(Priced {
        payments,
        promotions,
        stock: port.stock(),
        downloads: port.downloads(),
        items,
        q,
        config,
        money,
        minor,
        selected,
        legal_snapshot,
        clocks,
    })
}

#[cfg(test)]
mod tests {
    use super::check_stock;
    use veyndo_pricing::cart::Item;
    use veyndo_pricing::offer::{ChargeKind, CommitmentKind, OfferLineRef, SubjectRef, TermWindow};

    #[test]
    fn check_stock_skips_non_stock_offer_lines_and_enforces_physical_lines() {
        let rental = Item {
            id: "bike-09".into(),
            quantity: 1,
            offer: Some(OfferLineRef {
                line_id: "rental".into(),
                offer_id: "fleet-rental".into(),
                offer_version: 1,
                subject: SubjectRef::external(
                    "mobility-co",
                    "external:fleet-app",
                    "vehicle",
                    "bike-09",
                    "3",
                )
                .unwrap(),
                commitment: CommitmentKind::LoanAndReturn,
                charge: ChargeKind::Once,
                term: Some(TermWindow {
                    start_epoch_secs: 1_766_000_000,
                    end_epoch_secs: 1_766_172_800,
                }),
            }),
        };
        let physical = Item {
            id: "sensor-01".into(),
            quantity: 2,
            offer: None,
        };
        // Non-stock rental succeeds even with no stock entry at all.
        assert!(check_stock(std::slice::from_ref(&rental), |_| None).is_ok());
        // Mixed cart enforces stock strictly on the physical line.
        assert!(
            check_stock(&[rental.clone(), physical.clone()], |id| {
                (id == "sensor-01").then_some(2)
            })
            .is_ok()
        );
        assert!(check_stock(&[rental, physical], |id| (id == "sensor-01").then_some(1)).is_err());
    }
}
