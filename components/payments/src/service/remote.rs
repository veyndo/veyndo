//! Builds the pinned adapter request of one payment operation; the gateway owns transport and admission.
use crate::domain::attempt::Attempt;
use crate::domain::return_urls;
use crate::domain::subscriptions::AGREED_PLAN;
use crate::ports::Gateway;
use crate::store::order_ledger::order_document;
use serde::Serialize;
use serde_json::{Value, json};
use veyndo_core::document::merge;
use veyndo_core::{Result, State};
use veyndo_orders::domain::order_patches::strip_cart_token;

/// The funding choice the adapter receives with a payment operation.
#[derive(Serialize)]
struct Funded<'a> {
    funding: &'a Value,
}

/// What the adapter learns of a payment's context: nothing the ledger or the subscription schedule keeps for itself.
fn told(context: &Value) -> Value {
    let mut context = context.clone();
    if let Some(context) = context.as_object_mut() {
        context.remove("providerRefunds");
        context.remove("captureReceipts");
        // The credential travels once, as operation input; the context echo never carries the token.
        context.remove("delegatedCredential");
        if let Some(funding) = context.get_mut("funding").and_then(Value::as_object_mut) {
            funding.remove(AGREED_PLAN);
        }
    }
    context
}

pub async fn execute(
    gateway: &dyn Gateway,
    a: &State,
    p: &Attempt,
    op: &str,
    key: &str,
    input: &Value,
) -> Result<Value> {
    crate::service::funding::dispatch_check(a, p, op).await?;
    let mut order: Value = if [
        "inspect",
        "instructions",
        "vault_revoke",
        "dispute_sync",
        "dispute_evidence",
        "dispute_accept",
        "terminal_cancel",
    ]
    .contains(&op)
    {
        Value::Null
    } else {
        order_document(&a.db, &p.tenant, &p.order).await?
    };
    strip_cart_token(&mut order)?;
    let ctx = p.ctx();
    let (return_url, cancel_url) = if let Some(origin) = ctx.return_origin.as_str() {
        return_urls::build(
            origin,
            &p.tenant,
            ctx.channel.as_str().unwrap_or("default"),
            &p.id,
            p.environment == "live",
        )?
    } else {
        return_urls::urls(
            &p.tenant,
            ctx.channel.as_str().unwrap_or("default"),
            &p.id,
            p.environment == "live",
        )?
    };
    let context = told(&p.context);
    let mut input = input.clone();
    // A question about the creation carries what the creation carried, so the provider can recognise its charge.
    let carried = if op == "reconcile" && about_creation(&input) {
        "create"
    } else {
        op
    };
    if let Some(credential) = crate::service::agent_payments::for_operation(&p.context, carried) {
        if !input.is_object() {
            input = json!({});
        }
        if let Some(i) = input.as_object_mut() {
            i.insert("delegatedCredential".into(), credential);
        }
    }
    let capture_id = input
        .get("captureId")
        .cloned()
        .unwrap_or_else(|| json!(p.capture));
    let mut body = json!({"apiVersion":"1","provider":p.provider,"adapterVersion":p.adapter_version,"tenant":p.tenant,"attemptId":p.id,"orderId":p.order,"environment":p.environment,"accountRef":ctx.account_ref,"method":ctx.method,"intent":ctx.intent,"amountMinor":p.amount,"currency":p.currency,"currencyScale":p.currency_scale,"reference":p.provider_order,"captureId":capture_id,"context":context,"operation":op,"requestKey":key,"input":&input,"order":order,"returnUrl":return_url,"cancelUrl":cancel_url});
    if let Some(funding) = context.get("funding") {
        merge(&mut body, Funded { funding })?;
    }
    gateway
        .call(
            &p.tenant,
            &p.provider,
            &p.adapter_version,
            &p.environment,
            "payments/execute",
            &body,
        )
        .await
}

fn about_creation(input: &Value) -> bool {
    input
        .pointer("/effect/operation")
        .is_some_and(|op| op == "create")
}

#[cfg(test)]
mod tests {
    use super::{Funded, told};
    use serde_json::{Value, json};
    use veyndo_core::document::merge;
    use veyndo_orders::domain::order_patches::strip_cart_token;

    #[test]
    fn an_adapter_learns_the_consent_and_not_the_agreed_plan() {
        let context = json!({"method":"card","captureReceipts":{},"providerRefunds":{},"delegatedCredential":{"token":"t"},
            "funding":{"save":true,"consentId":"c","agreedPlan":{"productId":"box","plan":{"intervalUnit":"month"}}}});
        assert_eq!(
            told(&context),
            json!({"method":"card","funding":{"save":true,"consentId":"c"}})
        );
        assert_eq!(told(&Value::Null), Value::Null);
    }

    /// The adapter body keeps the funding choice and the order without its cart token, exactly as the indexed writes did.
    #[test]
    fn typed_adapter_body_patches_match_the_indexed_writes() {
        for order in [json!({"cart":{"token":"t","id":"c"}}), Value::Null] {
            let mut indexed = order.clone();
            if let Some(c) = indexed["cart"].as_object_mut() {
                c.remove("token");
            }
            let mut typed = order.clone();
            strip_cart_token(&mut typed).unwrap();
            assert_eq!(typed, indexed);
        }
        let funding = json!({"save":true});
        let mut indexed = json!({"apiVersion":"1"});
        indexed["funding"] = funding.clone();
        let mut typed = json!({"apiVersion":"1"});
        merge(&mut typed, Funded { funding: &funding }).unwrap();
        assert_eq!(typed, indexed);
    }
}
