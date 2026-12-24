//! The outbox events the payments component publishes: typed payloads behind `contracts/events/`.
use serde_json::Value;
use veyndo_core::event;

event! {
    /// The payment ledger recorded a provider state for an attempt; `payment.captured` marks the first capture.
    /// `order` is the order snapshot without the cart token.
    #[event(kinds = ["payment.captured", "payment.updated"], version = 1)]
    pub struct AttemptRecorded<'a> {
        order_id: &'a str => "orderId",
        attempt_id: &'a str => "attemptId",
        state: &'a str => "state",
        provider: &'a str => "provider",
        environment: &'a str => "environment",
        real_money_charged: bool => "realMoneyCharged",
        order: Value => "order",
    }
}

event! {
    /// Accepted recipient instructions (for example bank transfer details) became available with an invoice snapshot.
    /// Apps receive `order` and `paymentInstructions` only with customer and instruction data rights.
    #[event(kinds = ["payment.instructions.available"], version = 1)]
    pub struct InstructionsAvailable<'a> {
        order_id: &'a str => "orderId",
        attempt_id: &'a str => "attemptId",
        order: Value => "order",
        payment_instructions: Value => "paymentInstructions",
    }
}

event! {
    /// A customer revoked an active saved payment method.
    #[event(kinds = ["payment.instrument.revoked"], version = 1)]
    pub struct InstrumentRevoked<'a> {
        instrument_id: &'a str => "instrumentId",
    }
}

event! {
    /// A provider dispute of a payment was recorded or changed; `heldMinor` is what all disputes of the payment hold back.
    /// No customer or evidence content is published.
    #[event(kinds = ["payment.dispute.created", "payment.dispute.updated", "payment.dispute.evidence_submitted", "payment.dispute.won", "payment.dispute.lost"], version = 1)]
    pub struct DisputeRecorded<'a> {
        dispute_id: &'a str => "disputeId",
        attempt_id: &'a str => "attemptId",
        order_id: &'a str => "orderId",
        status: &'a str => "status",
        reason: &'a str => "reason",
        amount_minor: i64 => "amountMinor",
        currency: &'a str => "currency",
        currency_scale: i16 => "currencyScale",
        evidence_due_by: Option<&'a str> => "evidenceDueBy",
        held_minor: i64 => "heldMinor",
        provider: &'a str => "provider",
        environment: &'a str => "environment",
    }
}

event! {
    /// A subscription changed its state: created, renewed, a renewal failed or needs the customer, paused, resumed or cancelled.
    /// `actionUrl` is the provider page where the customer authenticates a renewal that needs it.
    #[event(kinds = ["subscription.created", "subscription.renewed", "subscription.payment_failed", "subscription.action_required", "subscription.paused", "subscription.resumed", "subscription.cancelled"], version = 1)]
    pub struct SubscriptionChanged<'a> {
        subscription_id: &'a str => "subscriptionId",
        customer_id: &'a str => "customerId",
        status: &'a str => "status",
        sequence: i32 => "sequence",
        order_id: Option<&'a str> => "orderId",
        amount_minor: i64 => "amountMinor",
        currency: &'a str => "currency",
        current_period_end: &'a str => "currentPeriodEnd",
        decline_code: Option<&'a str> => "declineCode",
        action_url: Option<&'a str> => "actionUrl",
    }
}

event! {
    /// A risk assessment of a payment changed: decided automatically, waiting for the merchant's review, approved or declined by the merchant, or taught by a chargeback (`outcome`) and a guarantee claim.
    /// `action` is what Core did with the payment (`proceed`, `hold`, `cancel`, `void`, `refund`, `none`). No customer data is published.
    #[event(kinds = ["risk.assessed", "risk.review_required", "risk.approved", "risk.declined", "risk.chargeback", "risk.claim_submitted"], version = 1)]
    pub struct RiskChanged<'a> {
        assessment_id: &'a str => "assessmentId",
        attempt_id: &'a str => "attemptId",
        order_id: &'a str => "orderId",
        decision: Option<&'a str> => "decision",
        review: Option<&'a str> => "review",
        action: Option<&'a str> => "action",
        score: Option<i16> => "score",
        reasons: Value => "reasons",
        guaranteed: bool => "guaranteed",
        outcome: Option<&'a str> => "outcome",
        amount_minor: i64 => "amountMinor",
        currency: &'a str => "currency",
        currency_scale: i16 => "currencyScale",
    }
}

