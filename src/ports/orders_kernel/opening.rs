//! Opening the agreement of an order: the model lock its lines follow, the quote and the terms, the held windows, the receivable and the facts known at that moment.
use super::kernel_error;
use super::price::{OrderPrice, due_rules};
use super::{ensure_merchant, facts, money};
use crate::modular_commerce::load_builtin_profile;
use crate::store::kernel_events::announce;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_kernel::algebra::{AlgebraicBlueprint, compile_algebraic_model};
use veyndo_kernel::binding::{Agreement, ModelLock, OfferVersion};
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::ledger::LedgerTransaction;
use veyndo_kernel::store::PgKernelStore;
use veyndo_kernel::terms::{StatedTerms, settled_taxes};
use veyndo_kernel::traits::{ProjectLock, ValuationPort, canonical_sha256};
use veyndo_kernel::valuation::{SettledTaxValuation, ValuationInput};
use veyndo_orders::domain::kernel_ledger::OrderLedgerEvent;
use veyndo_orders::domain::kernel_steps::{
    BOOK_RECEIVABLE, CAPTURE_PAYMENT, LineKind, RESERVE_STOCK, order_blueprint,
};
use veyndo_orders::domain::obligations::Obligation;
use veyndo_orders::ports::{EnsuredAgreement, OrderFact, agreement_key};
use veyndo_orders::store::commerce_models::list_model_definitions;

/// The retail model every order without other promises follows.
const RETAIL_BLUEPRINT: &str = include_str!("../../../profiles/dtc-retail/blueprint.json");
/// The model of an order whose lines promise more than a delivery and that names no model of its own.
const LINES_MODEL: (&str, &str) = ("offer-lines", "1.0.0");

pub(crate) fn retail_blueprint() -> Result<AlgebraicBlueprint> {
    serde_json::from_str(RETAIL_BLUEPRINT).map_err(|e| bad(e.to_string()))
}

pub(crate) fn compile_blueprint(bp: AlgebraicBlueprint) -> Result<ModelLock> {
    let project_lock = ProjectLock {
        project_id: format!("userland:{}", bp.model_id),
        modules: BTreeMap::new(),
        capabilities: bp.required_capabilities.clone(),
        lock_digest: canonical_sha256(&bp.required_capabilities).map_err(bad)?,
    };
    let (model_id, version) = (bp.model_id.clone(), bp.version.clone());
    compile_algebraic_model(&model_id, &version, &[bp], &project_lock).map_err(|e| bad(e.0))
}

/// The lock of a bundled profile with the named obligations of the given lines, or of the profile's own commitments.
fn profile_lock(id: &str, lines: &[LineKind]) -> Result<ModelLock> {
    let profile = load_builtin_profile(id)?;
    let declared: Vec<LineKind> = profile
        .commitments
        .iter()
        .map(|line| LineKind::of_commitment(&line.commitment))
        .collect();
    let lines = if lines.is_empty() { &declared } else { lines };
    let capabilities = profile.capabilities.iter().map(|c| c.id.clone()).collect();
    compile_blueprint(order_blueprint(
        &profile.id,
        &profile.version,
        capabilities,
        lines,
    ))
}

/// The lock an order follows: the shop's own blueprint, the retail one for plain goods, or the named obligations of its lines.
pub(crate) async fn order_lock(
    conn: &mut PgConnection,
    tenant: &str,
    model: &str,
    lines: &[LineKind],
) -> Result<ModelLock> {
    let id = model.split('@').next().unwrap_or(model);
    let own = list_model_definitions(conn, tenant)
        .await?
        .into_iter()
        .find(|row| row.model_id == id)
        .and_then(|row| serde_json::from_value::<AlgebraicBlueprint>(row.definition).ok())
        .and_then(|blueprint| compile_blueprint(blueprint).ok());
    if let Some(lock) = own {
        return Ok(lock);
    }
    let retail = retail_blueprint()?;
    let goods_only = lines.iter().all(|line| *line == LineKind::Delivery);
    if id != retail.model_id && load_builtin_profile(id).is_ok() {
        return profile_lock(id, lines);
    }
    if goods_only {
        return compile_blueprint(retail);
    }
    let (model, version) = LINES_MODEL;
    compile_blueprint(order_blueprint(model, version, Vec::new(), lines))
}

