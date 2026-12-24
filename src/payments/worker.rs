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
    Ok(worked || ledger_once(a, None).await?)
}

/// One step without a provider: renew a subscription, or settle a kernel effect whose payment has ended. A shop that keeps its
/// own time asks for its own steps; without a shop the step belongs to any other one.
pub(crate) async fn ledger_once(a: &App, shop: Option<&str>) -> Result<bool> {
    Ok(super::subscriptions::once(a, shop).await?
        || crate::glass_ops_psp::settle_one(a, shop).await?)
}
