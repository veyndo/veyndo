//! Checkout into the kernel: the reviewed composition, the held windows, the agreement of the order and the records its lines start with.
use super::map_kernel_err;
use super::records::{attest_access, attest_rental};
use crate::ports::orders_kernel::{capacity, document, opening};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_checkout::domain::draft_selection::DraftSelection;
use veyndo_core::{Result, bad, conflict};
use veyndo_inventory::store::allocations::AllocationRow;
use veyndo_kernel::binding::{Agreement, ModelLock};
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::obligation_dag::ObligationState;
use veyndo_kernel::store::PgKernelStore;
use veyndo_kernel::terms::UsageTariff;
use veyndo_orders::domain::kernel_steps::RESERVE_CAPACITY;
use veyndo_orders::domain::obligations::{FulfilmentKind, Obligation};
use veyndo_orders::ports::{OrderFact, OrderRecord, kernel, mirror_of, order_of};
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

/// Hold every window the lines need: one booked before by its `alloc:` id, or a new one.
/// Resources are taken in one order, so two orders for the same resources wait for each other instead of blocking.
async fn hold_windows(
    tx: &mut PgConnection,
    tenant: &str,
    order_id: &str,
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
            let row = capacity::attach(&mut *tx, tenant, booked, order_id).await?;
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

/// The lines of a composed order that wait for another part, by the relations of its model. Access on such a line starts
/// pending and is activated once its turn has come.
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
        .filter(|(_, node)| node.state == ObligationState::Pending)
        .map(|(_, node)| node.node_key)
        .collect())
}

