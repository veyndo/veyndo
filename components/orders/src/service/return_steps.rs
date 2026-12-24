//! The two steps of a withdrawal on the kernel agreement of its order: goods come back, and what was paid for them goes back.
use crate::domain::kernel_ledger::OrderLedgerEvent;
use crate::domain::kernel_steps::{LINE_CLAIMED, LineKind, RECEIVE_RETURN, REFUND_RETURN, line_of};
use crate::domain::open_obligations::OwedMoney;
use crate::domain::refund_shares::{Owed, Paid, refunded_by_loss, shares};
use crate::domain::returns::Return;
use crate::ports::{OrderFact, OrderRecord, booked_total, kernel};
use crate::service::kernel_lifecycle::post;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::document::{lenient, view};
use veyndo_kernel::binding::AgreementProjection;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::obligation_dag::ObligationState;

/// Evidence that names what a withdrawal owes, once its amount is known.
const OWED: &str = "return.owed";
/// Evidence of how much of it was paid.
const REFUNDED: &str = "return.refunded";

/// Opens the steps of a withdrawal: what has to come back and how much money goes back. Goods that never left need no
/// return. `evidence` names the request and who accepted it.
pub async fn open(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    (entry, currency): (&Return, &str),
    evidence: Value,
) -> Result<()> {
    let owed =
        json!({"owedMinor": entry.refund_minor, "currency": currency, "withdrawal": evidence});
    attest(
        &mut *conn,
        (tenant, order, &entry.id),
        (REFUND_RETURN, OWED, AttestationMode::Evidence),
        owed,
        "owed",
    )
    .await?;
    if entry.received() {
        let event = if entry.coming.is_empty() {
            "return.withheld"
        } else {
            "return.received"
        };
        came_back(&mut *conn, (tenant, order), entry, event).await?;
    } else {
        attest(
            &mut *conn,
            (tenant, order, &entry.id),
            (RECEIVE_RETURN, "return.expected", AttestationMode::Evidence),
            json!({ "coming": entry.coming }),
            "expected",
        )
        .await?;
    }
    settle(conn, tenant, order, currency).await
}

/// What earlier withdrawals already send back of `paid_minor`. One from before its amount was recorded takes all of it
/// until its refund is complete.
pub async fn promised(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    paid_minor: i64,
) -> Result<i64> {
    let agreement = kernel()?
        .rebuild_order_projection(conn, tenant, order)
        .await?;
    let known = agreement.as_ref().map(returns_of).unwrap_or_default();
    Ok(known
        .iter()
        .map(|(_, money)| match money.owed_minor {
            Some(owed) => owed,
            None if money.settled => money.paid_minor,
            None => paid_minor,
        })
        .sum())
}

/// Records that the goods of a withdrawal are back.
pub async fn received(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    entry: &Return,
) -> Result<()> {
    came_back(conn, (tenant, order), entry, "return.received").await
}

async fn came_back(
    conn: &mut PgConnection,
    (tenant, order): (&str, &str),
    entry: &Return,
    event: &str,
) -> Result<()> {
    attest(
        conn,
        (tenant, order, &entry.id),
        (RECEIVE_RETURN, event, AttestationMode::SettleWhenReady),
        json!({ "positions": entry.positions, "coming": entry.coming, "restocked": entry.restocked }),
        "received",
    )
    .await
}

/// Records which goods of a return that is back went into the stock.
pub async fn restocked(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    entry: &Return,
) -> Result<()> {
    attest(
        conn,
        (tenant, order, &entry.id),
        (
            RECEIVE_RETURN,
            "return.restocked",
            AttestationMode::Evidence,
        ),
        json!({ "restocked": entry.restocked }),
        "restocked",
    )
    .await
}

/// What still has to be paid back for the goods of one return.
pub(super) async fn unpaid(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    id: &str,
) -> Result<i64> {
    let agreement = kernel()?
        .rebuild_order_projection(conn, tenant, order)
        .await?;
    let known = agreement.as_ref().map(returns_of).unwrap_or_default();
    let money = known.iter().find(|(record, _)| record == id);
    Ok(money.map_or(0, |(_, money)| {
        let owed = money.owed_minor.unwrap_or(0) - money.paid_minor;
        if money.settled { 0 } else { owed.max(0) }
    }))
}

async fn attest(
    conn: &mut PgConnection,
    (tenant, order, id): (&str, &str, &str),
    (obligation, event, mode): (&str, &str, AttestationMode),
    evidence: Value,
    key: &str,
) -> Result<()> {
    kernel()?
        .attest(
            conn,
            tenant,
            order,
            OrderFact {
                obligation,
                record: Some(OrderRecord {
                    id,
                    line: None,
                    may_add: true,
                }),
                mode,
                event,
                evidence,
                key: &format!("return:{id}:{key}"),
            },
        )
        .await
        .map(drop)
}