event! {
    /// The share of one party of an order's settlement was paid out; `last` when no other share waits. `releasedMinor` is what
    /// the party gets. Where it owed the shop money from other orders, `setOffMinor` is what was deducted: both add up to the share,
    /// and nothing is left to pay when all of it was deducted.
    #[event(kinds = ["payout.released"], version = 1)]
    pub struct PayoutReleased<'a> {
        order_id: &'a str => "orderId",
        party_id: &'a str => "partyId",
        released_minor: i64 => "releasedMinor",
        currency: &'a str => "currency",
        last: bool => "last",
    }
    optional { set_off_minor: i64 => "setOffMinor" }
}

event! {
    /// Money came back from a party that owed it, because a refund had taken from its share after the payout. `owedMinor` is what
    /// it still owes for this order. `setOffAgainst` names the order whose payout it was deducted from; without it the party paid.
    #[event(kinds = ["payout.recovered"], version = 1)]
    pub struct PayoutRecovered<'a> {
        order_id: &'a str => "orderId",
        party_id: &'a str => "partyId",
        amount_minor: i64 => "amountMinor",
        owed_minor: i64 => "owedMinor",
        currency: &'a str => "currency",
    }
    optional { set_off_against: &'a str => "setOffAgainst" }
}

event! {
    /// Nobody knows whether a payment operation took place, and the provider did not say so in time: a person has to look
    /// at the provider's own records. `jobId` names the operation in the shop's payment records.
    #[event(kinds = ["payment.clarification_required"], version = 1)]
    pub struct ClarificationRequired<'a> {
        order_id: &'a str => "orderId",
        attempt_id: &'a str => "attemptId",
        job_id: &'a str => "jobId",
        operation: &'a str => "operation",
        amount_minor: i64 => "amountMinor",
        currency: &'a str => "currency",
        currency_scale: i16 => "currencyScale",
        provider: &'a str => "provider",
        environment: &'a str => "environment",
    }
}

/// The registry entries of this component.
pub const EVENTS: &[veyndo_core::events::Spec] = {
    use veyndo_core::events::Event;
    &[
        AttemptRecorded::SPEC,
        InstructionsAvailable::SPEC,
        InstrumentRevoked::SPEC,
        DisputeRecorded::SPEC,
        SubscriptionChanged::SPEC,
        RiskChanged::SPEC,
        PayoutReleased::SPEC,
        PayoutRecovered::SPEC,
        ClarificationRequired::SPEC,
    ]
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use veyndo_core::events::Event;

    #[test]
    fn payloads_equal_the_json_the_producers_stored_before() {
        let order = json!({"id":"o"});
        let (environment, state) = ("live", "captured");
        let checks = [
            (
                AttemptRecorded {
                    order_id: "o",
                    attempt_id: "a",
                    state,
                    provider: "paypal",
                    environment,
                    real_money_charged: true,
                    order: order.clone(),
                }
                .payload(),
                json!({"orderId":"o","attemptId":"a","state":state,"provider":"paypal","environment":environment,"realMoneyCharged":environment=="live" && state=="captured","order":order}),
            ),
            (
                InstructionsAvailable {
                    order_id: "o",
                    attempt_id: "a",
                    order: order.clone(),
                    payment_instructions: json!({"iban":"x"}),
                }
                .payload(),
                json!({"orderId":"o","attemptId":"a","order":order,"paymentInstructions":{"iban":"x"}}),
            ),
            (
                PayoutReleased {
                    order_id: "o",
                    party_id: "vendor",
                    released_minor: 900,
                    currency: "EUR",
                    last: true,
                    set_off_minor: None,
                }
                .payload(),
                json!({"orderId":"o","partyId":"vendor","releasedMinor":900,"currency":"EUR","last":true}),
            ),
            (
                PayoutRecovered {
                    order_id: "o",
                    party_id: "vendor",
                    amount_minor: 300,
                    owed_minor: 600,
                    currency: "EUR",
                    set_off_against: Some("p"),
                }
                .payload(),
                json!({"orderId":"o","partyId":"vendor","amountMinor":300,"owedMinor":600,"currency":"EUR","setOffAgainst":"p"}),
            ),
            (
                InstrumentRevoked { instrument_id: "i" }.payload(),
                json!({"instrumentId":"i"}),
            ),
        ];
        for (new, old) in checks {
            assert_eq!(new.unwrap(), old);
        }
    }
}