/// Create the entitlements and rentals the lines start with, and attest them and the held windows.
async fn attach_fulfilment_records(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    holder_id: &str,
    obligations: &[Obligation],
    windows: &Windows,
) -> Result<Vec<AttachedRecord>> {
    let order_id = order_of(agreement);
    let waiting = waiting_lines(&mut *tx, tenant, agreement).await?;
    let mut records = Vec::new();
    for ob in obligations {
        let line = Some(ob.line_id.as_str());
        match &ob.fulfilment {
            FulfilmentKind::Entitlement => {
                let subject_key = format!(
                    "{}:{}:{}",
                    ob.subject.source, ob.subject.resource_type, ob.subject.id
                );
                let ent = order_store::grant_entitlement(
                    &mut *tx,
                    tenant,
                    &format!("ent_{}_{}", order_id, ob.line_id),
                    order_id,
                    &subject_key,
                    holder_id,
                    !waiting.contains(&ob.line_id),
                    ob.term.map(|t| t.start_epoch_secs),
                    ob.term.map(|t| t.end_epoch_secs),
                    None,
                )
                .await?;
                attest_access(&mut *tx, tenant, agreement, &ent, line, "grant").await?;
                records.push(AttachedRecord {
                    kind: "entitlement",
                    id: ent.id,
                });
            }
            FulfilmentKind::CapacityReservation => {
                let window = windows
                    .get(&ob.line_id)
                    .ok_or_else(|| conflict("Capacity line has no held window"))?;
                attest_window(&mut *tx, tenant, agreement, window, line, true).await?;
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
    Ok(records)
}

/// Attest a held window on the capacity line of an order.
pub(super) async fn attest_window(
    tx: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    window: &AllocationRow,
    line: Option<&str>,
    may_add: bool,
) -> Result<bool> {
    let written = kernel()?
        .attest(
            tx,
            tenant,
            order_of(agreement),
            OrderFact {
                obligation: RESERVE_CAPACITY,
                record: Some(OrderRecord {
                    id: &window.id,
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
                key: &format!("capacity:{}:reserved", window.id),
            },
        )
        .await?;
    Ok(written.is_some())
}

/// Whether a metered cart line names the unit and the included units its published tariff bills.
fn states_agreed_usage(tariff: Option<&Value>, unit: &str, included: u64) -> bool {
    tariff.is_none_or(|published| {
        serde_json::from_value::<UsageTariff>(published.clone()).is_ok_and(|tariff| {
            tariff.unit.as_deref() == Some(unit) && tariff.included_units == included
        })
    })
}

/// A composed order has one immutable lock. Never let a partial selection,
/// different version or changed commercial term fall through to the DTC path.
async fn checkout_composition(
    tx: &mut PgConnection,
    tenant: &str,
    items: &[veyndo_pricing::cart::Item],
    order_id: &str,
) -> Result<Option<ModelLock>> {
    use veyndo_pricing::offer::{ChargeKind, CommitmentKind};
    let Some(id) = items
        .iter()
        .filter_map(|i| i.offer.as_ref()?.offer_id.strip_prefix("offer:"))
        .find(|id| id.contains('@'))
    else {
        return Ok(None);
    };
    let lock = PgKernelStore::get_model_lock_in_conn(&mut *tx, tenant, id)
        .await
        .map_err(map_kernel_err)?;
    let params = &lock.definition.parameters;
    if !params.contains_key("composedOf") || items.len() != lock.definition.obligations.len() {
        return Err(conflict(
            "checkout requires one complete published composition",
        ));
    }
    let prices: BTreeMap<String, String> = serde_json::from_value(
        params
            .get("priceProducts")
            .cloned()
            .unwrap_or_else(|| json!({})),
    )
    .map_err(|e| bad(e.to_string()))?;
    let mut seen = BTreeSet::new();
    for item in items {
        let offer = item
            .offer
            .as_ref()
            .ok_or_else(|| conflict("unbound item in composed order"))?;
        if offer.offer_id.strip_prefix("offer:") != Some(id)
            || offer.offer_version != 1
            || offer.subject.tenant != tenant
            || !seen.insert(&offer.line_id)
        {
            return Err(conflict("inconsistent offer identity"));
        }
        let node = lock
            .definition
            .obligations
            .iter()
            .find(|node| node.node_key == offer.line_id)
            .ok_or_else(|| conflict("unknown offer line"))?;
        let line: veyndo_host::profile::CommitmentSpec =
            serde_json::from_value(node.payload.clone()).map_err(|e| bad(e.to_string()))?;
        let expected = match line.commitment.as_str() {
            "deliver" => CommitmentKind::Deliver,
            "grant_access" => CommitmentKind::GrantAccess,
            "reserve_window" => CommitmentKind::ReserveWindow,
            "loan_and_return" => CommitmentKind::LoanAndReturn,
            "meter_usage" => CommitmentKind::ProcessUsage,
            code => CommitmentKind::Custom { code: code.into() },
        };
        let timing_matches =
            |t: &veyndo_pricing::offer::ChargeTiming| json!(t) == json!(line.timing);
        let matches_charge = match &offer.charge {
            ChargeKind::Once => line.charge == "once",
            ChargeKind::Recurring { period, timing } => {
                line.charge == "recurring"
                    && line.period.as_ref() == Some(period)
                    && timing_matches(timing)
            }
            ChargeKind::Metered {
                unit,
                included,
                timing,
            } => {
                line.charge == "usage"
                    && timing_matches(timing)
                    && states_agreed_usage(line.tariff.as_ref(), unit, *included)
            }
            ChargeKind::Milestone { schedule } => {
                line.charge == "milestone" && schedule == "acceptance"
            }
        };
        if let Some(product) = prices.get(&line.line_id) {
            if product != &item.id {
                return Err(conflict("price product changed"));
            }
        } else if line.resource_type != "catalog_product" {
            return Err(conflict("bind a price product before storefront checkout"));
        }
        if expected != offer.commitment
            || !matches_charge
            || (line.requires_slot && offer.term.is_none())
            || (line.resource_type == "catalog_product"
                && (offer.subject.source != "catalog" || offer.subject.id != item.id))
        {
            return Err(conflict("order differs from reviewed offer"));
        }
        if line.resource_type == "capacity_window" {
            let alloc_id = offer
                .subject
                .id
                .strip_prefix("alloc:")
                .ok_or_else(|| conflict("reservation required"))?;
            let alloc = capacity::attach(&mut *tx, tenant, alloc_id, order_id).await?;
            let term = offer.term.ok_or_else(|| conflict("time window required"))?;
            if line.resource_key.as_ref() != Some(&alloc.resource_key)
                || alloc.starts_at != term.start_epoch_secs
                || alloc.ends_at != term.end_epoch_secs
                || i64::from(alloc.quantity) != i64::from(item.quantity)
            {
                return Err(conflict(
                    "reservation differs from reviewed resource or term",
                ));
            }
        }
    }
    Ok(Some(lock))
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
    let model_lock = match checkout_composition(tx, tenant, items, &order_id).await? {
        Some(lock) => lock,
        None => opening::order_lock(&mut *tx, tenant, &draft.model_id, &lines).await?,
    };
    let windows = hold_windows(&mut *tx, tenant, &order_id, &parsed.obligations).await?;
    let allocations: Vec<String> = windows.values().map(|window| window.id.clone()).collect();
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
        },
        &model_lock,
    )
    .await?
    .agreement;
    document::placed(&mut *tx, tenant, &agreement, order).await?;
    if parsed.obligations.is_empty() {
        return Ok(());
    }
    let records = attach_fulfilment_records(
        &mut *tx,
        tenant,
        &agreement,
        &draft.buyer_ref,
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
    let obligations_val =
        serde_json::to_value(&parsed.obligations).map_err(|e| bad(e.to_string()))?;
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
