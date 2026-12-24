//! The outbox events the orders component publishes: typed payloads behind `contracts/events/`.
use serde_json::Value;
use veyndo_core::event;

event! {
    /// An order mutation was recorded: the audited change kind, its target state and the new order revision.
    #[event(kinds = ["order.updated"], version = 1)]
    pub struct OrderUpdated<'a> {
        order_id: &'a str => "orderId",
        kind: Option<&'a str> => "kind",
        state: Option<&'a str> => "state",
        revision: Option<i64> => "revision",
    }
}

event! {
    /// The order, its payment or one delivery moved to a new state; `order` is the order snapshot without the cart token.
    #[event(kinds = ["order.state_changed", "payment.state_changed", "delivery.state_changed"], version = 1)]
    pub struct StateChanged<'a> {
        order_id: &'a str => "orderId",
        kind: &'a str => "kind",
        from: Option<&'a str> => "from",
        state: &'a str => "state",
        revision: i64 => "revision",
        request_key: Option<&'a str> => "requestKey",
        order: Value => "order",
    }
}

event! {
    /// Positions of one delivery were split into a new parcel; `order` is the snapshot without the cart token.
    #[event(kinds = ["delivery.split"], version = 1)]
    pub struct DeliverySplit<'a> {
        order_id: &'a str => "orderId",
        delivery_id: &'a str => "deliveryId",
        source_index: usize => "sourceIndex",
        positions: Value => "positions",
        kind: &'a str => "kind",
        state: &'a str => "state",
        revision: u64 => "revision",
        request_key: &'a str => "requestKey",
        order: Value => "order",
    }
}

event! {
    /// The shop accepted a withdrawal, or goods are back. `coming` lists the pieces that come or came back, `refundMinor` is what the buyer gets back for them. `restocked` lists the returned pieces that went into the stock again, once somebody decided that.
    #[event(kinds = ["order.return_changed"], version = 1)]
    pub struct ReturnChanged<'a> {
        order_id: &'a str => "orderId",
        return_id: &'a str => "returnId",
        state: &'a str => "state",
        whole: bool => "whole",
        positions: Value => "positions",
        coming: Value => "coming",
        refund_minor: i64 => "refundMinor",
        revision: i64 => "revision",
    }
    optional { restocked: Value => "restocked" }
}

event! {
    /// A receipt (invoice, delivery note, cancellation) was issued for an order.
    #[event(kinds = ["document.created"], version = 1)]
    pub struct ReceiptCreated<'a> {
        order_id: &'a str => "orderId",
        document_id: &'a str => "documentId",
        kind: &'a str => "kind",
    }
}

event! {
    /// A carrier app stored a shipping or return document for a package of an order.
    #[event(kinds = ["document.created"], version = 1)]
    pub struct CarrierDocumentCreated<'a> {
        order_id: &'a str => "orderId",
        document_id: &'a str => "documentId",
        kind: &'a str => "kind",
        source_app: &'a str => "sourceApp",
    }
}

event! {
    /// The seller master data of the shop or one sales channel was saved.
    #[event(kinds = ["settings.master_data_changed"], version = 1)]
    pub struct MasterDataSaved<'a> {
        revision: i64 => "revision",
        sales_channel_id: Option<&'a str> => "salesChannelId",
    }
}

event! {
    /// A staging release published seller master data to the live shop.
    #[event(kinds = ["settings.master_data_changed"], version = 1)]
    pub struct MasterDataReleased<'a> {
        release: &'a str => "release",
    }
}

event! {
    /// The custom field values of a order or one of its line items were set or removed; `custom` is the stored value document (type, fields, revision; line items keyed by product id).
    #[event(kinds = ["order.custom_fields_changed"], version = 1)]
    pub struct CustomFieldsChanged<'a> {
        resource: &'a str => "resource",
        id: &'a str => "id",
        line_item: Option<&'a str> => "lineItem",
        type_id: Option<&'a str> => "type",
        revision: i64 => "revision",
        custom: serde_json::Value => "custom",
    }
}

