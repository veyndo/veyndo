//! Apply accepted obligations inside the caller’s transaction.
use super::{
    FulfilmentKind, Obligation, Result, Value, bad, cap_store, conflict, json, order_store,
    public_hold_id,
};

/// Attach only obligations derived from a stored quote. Availability probes run in a savepoint.
pub(super) async fn apply_obligations(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    order_id: &str,
    holder_id: &str,
    obligations: &[Obligation],
    funded: bool,
    probe: bool,
) -> Result<Value> {
    #[derive(serde::Serialize)]
    struct AttachedRecord {
        kind: &'static str,
        id: String,
    }
    let mut records = Vec::new();
    for ob in obligations {
        let subject_key = format!(
            "{}:{}:{}",
            ob.subject.source, ob.subject.resource_type, ob.subject.id
        );
        match &ob.fulfilment {
            FulfilmentKind::Entitlement if probe => continue,
            FulfilmentKind::Entitlement => {
                let ent_id = format!("ent_{}_{}", order_id, ob.line_id);
                let ent = order_store::grant_entitlement(
                    &mut *tx,
                    tenant,
                    &ent_id,
                    order_id,
                    &subject_key,
                    holder_id,
                    funded,
                    ob.term.map(|t| t.start_epoch_secs),
                    ob.term.map(|t| t.end_epoch_secs),
                    None,
                )
                .await?;
                records.push(AttachedRecord {
                    kind: "entitlement",
                    id: ent.id,
                });
            }
            FulfilmentKind::CapacityReservation => {
                if ob.subject.tenant != tenant || ob.subject.source != "inventory" {
                    return Err(bad("Invalid capacity subject"));
                }
                let term = ob
                    .term
                    .ok_or_else(|| bad("Capacity reservation line requires term window"))?;
                let alloc = if let Some(alloc_id) = ob.subject.id.strip_prefix("alloc:") {
                    let (hold, resource) = alloc_id
                        .split_once(':')
                        .filter(|(hold, key)| hold.starts_with("hold_") && !key.is_empty())
                        .ok_or_else(|| bad("Reservation requires the held resource key"))?;
                    let nonce = hold.split('_').nth(1).unwrap_or_default();
                    if nonce.len() != 32 || public_hold_id(holder_id, nonce) != hold {
                        return Err(conflict("Reservation does not belong to this buyer"));
                    }
                    cap_store::attach_order(
                        &mut *tx,
                        tenant,
                        hold,
                        order_id,
                        cap_store::ClaimedWindow {
                            resource,
                            start: term.start_epoch_secs,
                            end: term.end_epoch_secs,
                            quantity: i32::try_from(ob.quantity)
                                .map_err(|_| bad("Invalid capacity quantity"))?,
                        },
                    )
                    .await?
                } else {
                    let cap_id = format!("cap_{}_{}", order_id, ob.line_id);
                    let qty =
                        i32::try_from(ob.quantity).map_err(|_| bad("Invalid capacity quantity"))?;
                    cap_store::reserve_window(
                        &mut *tx,
                        tenant,
                        &cap_id,
                        &ob.subject.id,
                        Some(order_id),
                        term.start_epoch_secs,
                        term.end_epoch_secs,
                        qty,
                    )
                    .await?
                };
                records.push(AttachedRecord {
                    kind: "capacity_allocation",
                    id: alloc.id,
                });
            }
            FulfilmentKind::RentalHandover => {
                let alloc_id = if ob.subject.source == "inventory" {
                    let term = ob
                        .term
                        .ok_or_else(|| bad("Rental requires a term window"))?;
                    // reserve_window locks the pool and refuses missing or exhausted capacity.
                    let cap_id = format!("cap_{}_{}", order_id, ob.line_id);
                    let qty =
                        i32::try_from(ob.quantity).map_err(|_| bad("Invalid capacity quantity"))?;
                    let alloc = cap_store::reserve_window(
                        &mut *tx,
                        tenant,
                        &cap_id,
                        &ob.subject.id,
                        Some(order_id),
                        term.start_epoch_secs,
                        term.end_epoch_secs,
                        qty,
                    )
                    .await?;
                    Some(alloc.id)
                } else {
                    None
                };
                if probe {
                    continue;
                }
                let rent_id = format!("rent_{}_{}", order_id, ob.line_id);
                let rental = order_store::create_rental(
                    &mut *tx,
                    tenant,
                    &rent_id,
                    order_id,
                    &ob.subject.id,
                    alloc_id.as_deref(),
                    0,
                )
                .await?;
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
    Ok(json!(records))
}