pub(crate) fn line_kinds(obligations: &[Obligation]) -> Vec<LineKind> {
    obligations
        .iter()
        .map(|line| LineKind::of_fulfilment(&line.fulfilment))
        .collect()
}

/// Where the order comes from decides what its agreement starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Placed in this transaction: the stock is reserved and the buyer owes the price.
    Checkout,
    /// An order that exists already, from another channel or an earlier release.
    Recorded,
    /// An order imported as history: everything about it happened elsewhere.
    History,
}

/// The commercial terms of the order an agreement is opened for.
#[derive(Debug)]
pub(crate) struct Terms<'a> {
    pub order: &'a str,
    pub buyer: &'a str,
    pub currency: &'a str,
    pub total_minor: i64,
    pub cart: &'a str,
    pub item_count: i64,
    /// The order document: its lines, taxes and promised dates become part of the agreement.
    pub document: &'a Value,
    /// What the lines of the order promise.
    pub lines: &'a [Obligation],
    /// Windows held for the order that become part of its agreement.
    pub allocations: &'a [String],
    pub origin: Origin,
    /// The published offer the whole order was bought as, with its version. An order that chose between its parts follows a
    /// lock of its own, and its quote names the offer. Any other order is quoted on its own model.
    pub offer: Option<(&'a str, i32)>,
}

pub(super) fn currency_code(raw: &str) -> String {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) {
        code
    } else {
        "EUR".to_string()
    }
}

/// The entry that opens the books of an order: what the buyer owes, or what was settled before.
async fn opening_entry(
    conn: &mut PgConnection,
    tenant: &str,
    terms: &Terms<'_>,
    buyer: &str,
    currency: &str,
) -> Result<Option<LedgerTransaction>> {
    let amount_minor = terms.total_minor.max(0);
    let event = match terms.origin {
        Origin::History => OrderLedgerEvent::BroughtForward { amount_minor },
        Origin::Checkout | Origin::Recorded => OrderLedgerEvent::Placed { amount_minor },
    };
    let legs = event.legs(terms.order, currency, 0)?;
    if legs.is_empty() {
        return Ok(None);
    }
    money::open_accounts(conn, tenant, None, buyer, &legs).await?;
    let order = terms.order;
    Ok(Some(LedgerTransaction {
        tenant: tenant.into(),
        id: format!("ltx:checkout:{order}"),
        agreement_id: None,
        idempotency_key: money::opening_key(order),
        description: match terms.origin {
            Origin::History => format!("Order {order} brought forward from an import"),
            _ => format!("Order {order} receivable and revenue recognition"),
        },
        reversals_tx_id: None,
        entries: money::entries(legs),
    }))
}

/// The evidence that exists when an agreement opens.
async fn opening_facts(
    conn: &mut PgConnection,
    tenant: &str,
    terms: &Terms<'_>,
    agreement: &Agreement,
    lock: &ModelLock,
    ledger: Option<&str>,
) -> Result<()> {
    let has = |step: &str| {
        lock.definition
            .obligations
            .iter()
            .any(|node| node.type_uri == step)
    };
    let mut steps: Vec<(&str, &str, Value)> = Vec::new();
    match terms.origin {
        Origin::History => {
            facts::settle_history(&mut *conn, tenant, agreement, terms.order).await?;
            return Ok(());
        }
        Origin::Checkout => steps.push((
            RESERVE_STOCK,
            "checkout.stock_reserved",
            json!({"cart": terms.cart}),
        )),
        Origin::Recorded => steps.push((
            RESERVE_STOCK,
            "order.recorded",
            json!({"order": terms.order}),
        )),
    }
    let owed = json!({"amountMinor": terms.total_minor.max(0), "ledgerTransactionId": ledger});
    steps.push((BOOK_RECEIVABLE, "ledger.receivable_booked", owed));
    if ledger.is_none() {
        let nothing = json!({"amountMinor": 0});
        steps.push((CAPTURE_PAYMENT, "payment.nothing_due", nothing));
    }
    for (obligation, event, evidence) in steps {
        if !has(obligation) {
            continue;
        }
        facts::attest(
            &mut *conn,
            tenant,
            agreement,
            OrderFact {
                obligation,
                record: None,
                mode: AttestationMode::SettleWhenReady,
                event,
                evidence,
                key: &format!("open:{obligation}"),
            },
        )
        .await?;
    }
    Ok(())
}