event! {
    /// A version of a business model was compiled and stored; `digest` is its compiled digest.
    #[event(kinds = ["commerce.model.compiled"], version = 1)]
    pub struct ModelCompiled<'a> {
        model_id: &'a str => "modelId",
        version: &'a str => "version",
        digest: &'a str => "digest",
    }
}

event! {
    /// An agreement was committed on a published model version, by a purchase or by the merchant; `orderId` is empty for
    /// one that belongs to no order.
    #[event(kinds = ["agreement.committed"], version = 1, source = SqlTrigger)]
    pub struct AgreementCommitted<'a> {
        agreement_id: &'a str => "agreementId",
        order_id: Option<&'a str> => "orderId",
        model_id: &'a str => "modelId",
        model_version: &'a str => "modelVersion",
    }
}

event! {
    /// Something one party of an agreement owes the other was done, or its due moment passed without it. `step` is the
    /// type of the obligation; `dueAt` is in seconds since 1970 and empty without an agreed date.
    #[event(kinds = ["obligation.satisfied", "obligation.overdue"], version = 1, source = SqlTrigger)]
    pub struct ObligationChanged<'a> {
        agreement_id: &'a str => "agreementId",
        order_id: Option<&'a str> => "orderId",
        obligation_id: &'a str => "obligationId",
        node_key: &'a str => "nodeKey",
        step: &'a str => "step",
        debtor: &'a str => "debtor",
        creditor: &'a str => "creditor",
        due_at: Option<i64> => "dueAt",
    }
}

event! {
    /// A billing period of an agreement was closed and billed; `closedBy` is `shop` when it ended and nobody had closed
    /// it, else `member`.
    #[event(kinds = ["usage.period_closed"], version = 1, source = SqlTrigger)]
    pub struct UsagePeriodClosed<'a> {
        agreement_id: &'a str => "agreementId",
        order_id: Option<&'a str> => "orderId",
        period_key: &'a str => "periodKey",
        units: i64 => "units",
        total_minor: i64 => "totalMinor",
        currency: Option<&'a str> => "currency",
        closed_by: &'a str => "closedBy",
    }
}

event! {
    /// A rented thing was handed over or came back; `state` is `damaged` when it came back with a claim.
    #[event(kinds = ["rental.handed_over", "rental.returned"], version = 1)]
    pub struct RentalMoved<'a> {
        rental_id: &'a str => "rentalId",
        order_id: &'a str => "orderId",
        resource_key: &'a str => "resourceKey",
        state: &'a str => "state",
        deposit_minor: i64 => "depositMinor",
        deposit_captured_minor: i64 => "depositCapturedMinor",
        revision: i64 => "revision",
    }
}

event! {
    /// An access right was granted, started, used, renewed, suspended or revoked. Its holder is not published.
    #[event(kinds = ["entitlement.changed"], version = 1)]
    pub struct EntitlementChanged<'a> {
        entitlement_id: &'a str => "entitlementId",
        order_id: &'a str => "orderId",
        subject_id: &'a str => "subjectId",
        change: &'a str => "change",
        state: &'a str => "state",
        used_count: i64 => "usedCount",
        valid_until: Option<i64> => "validUntil",
        revision: i64 => "revision",
    }
}

