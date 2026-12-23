//! Turns one outbox event into durable flow jobs inside the outbox transaction; a broken flow fails alone, never the whole event.
use crate::domain::flow_projection::{
    job_definition, orderless, projected, public_event, rule_context,
};
use crate::domain::inputs::{named, without_value};
use crate::ports::{AgreementFacts, records};
use crate::store::{facts, inputs, rule_snapshot};
use crate::types::flow::Flow;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{merge, view};
use veyndo_core::{Result, bad, uid};
use veyndo_shop::types::cart::StoredCart;

/// The empty cart an orderless event is evaluated against.
fn event_cart(t: &str) -> Result<StoredCart> {
    Ok(StoredCart {
        id: String::new(),
        tenant: t.into(),
        token: String::new(),
        data: serde_json::from_value(json!({"items":[],"group":"consumer","email":null,"company":null,"session":"app-event","buyer":null,"order":null})).map_err(|_| bad("Invalid event context"))?,
        revision: 0,
        status: "event".into(),
    })
}

/// Records a failed flow job for one flow and event.
async fn failed(
    tx: &mut sqlx::PgConnection,
    t: &str,
    flow: &str,
    event: i64,
    definition: Value,
    error: &str,
) -> Result<()> {
    sqlx::query!("INSERT INTO flow_jobs(id,tenant,flow,event_id,definition,state,error) VALUES($1,$2,$3,$4,$5,'failed',$6) ON CONFLICT(tenant,flow,event_id) DO NOTHING", uid(), t, flow, event, definition, error).execute(&mut *tx).await?;
    Ok(())
}

/// Queues a job for every active flow of the event whose condition matches the frozen rule context.
pub async fn project(
    tx: &mut sqlx::PgConnection,
    t: &str,
    event: i64,
    kind: &str,
    data: &Value,
) -> Result<()> {
    if !projected(kind) {
        return Ok(());
    }
    let data = &public_event(kind, data);
    let rows = sqlx::query!("SELECT id,data FROM commerce_flows WHERE tenant=$1 AND data->>'event'=$2 AND data->>'active'='true' ORDER BY id FOR SHARE", t, kind)
        .fetch_all(&mut *tx)
        .await?;
    if rows.is_empty() {
        return Ok(());
    }
    let subject: EventOrder = view(data);
    let order_id = subject.order_id.as_str().unwrap_or("");
    let order = records()?.order_cart(tx, t, order_id).await?;
    let (cart, q) = if let Some((cart, order_data)) = order {
        (cart, data.get("order").cloned().unwrap_or(order_data))
    } else {
        if !orderless(kind) {
            return Ok(());
        }
        (event_cart(t)?, json!({"cart":{}}))
    };
    let mut context = rule_context(kind, data, &q);
    let mut rule_facts = facts::rule_facts(tx, &cart, &context).await?;
    if !order_id.is_empty() {
        facts::order_facts(tx, t, order_id, &q, &mut rule_facts).await?;
    }
    let agreement = agreement_facts(tx, t, &subject).await?;
    merge(&mut rule_facts, json!({ "agreement": agreement }))?;
    merge(&mut context, json!({ "ruleFacts": rule_facts }))?;
    for row in rows {
        let (id, mut raw) = (row.id, row.data);
        let mut missing = match inputs::resolve(tx, t, &mut raw).await {
            Ok(missing) => missing,
            Err(error) => {
                let definition = json!({"flow":raw,"orderId":order_id});
                failed(tx, t, &id, event, definition, &error.1).await?;
                continue;
            }
        };
        let f: Flow = match serde_json::from_value(raw.clone()) {
            Ok(flow) => flow,
            Err(_) => {
                let definition = json!({"flow":raw,"orderId":order_id});
                failed(tx, t, &id, event, definition, "Invalid stored flow schema").await?;
                continue;
            }
        };
        if !f.active || f.event != kind {
            continue;
        }
        // Reference limits and malformed definitions belong to this flow, not to the whole outbox event.
        let mut frozen_facts = rule_facts.clone();
        let attached = rule_snapshot::attach(tx, t, &raw, &mut frozen_facts).await;
        let mut frozen = context.clone();
        merge(&mut frozen, json!({ "ruleFacts": frozen_facts }))?;
        let matched = match attached {
            // What an open input decides is unknown, also under NOT.
            Ok(_) if !named(&json!(f.condition))?.is_empty() => Err(bad(without_value(&missing))),
            Ok(open) => {
                missing.extend(open);
                f.condition.checked_matches(&cart, &frozen)
            }
            Err(error) => Err(error),
        };
        // An event the flow does not ask for stays without a job. One it asks for runs whole or not at all: a step
        // further on whose input, or whose rule's input, has no value keeps the first step from running too.
        let matched = matched.and_then(|asked| {
            if asked && !missing.is_empty() {
                return Err(bad(without_value(&missing)));
            }
            Ok(asked)
        });
        match matched {
            Err(error) => {
                let definition = json!({"flow":f,"orderId":order_id});
                failed(tx, t, &id, event, definition, &error.1).await?;
            }
            Ok(true) => {
                let definition = job_definition(
                    &json!(f),
                    kind,
                    data,
                    order_id,
                    &q,
                    &json!(cart.data),
                    &frozen,
                );
                sqlx::query!("INSERT INTO flow_jobs(id,tenant,flow,event_id,definition) VALUES($1,$2,$3,$4,$5) ON CONFLICT(tenant,flow,event_id) DO NOTHING", uid(), t, &id, event, definition).execute(&mut *tx).await?;
            }
            Ok(false) => {}
        }
    }
    Ok(())
}

/// What the agreement an event is about, or the one of its order, owes; nothing when the event names neither.
async fn agreement_facts(
    tx: &mut sqlx::PgConnection,
    t: &str,
    subject: &EventOrder,
) -> Result<Option<AgreementFacts>> {
    let (order, agreement) = (subject.order_id.as_str(), subject.agreement_id.as_str());
    if order.is_none() && agreement.is_none() {
        return Ok(None);
    }
    records()?.agreement_facts(tx, t, order, agreement).await
}

/// The order and the agreement an outbox event is about.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EventOrder {
    order_id: Value,
    agreement_id: Value,
}
