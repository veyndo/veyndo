//! Leased payment jobs and subscription renewals; the component owns the claim, the fence, the receipt and the schedule, this file binds the server ports.
use crate::foundation::App;
use veyndo_core::Result;

pub(crate) async fn payment_once(a: &App) -> Result<bool> {
    let worked = veyndo_payments::service::worker::payment_once(
        &super::host::PaymentHost,
        &super::host::Gateway(a),
        a,
    )
    .await?;
    // Subscription renewals and kernel effects whose payment has ended share the payment worker lane.
    Ok(worked
        || super::subscriptions::once(a).await?
        || crate::glass_ops_psp::settle_one(a).await?)
}