/// The buyer an agreement names; an order without a known party stands for itself.
pub(crate) fn buyer_of(terms: &Terms<'_>) -> String {
    if terms.buyer.trim().is_empty() {
        format!("order:{}", terms.order)
    } else {
        terms.buyer.to_string()
    }
}

/// What the lists of the kernel call a buyer with this reference.
pub(crate) fn display_kind(buyer: &str) -> &str {
    match buyer.split_once(':') {
        Some((kind @ ("company" | "order"), _)) => kind,
        Some(("cart", _)) => "guest",
        _ => "customer",
    }
}

/// The principal the buyer trades as. A purchase is refused while the shop has it deactivated; an order that
/// exists already keeps its record and leaves the principal as it is.
async fn buyer_principal(
    conn: &mut PgConnection,
    tenant: &str,
    terms: &Terms<'_>,
    buyer: &str,
) -> Result<String> {
    let principal =
        PgKernelStore::party_principal_in_conn(conn, tenant, buyer, display_kind(buyer))
            .await
            .map_err(kernel_error)?;
    if !principal.active && terms.origin == Origin::Checkout {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "This buyer cannot order at the moment because the shop has deactivated them; please contact the shop"
                .into(),
        ));
    }
    Ok(principal.id)
}

/// The offer behind an agreement that no published offer covers: the model itself, without a price of its own. It is never
/// listed or sold.
pub(crate) async fn own_offer(
    conn: &mut PgConnection,
    tenant: &str,
    lock: &ModelLock,
) -> Result<(String, i32)> {
    let offer = OfferVersion {
        tenant: tenant.into(),
        id: format!("offer:{}", lock.id),
        model_lock_id: lock.id.clone(),
        offer_version: 1,
        digest: canonical_sha256(&(&lock.digest, 1_i32)).map_err(bad)?,
        parameters: BTreeMap::new(),
        active: true,
    };
    PgKernelStore::publish_offer_in_conn(conn, &offer)
        .await
        .map_err(kernel_error)?;
    Ok((offer.id, offer.offer_version))
}