/// The registry entries of this component.
pub const EVENTS: &[veyndo_core::events::Spec] = {
    use veyndo_core::events::Event;
    &[
        CustomFieldsChanged::SPEC,
        OrderUpdated::SPEC,
        StateChanged::SPEC,
        DeliverySplit::SPEC,
        ReturnChanged::SPEC,
        ReceiptCreated::SPEC,
        CarrierDocumentCreated::SPEC,
        MasterDataSaved::SPEC,
        MasterDataReleased::SPEC,
        ModelCompiled::SPEC,
        AgreementCommitted::SPEC,
        ObligationChanged::SPEC,
        UsagePeriodClosed::SPEC,
        RentalMoved::SPEC,
        EntitlementChanged::SPEC,
    ]
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use veyndo_core::events::Event;

    #[test]
    fn payloads_equal_the_json_the_producers_stored_before() {
        let order = json!({"id":"o","state":"open"});
        let checks = [
            (
                RentalMoved {
                    rental_id: "r",
                    order_id: "o",
                    resource_key: "drill",
                    state: "returned",
                    deposit_minor: 500,
                    deposit_captured_minor: 0,
                    revision: 3,
                }
                .payload(),
                json!({"rentalId":"r","orderId":"o","resourceKey":"drill","state":"returned","depositMinor":500,"depositCapturedMinor":0,"revision":3}),
            ),
            (
                EntitlementChanged {
                    entitlement_id: "e",
                    order_id: "o",
                    subject_id: "course",
                    change: "redeem",
                    state: "active",
                    used_count: 1,
                    valid_until: None,
                    revision: 2,
                }
                .payload(),
                json!({"entitlementId":"e","orderId":"o","subjectId":"course","change":"redeem","state":"active","usedCount":1,"validUntil":null,"revision":2}),
            ),
            (
                ModelCompiled {
                    model_id: "rental",
                    version: "1.0.0",
                    digest: "d",
                }
                .payload(),
                json!({"modelId":"rental","version":"1.0.0","digest":"d"}),
            ),
            (
                OrderUpdated {
                    order_id: "o",
                    kind: Some("order"),
                    state: Some("paid"),
                    revision: Some(3),
                }
                .payload(),
                json!({"orderId":"o","kind":json!("order"),"state":json!("paid"),"revision":json!(3)}),
            ),
            (
                OrderUpdated {
                    order_id: "o",
                    kind: None,
                    state: None,
                    revision: None,
                }
                .payload(),
                json!({"orderId":"o","kind":Value::Null,"state":Value::Null,"revision":Value::Null}),
            ),
            (
                StateChanged {
                    order_id: "o",
                    kind: "payment",
                    from: Some("open"),
                    state: "paid",
                    revision: 4,
                    request_key: None,
                    order: order.clone(),
                }
                .payload(),
                json!({"orderId":"o","kind":"payment","from":json!("open"),"state":"paid","revision":3+1,"requestKey":None::<&str>,"order":order}),
            ),
            (
                DeliverySplit {
                    order_id: "o",
                    delivery_id: "d",
                    source_index: 0,
                    positions: json!([{"id":"p","quantity":1}]),
                    kind: "delivery",
                    state: "split",
                    revision: 2,
                    request_key: "key",
                    order: order.clone(),
                }
                .payload(),
                json!({"orderId":"o","deliveryId":"d","sourceIndex":0usize,"positions":[{"id":"p","quantity":1}],"kind":"delivery","state":"split","revision":1u64+1,"requestKey":"key","order":order}),
            ),
            (
                ReceiptCreated {
                    order_id: "o",
                    document_id: "r",
                    kind: "invoice",
                }
                .payload(),
                json!({"orderId":"o","documentId":"r","kind":"invoice"}),
            ),
            (
                CarrierDocumentCreated {
                    order_id: "o",
                    document_id: "r",
                    kind: "shipping_label",
                    source_app: "dhl",
                }
                .payload(),
                json!({"orderId":"o","documentId":"r","kind":"shipping_label","sourceApp":"dhl"}),
            ),
            (
                MasterDataSaved {
                    revision: 2,
                    sales_channel_id: Some("web"),
                }
                .payload(),
                json!({"revision":1+1,"salesChannelId":Some("web")}),
            ),
            (
                MasterDataReleased { release: "company" }.payload(),
                json!({"release":"company"}),
            ),
        ];
        for (new, old) in checks {
            assert_eq!(new.unwrap(), old);
        }
    }
}
