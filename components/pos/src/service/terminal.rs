//! Card terminals at the register: list, pair and remove the channel's readers, and collect or cancel the in-person payment of the current sale on a reader; the payments component owns the provider calls and the durable jobs.
use crate::domain::input::Input;
use crate::ports::Register;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{RequestContext, Result, State, bad};
use veyndo_identity::merchant;
use veyndo_payments::http::status::read_sale;
use veyndo_payments::service::terminal;
use veyndo_payments::store::commands;

/// The provider attempt of a completed sale.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Sale {
    #[serde(deserialize_with = "lenient")]
    payment: SalePayment,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SalePayment {
    attempt_id: Value,
}

/// One terminal operation of the register.
pub async fn invoke(
    reg: &dyn Register,
    a: &State,
    h: &RequestContext,
    channel: &str,
    op: &str,
    input: &Input,
) -> Result<Value> {
    let payments = reg
        .payments()
        .ok_or(bad("Card readers are unavailable for this register"))?;
    match op {
        "readers" => terminal::readers(payments, a, h, channel, input.refresh == Some(true)).await,
        "reader_register" => {
            terminal::register(
                payments,
                a,
                h,
                channel,
                &json!({"registrationCode":input.registration_code,"label":input.label,"requestKey":input.request_key}),
            )
            .await
        }
        "reader_remove" => {
            terminal::remove(
                payments,
                a,
                h,
                channel,
                &json!({"readerId":input.reader_id,"requestKey":input.request_key}),
            )
            .await
        }
        _ => {
            let c = reg.carts().load(h).await?;
            let order = c.data.order.as_ref().ok_or(bad("POS sale not completed"))?;
            let id = view::<Sale>(order)
                .payment
                .attempt_id
                .as_str()
                .map(str::to_owned)
                .ok_or(bad("Sale has no provider attempt"))?;
            commands::customer(a, h, &id).await?;
            terminal::command(
                a,
                h,
                &id,
                op,
                input.reader_id.as_deref().ok_or(bad("readerId required"))?,
                input.request_key.as_deref().ok_or(bad("Request key required"))?,
            )
            .await?;
            read_sale(a, &merchant(h)?, &id, &c.id).await
        }
    }
}