/// Commit the agreement of an order once; a second call returns the first agreement unchanged.
pub(crate) async fn open(
    conn: &mut PgConnection,
    tenant: &str,
    terms: &Terms<'_>,
    lock: &ModelLock,
) -> Result<EnsuredAgreement> {
    let key = agreement_key(terms.order);
    PgKernelStore::lock_agreement_key_in_conn(&mut *conn, tenant, &key)
        .await
        .map_err(kernel_error)?;
    if let Some(agreement) =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut *conn, tenant, &key)
            .await
            .map_err(kernel_error)?
    {
        return Ok(EnsuredAgreement {
            agreement,
            created: false,
        });
    }
    let buyer = buyer_of(terms);
    ensure_merchant(&mut *conn, tenant).await?;
    let principal_id = buyer_principal(&mut *conn, tenant, terms, &buyer).await?;
    PgKernelStore::publish_model_lock_in_conn(&mut *conn, tenant, lock)
        .await
        .map_err(kernel_error)?;
    let (offer_id, offer_version) = match terms.offer {
        Some((id, version)) if lock.is_composition() => (id.to_string(), version),
        _ => own_offer(&mut *conn, tenant, lock).await?,
    };
    let sold_as = (terms.offer)
        .filter(|_| !lock.is_composition())
        .map(|(id, version)| ("soldAs".to_string(), format!("{id}#{version}")));
    let currency = currency_code(terms.currency);
    let price = OrderPrice::of(terms.document, terms.lines, &currency, terms.total_minor);
    let valuation = SettledTaxValuation::new();
    let order = terms.order;
    let quote = PgKernelStore::create_quote_in_conn(
        &mut *conn,
        tenant,
        &format!("quote:checkout:{order}"),
        &offer_id,
        offer_version,
        &principal_id,
        &valuation,
        ValuationInput {
            selection_key: format!("order:{order}"),
            unit_minor: price.stated_minor(),
            quantity: 1,
            usage_units: 0,
            tax_bps: price.highest_rate(),
            currency: currency.clone(),
            // The store puts the server's time here.
            time_epoch_secs: 0,
            context: BTreeMap::from_iter(sold_as.into_iter().chain([
                settled_taxes(&price.taxes),
                (
                    SettledTaxValuation::BASIS.to_string(),
                    price.basis.as_str().to_string(),
                ),
                ("modelId".to_string(), lock.id.clone()),
                ("cartId".to_string(), terms.cart.to_string()),
                ("itemCount".to_string(), terms.item_count.max(1).to_string()),
            ])),
        },
        300,
    )
    .await
    .map_err(kernel_error)?;
    let entry = opening_entry(&mut *conn, tenant, terms, &buyer, &currency).await?;
    let ledger = entry.as_ref().map(|entry| entry.id.clone());
    let provider = valuation.port_id();
    let stated = StatedTerms {
        positions: price.positions,
        tax_basis: Some(price.basis),
        minor_digits: price.minor_digits,
        due: due_rules(
            terms.document,
            terms.lines,
            &lock.definition.obligations,
            terms.origin,
        ),
    };
    let agreement = PgKernelStore::commit_agreement_on_terms_in_conn(
        &mut *conn,
        tenant,
        &quote.id,
        terms.allocations,
        vec![principal_id, "merchant".into()],
        BTreeMap::from([(provider.port_id.clone(), provider.digest.clone())]),
        entry,
        Vec::new(),
        &key,
        stated,
    )
    .await
    .map_err(kernel_error)?;
    // What the opening itself settles is part of the committed agreement, not news about it.
    let announced = announce(&mut *conn, false).await?;
    opening_facts(
        &mut *conn,
        tenant,
        terms,
        &agreement,
        lock,
        ledger.as_deref(),
    )
    .await?;
    announce(conn, announced).await?;
    Ok(EnsuredAgreement {
        agreement,
        created: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_profiles_have_named_obligations_and_goods_keep_the_retail_lock() {
        let retail = compile_blueprint(retail_blueprint().unwrap()).unwrap();
        assert_eq!(retail.id, "dtc-retail@1.0.0");
        assert_eq!(retail.definition.obligations.len(), 5);
        assert_eq!(retail.definition.edges.len(), 4);
        for (profile, expected) in [
            (
                "rental",
                vec![
                    "rental_1_hand_over",
                    "rental_1_return",
                    "rental_1_settle_deposit",
                ],
            ),
            ("digital-access", vec!["access_1_grant"]),
            ("usage-billing", vec!["usage_1_bill", "usage_1_meter"]),
            (
                "physical-goods",
                vec!["allocate_stock", "attest_delivery", "ship_parcel"],
            ),
        ] {
            let lock = profile_lock(profile, &[]).unwrap();
            let keys: Vec<&str> = lock
                .definition
                .obligations
                .iter()
                .map(|node| node.node_key.as_str())
                .collect();
            for key in expected
                .iter()
                .chain(&["book_receivable", "capture_payment"])
            {
                assert!(keys.contains(key), "{profile} lacks {key}: {keys:?}");
            }
            assert!(lock.version.contains("+named.1."), "{}", lock.version);
            assert!(
                lock.definition
                    .obligations
                    .iter()
                    .all(|node| !node.type_uri.starts_with("veyndo:capability:"))
            );
        }
        // The lines of an order decide, not the number a profile declares.
        let two = profile_lock("rental", &[LineKind::Rental, LineKind::Rental]).unwrap();
        assert_ne!(two.digest, profile_lock("rental", &[]).unwrap().digest);
        assert_ne!(two.id, profile_lock("rental", &[]).unwrap().id);
    }
}
