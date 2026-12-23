//! Checkout into the kernel: what the lines buy from published offers, the held windows, the agreement of the order and the records its lines start with.
use super::records::{attest_access, attest_rental};
use super::sale::{self, AccessTerms, Sold};
use super::{internal, map_kernel_err};
use crate::ports::orders_kernel::parts::shared_window;
use crate::ports::orders_kernel::{buyer, capacity, document, opening, price};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_checkout::domain::draft_selection::DraftSelection;
use veyndo_core::{Result, bad, conflict, economic_time};
use veyndo_inventory::store::allocations::AllocationRow;
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::obligation_dag::ObligationState;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::access_unlock;
use veyndo_orders::domain::entitlements::right_of_line;
use veyndo_orders::domain::kernel_steps::RESERVE_CAPACITY;
use veyndo_orders::domain::obligations::{FulfilmentKind, Obligation};
use veyndo_orders::ports::{OrderFact, OrderRecord, kernel, mirror_of, order_of};
use veyndo_orders::service::access;
use veyndo_orders::store::commerce_models as order_store;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CheckoutOrderView {
    id: String,
    obligations: Vec<Obligation>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AttachedRecord {
    kind: &'static str,
    id: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ModularAttachment {
    modular_commerce: ModularDetails,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ModularDetails {
    agreement_id: String,
    kernel_agreement_id: String,
    agreement_digest: String,
    model_id: String,
    records: Vec<AttachedRecord>,
}

/// The windows of an order by line, held in the kernel before its agreement is committed.
type Windows = BTreeMap<String, AllocationRow>;

/// Hold every window the lines need: one the cart reserved, named by its `alloc:` id, or a new one.
/// Resources are taken in one order, so two orders for the same resources wait for each other instead of blocking.
async fn hold_windows(
    tx: &mut PgConnection,
    tenant: &str,
    (order_id, cart): (&str, &str),
    obligations: &[Obligation],
) -> Result<Windows> {
    let mut lines: Vec<&Obligation> = obligations
        .iter()
        .filter(|line| {
            matches!(
                line.fulfilment,
                FulfilmentKind::CapacityReservation | FulfilmentKind::RentalHandover
            )
        })
        .collect();
    lines.sort_by(|a, b| (&a.subject.id, &a.line_id).cmp(&(&b.subject.id, &b.line_id)));
    let mut windows = Windows::new();
    for line in lines {
        let resource = line.subject.id.as_str();
        if let Some(booked) = resource.strip_prefix("alloc:") {
            let row = capacity::attach(&mut *tx, tenant, booked, order_id, Some(cart)).await?;
            windows.insert(line.line_id.clone(), row);
            continue;
        }
        let rental = line.fulfilment == FulfilmentKind::RentalHandover;
        let Some(term) = line.term else {
            if rental {
                continue;
            }
            return Err(bad("Capacity reservation line requires term window"));
        };
        // A rented thing without a pool is not counted per window.
        if rental
            && veyndo_inventory::store::allocations::pool(&mut *tx, tenant, resource)
                .await?
                .is_none()
        {
            continue;
        }
        let booking = capacity::Booking {
            id: &format!("cap_{order_id}_{}", line.line_id),
            resource_key: resource,
            order: Some(order_id),
            holder: None,
            starts_at: term.start_epoch_secs,
            ends_at: term.end_epoch_secs,
            quantity: i32::try_from(line.quantity)
                .map_err(|_| bad("Capacity quantity is too large"))?,
        };
        let row = capacity::book(&mut *tx, tenant, &booking).await?;
        windows.insert(line.line_id.clone(), row);
    }
    Ok(windows)
}

/// The lines of a composed order that wait for another part or whose time is coupled to one, by the relations of its model.
/// Access on such a line is granted as a promise and starts once its turn has come.
async fn waiting_lines(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<BTreeSet<String>> {
    let obligations = PgKernelStore::list_obligations_in_conn(tx, tenant, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    Ok(obligations
        .into_iter()
        .filter(|(_, node)| node.state == ObligationState::Pending || access::is_coupled(node))
        .map(|(_, node)| node.node_key)
        .collect())
}

/// What the records of an order start from.
struct Start<'a> {
    holder: &'a str,
    /// Whether the order is paid or sold on credit. Access waits for its payment otherwise, and for its turn in the model.
    unlocked: bool,
    sold: &'a Sold,
}

/// Grant the access a line of an order sells and attest it on the step of that line. `holder` is who gets it and whether it
/// starts right away; `terms` are those of the offer, counted from `now`.
async fn grant_line(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    line: &Obligation,
    (holder, active): (&str, bool),
    (terms, now): (AccessTerms, i64),
) -> Result<String> {
    let order = order_of(agreement);
    let subject = &line.subject;
    let subject = format!(
        "{}:{}:{}",
        subject.source, subject.resource_type, subject.id
    );
    let id = right_of_line(order, &line.line_id);
    let (from, until, uses) = terms.span(now);
    let right = order_store::grant_entitlement(
        &mut *tx, tenant, &id, order, &subject, holder, active, from, until, uses,
    )
    .await?;
    attest_access(tx, tenant, agreement, &right, Some(&line.line_id), "grant").await?;
    Ok(right.id)
}

/// Promise the access the lines of a renewal sell, as the first order did: for the days and the uses of the offer version
/// both name. It starts with the payment of the period and is taken back when the order ends without one.
pub(crate) async fn promise_renewed_access(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    order: &Value,
) -> Result<()> {
    let placed: CheckoutOrderView = veyndo_core::document::view(order);
    let access: Vec<&Obligation> = (placed.obligations.iter())
        .filter(|line| line.fulfilment == FulfilmentKind::Entitlement)
        .collect();
    if access.is_empty() {
        return Ok(());
    }
    let terms = sale::agreed_access(&mut *tx, tenant, order).await?;
    let now = economic_time::seconds(&mut *tx, tenant).await?;
    for line in access {
        let terms = terms.get(&line.line_id).copied().unwrap_or_default();
        let holder = (buyer(agreement), false);
        grant_line(&mut *tx, tenant, agreement, line, holder, (terms, now)).await?;
    }
    Ok(())
}

/// Create the entitlements and rentals the lines start with, and attest them and the held windows.
async fn attach_fulfilment_records(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    start: &Start<'_>,
    obligations: &[Obligation],
    windows: &Windows,
) -> Result<Vec<AttachedRecord>> {
    let order_id = order_of(agreement);
    let waiting = waiting_lines(&mut *tx, tenant, agreement).await?;
    let now = economic_time::seconds(&mut *tx, tenant).await?;
    let mut records = Vec::new();
    let mut booked = BTreeSet::new();
    for ob in obligations {
        let line = Some(ob.line_id.as_str());
        match &ob.fulfilment {
            FulfilmentKind::Entitlement => {
                let active = start.unlocked && !waiting.contains(&ob.line_id);
                let terms = (start.sold.access(&ob.line_id)?, now);
                let holder = (start.holder, active);
                let id = grant_line(&mut *tx, tenant, agreement, ob, holder, terms).await?;
                records.push(AttachedRecord {
                    kind: "entitlement",
                    id,
                });
            }
            FulfilmentKind::CapacityReservation => {
                let window = windows
                    .get(&ob.line_id)
                    .ok_or_else(|| conflict("Capacity line has no held window"))?;
                // Lines that use one booking have a record each; the first one carries the plain name.
                let record = if booked.insert(window.id.as_str()) {
                    window.id.clone()
                } else {
                    shared_window(&window.id, &ob.line_id)
                };
                attest_window(&mut *tx, tenant, agreement, window, (&record, line, true)).await?;
                records.push(AttachedRecord {
                    kind: "capacity_allocation",
                    id: window.id.clone(),
                });
            }
            FulfilmentKind::RentalHandover => {
                let rental = order_store::create_rental(
                    &mut *tx,
                    tenant,
                    &format!("rent_{}_{}", order_id, ob.line_id),
                    order_id,
                    &order_store::Rented {
                        resource_key: &ob.subject.id,
                        allocation_id: windows.get(&ob.line_id).map(|window| window.id.as_str()),
                        term: ob.term.map(|t| (t.start_epoch_secs, t.end_epoch_secs)),
                    },
                    0,
                )
                .await?;
                attest_rental(&mut *tx, tenant, agreement, &rental, line, "reserve").await?;
                records.push(AttachedRecord {
                    kind: "rental",
                    id: rental.id,
                });
            }
            FulfilmentKind::Shipment
            | FulfilmentKind::MeteredSettlement
            | FulfilmentKind::Extension { .. } => {}
        }
    }
    if start.unlocked {
        // What an access right of this order itself was followed by has its turn now.
        access::unlock(tx, tenant, order_id).await?;
    }
    Ok(records)
}

/// Commit a window to the agreement of its order and attest it there.
pub(super) async fn agreement_window(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    window: &AllocationRow,
) -> Result<()> {
    let id = std::slice::from_ref(&window.id);
    PgKernelStore::commit_allocations_in_conn(&mut *tx, tenant, &agreement.id, id)
        .await
        .map_err(map_kernel_err)?;
    attest_window(tx, tenant, agreement, window, (&window.id, None, false)).await
}

/// Attest a held window on the capacity line of an order. `record` is the name of the record, the line it was sold as and
/// whether the agreement may get a line for it.
async fn attest_window(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    window: &AllocationRow,
    (record, line, may_add): (&str, Option<&str>, bool),
) -> Result<()> {
    kernel()?
        .attest(
            tx,
            tenant,
            order_of(agreement),
            OrderFact {
                obligation: RESERVE_CAPACITY,
                record: Some(OrderRecord {
                    id: record,
                    line,
                    may_add,
                }),
                mode: AttestationMode::Settle,
                event: "capacity.reserved",
                evidence: json!({
                    "allocationId": window.id,
                    "resourceKey": window.resource_key,
                    "startsAt": window.starts_at,
                    "endsAt": window.ends_at,
                    "quantity": window.quantity,
                }),
                key: &format!("capacity:{record}:reserved"),
            },
        )
        .await
        .map(drop)
}

/// Commit the kernel agreement of a placed order with its obligations, held windows and receivable, and start its records.
pub(crate) async fn bind_checkout_obligations(
    tx: &mut PgConnection,
    tenant: &str,
    draft: &DraftSelection,
    items: &[veyndo_pricing::cart::Item],
    order: &mut Value,
) -> Result<()> {
    let parsed: CheckoutOrderView = veyndo_core::document::view(order);
    let order_id = if !draft.order_id.is_empty() {
        draft.order_id.clone()
    } else {
        parsed.id.clone()
    };
    if order_id.is_empty() {
        return Ok(());
    }
    let lines = opening::line_kinds(&parsed.obligations);
    let sold = sale::order(&mut *tx, tenant, items).await?;
    let (model_lock, offer) = match sold.composition(items)? {
        // The published offer a composition was sold as is the one its agreement is quoted on, or names.
        Some((offer, lock)) => {
            let agreed = sold.agreed(offer, lock)?;
            (agreed, Some((offer.id.clone(), offer.version)))
        }
        None => {
            let lock = opening::order_lock(&mut *tx, tenant, &draft.model_id, &lines).await?;
            (lock, None)
        }
    };
    sold.admits_prices(&draft.currency, || {
        price::line_prices(order, &draft.currency)
    })?;
    let cart = draft.cart_id.as_str();
    let windows = hold_windows(&mut *tx, tenant, (&order_id, cart), &parsed.obligations).await?;
    sold.admits_windows(items, &windows)?;
    // The cart ends here, and with it whatever else it holds.
    capacity::release_cart(&mut *tx, tenant, cart, None).await?;
    // Lines that use one booking name it once.
    let allocations: BTreeSet<&String> = windows.values().map(|window| &window.id).collect();
    let allocations: Vec<String> = allocations.into_iter().cloned().collect();
    let agreement = opening::open(
        &mut *tx,
        tenant,
        &opening::Terms {
            order: &order_id,
            buyer: &draft.buyer_ref,
            currency: &draft.currency,
            total_minor: draft.total_minor,
            cart: &draft.cart_id,
            item_count: draft.items.iter().map(|item| item.quantity).sum(),
            document: order,
            lines: &parsed.obligations,
            allocations: &allocations,
            origin: opening::Origin::Checkout,
            offer: offer.as_ref().map(|(id, version)| (id.as_str(), *version)),
        },
        &model_lock,
    )
    .await?
    .agreement;
    document::placed(&mut *tx, tenant, &agreement, order).await?;
    if parsed.obligations.is_empty() {
        return Ok(());
    }
    let start = Start {
        holder: &draft.buyer_ref,
        unlocked: access_unlock::unlocks(order),
        sold: &sold,
    };
    let records = attach_fulfilment_records(
        &mut *tx,
        tenant,
        &agreement,
        &start,
        &parsed.obligations,
        &windows,
    )
    .await?;
    let open = PgKernelStore::list_obligations_in_conn(&mut *tx, tenant, &agreement.id)
        .await
        .map_err(map_kernel_err)?
        .iter()
        .filter(|(_, node)| {
            matches!(
                node.state,
                ObligationState::Ready | ObligationState::Pending
            )
        })
        .count();
    let agreement_id = mirror_of(&agreement);
    let obligations_val = serde_json::to_value(&parsed.obligations).map_err(internal)?;
    order_store::bind_agreement(
        &mut *tx,
        tenant,
        &agreement_id,
        &model_lock.model_id,
        &model_lock.version,
        &model_lock.digest,
        &json!({"catalog": "1"}),
        &obligations_val,
        i64::try_from(open).map_err(|_| bad("Too many obligations"))?,
    )
    .await?;
    veyndo_core::document::merge(
        order,
        ModularAttachment {
            modular_commerce: ModularDetails {
                agreement_id,
                kernel_agreement_id: agreement.id,
                agreement_digest: agreement.agreement_digest,
                model_id: model_lock.model_id,
                records,
            },
        },
    )
}