/// Divides the money that went back among the withdrawals that wait for it. A part leaves the step open with what is
/// still owed. A dispute the shop lost paid the buyer as well, so its part is a refund and no loss.
pub async fn settle(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    currency: &str,
) -> Result<()> {
    let port = kernel()?;
    let Some(agreement) = port
        .rebuild_order_projection(&mut *conn, tenant, order)
        .await?
    else {
        return Ok(());
    };
    let (records, owed): (Vec<String>, Vec<Owed>) = returns_of(&agreement).into_iter().unzip();
    if records.is_empty() {
        return Ok(());
    }
    let booked = port.booked_money(&mut *conn, tenant, order).await?;
    let total = |event: &str| booked_total(&booked, event);
    let (refunded, lost) = (total("refund"), total("dispute_lost"));
    let covered = refunded_by_loss(&owed, refunded, lost);
    let known = total("dispute_refund");
    if covered > known {
        let event = OrderLedgerEvent::LossRefunded {
            amount_minor: covered - known,
        };
        let key = format!("returns:{covered}");
        post(&mut *conn, tenant, order, event, (currency, &key)).await?;
    }
    let kept = total("capture") - total("void") - refunded - lost;
    for (
        index,
        Paid {
            paid_minor,
            settles,
        },
    ) in shares(&owed, refunded + lost, kept)
    {
        let (event, mode) = match (settles, paid_minor) {
            (true, 0) => ("payment.nothing_due", AttestationMode::SettleWhenReady),
            (true, _) => (REFUNDED, AttestationMode::SettleWhenReady),
            (false, _) => (REFUNDED, AttestationMode::Evidence),
        };
        let evidence = json!({
            "paidMinor": paid_minor,
            "openMinor": owed[index].owed_minor.map(|owed| (owed - paid_minor).max(0)),
            "currency": currency,
        });
        attest(
            &mut *conn,
            (tenant, order, &records[index]),
            (REFUND_RETURN, event, mode),
            evidence,
            &format!("paid:{paid_minor}"),
        )
        .await?;
    }
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Evidence {
    #[serde(deserialize_with = "lenient")]
    record: Option<String>,
    #[serde(deserialize_with = "lenient")]
    owed_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    paid_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    amount_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    currency: String,
}

/// The facts of one kind an agreement has about an obligation.
fn facts<'a>(
    agreement: &'a AgreementProjection,
    obligation: &'a str,
    event: &'a str,
) -> impl Iterator<Item = Evidence> + 'a {
    agreement
        .attestations
        .iter()
        .map(|stored| &stored.attestation)
        .filter(move |fact| fact.obligation_id == obligation && fact.attestation_type == event)
        .map(|fact| view(&fact.evidence))
}

/// What the refund step `obligation` owes and was paid so far.
fn money_of(agreement: &AgreementProjection, obligation: &str) -> Owed {
    let paid = facts(agreement, obligation, REFUNDED)
        .filter_map(|fact| fact.paid_minor)
        .max();
    // A refund of an earlier release settled its return at once, whatever its amount was.
    let before = || {
        facts(agreement, obligation, "payment.refunded")
            .filter_map(|fact| fact.amount_minor)
            .sum()
    };
    Owed {
        owed_minor: facts(agreement, obligation, OWED).find_map(|fact| fact.owed_minor),
        paid_minor: paid.unwrap_or_else(before),
        settled: agreement
            .attestations
            .iter()
            .any(|stored| stored.satisfies && stored.attestation.obligation_id == obligation),
    }
}

/// The withdrawals of an agreement by the record that claimed them, oldest first, with their money.
fn returns_of(agreement: &AgreementProjection) -> Vec<(String, Owed)> {
    let mut found: Vec<(usize, String, Owed)> = agreement
        .obligations
        .iter()
        .filter(|(_, node)| {
            node.type_uri == REFUND_RETURN && node.state != ObligationState::Cancelled
        })
        .filter_map(|(id, node)| {
            let line = line_of(node)?;
            let opening = agreement.obligations.iter().find(|(_, other)| {
                other.type_uri == RECEIVE_RETURN && line_of(other) == Some(line)
            })?;
            let record = facts(agreement, &opening.0, LINE_CLAIMED).find_map(|fact| fact.record)?;
            let place = LineKind::Return.place(line);
            Some((place, record, money_of(agreement, id)))
        })
        .collect();
    found.sort_by_key(|(place, _, _)| *place);
    found
        .into_iter()
        .map(|(_, record, owed)| (record, owed))
        .collect()
}

/// What a refund step still has to pay back, when its amount is known.
pub(super) fn still_owed(agreement: &AgreementProjection, obligation: &str) -> Option<OwedMoney> {
    let currency = facts(agreement, obligation, OWED).next()?.currency;
    let money = money_of(agreement, obligation);
    let amount_minor = money.owed_minor? - money.paid_minor;
    (!money.settled && amount_minor > 0).then_some(OwedMoney {
        amount_minor,
        currency,
    })
}
