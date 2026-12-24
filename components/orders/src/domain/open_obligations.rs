//! What an order still owes: the list the workspace shows and the refusal every way of completing an order gives.
use crate::domain::kernel_steps::CAPTURE_PAYMENT;
use serde::Serialize;
use serde_json::{Value, json};
use veyndo_core::Failure;

/// The state an order can only reach without open obligations. Final states a shop or an app adds follow the same rule.
pub const COMPLETED: &str = "completed";
/// The reason code of a refused completion; the obligations follow after a colon.
pub const REASON: &str = "openObligations";

/// Whether a guard refuses completion only because something is not done yet. The agreement names those steps.
pub fn is_unfinished(reason: &str) -> bool {
    matches!(reason, "paymentFirst" | "deliveryFirst")
}

/// One obligation of an order that is neither satisfied nor cancelled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenObligation {
    /// The name of the step in the agreement, such as `ship_parcel` or `rental_1_return`.
    pub node_key: String,
    /// Its type from `kernel_steps`.
    pub obligation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// `ready`, or `pending` while an earlier step is open.
    pub state: String,
    /// Whether the step was already done and only waits for an earlier one.
    pub recorded: bool,
    /// How the order screen records the step, when no payment, parcel or return does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<Confirmation>,
    /// The money that still has to go back before a refund is complete.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owed: Option<OwedMoney>,
}

/// An amount in the smallest unit of its currency.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwedMoney {
    pub amount_minor: i64,
    pub currency: String,
}

/// What a merchant confirms to settle a step that is ready.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Confirmation {
    /// Nothing in the shop records the step, so the word of the merchant settles it (`commerce.agreements.settle`).
    Word,
    /// The rental behind the step moves on (`commerce.rentals.transition`).
    Rental {
        id: String,
        action: &'static str,
        revision: i64,
    },
}

/// The refusal that names every open obligation, the same for HTTP, flows and agents.
pub fn refusal(open: &[OpenObligation]) -> Failure {
    let names: Vec<&str> = open.iter().map(|open| open.node_key.as_str()).collect();
    Failure::conflict_at(
        "/openObligations",
        format!("{REASON}: {}", names.join(", ")),
    )
}

/// Add the open obligations to the action catalogue, and disable finishing while one of them still has to be done.
/// `settles_payment`: completing the order captures its authorized payment. `may_confirm`: whether the member may change
/// orders; without the right an obligation names no way to settle it.
pub fn describe(
    workflow: &mut Value,
    open: &[OpenObligation],
    settles_payment: bool,
    may_confirm: bool,
) {
    let blocked = open
        .iter()
        .any(|open| !open.recorded && !(settles_payment && open.obligation == CAPTURE_PAYMENT));
    let Some(fields) = workflow.as_object_mut() else {
        return;
    };
    let last: Vec<Value> = fields
        .get("states")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|state| state.get("terminal") == Some(&json!(true)))
        .filter_map(|state| state.get("id").cloned())
        .filter(|id| id != "cancelled")
        .chain([json!(COMPLETED)])
        .collect();
    if blocked && let Some(actions) = fields.get_mut("actions").and_then(Value::as_array_mut) {
        for action in actions
            .iter_mut()
            .filter_map(Value::as_object_mut)
            .filter(|action| {
                action.get("kind") == Some(&json!("order"))
                    && action
                        .get("state")
                        .is_some_and(|state| last.contains(state))
                    && (action.get("enabled") == Some(&json!(true))
                        || action
                            .get("reason")
                            .and_then(Value::as_str)
                            .is_some_and(is_unfinished))
            })
        {
            action.insert("enabled".into(), json!(false));
            action.insert("reason".into(), json!(REASON));
        }
    }
    let mut open = open.to_vec();
    if !may_confirm {
        open.iter_mut().for_each(|open| open.confirm = None);
    }
    fields.insert("openObligations".into(), json!(open));
}

#[cfg(test)]
mod tests {
    use super::{Confirmation, OpenObligation, describe, refusal};
    use crate::domain::kernel_steps::{CAPTURE_PAYMENT, CONFIRM_DELIVERY, SHIP_PARCEL};
    use serde_json::{Value, json};

    fn open(node_key: &str, obligation: &str, recorded: bool) -> OpenObligation {
        OpenObligation {
            node_key: node_key.into(),
            obligation: obligation.into(),
            line: None,
            state: "pending".into(),
            recorded,
            confirm: None,
            owed: None,
        }
    }

    fn workflow() -> Value {
        json!({"states":[
            {"id":"in_progress","terminal":false},{"id":"completed","terminal":true},
            {"id":"cancelled","terminal":true},{"id":"archived","terminal":true}],"actions":[
            {"id":"approve","kind":"order","state":"completed","enabled":true,"reason":null},
            {"id":"cancel","kind":"order","state":"cancelled","enabled":true,"reason":null},
            {"id":"stop","kind":"order","state":"completed","enabled":false,"reason":"lifecyclePermission"},
            {"id":"later","kind":"order","state":"completed","enabled":false,"reason":"paymentFirst"},
            {"id":"archive","kind":"order","state":"archived","enabled":true,"reason":null},
            {"id":"hold","kind":"order","state":"in_progress","enabled":true,"reason":null}]})
    }

    #[test]
    fn the_refusal_names_every_open_obligation() {
        let error = refusal(&[
            open("capture_payment", CAPTURE_PAYMENT, false),
            open("ship_parcel", SHIP_PARCEL, false),
        ]);
        assert_eq!(error.0.as_u16(), 409);
        assert_eq!(error.1, "openObligations: capture_payment, ship_parcel");
        assert_eq!(error.problem()["pointer"], "/openObligations");
    }

    #[test]
    fn completing_waits_for_what_is_not_done_yet() {
        let mut blocked = workflow();
        describe(
            &mut blocked,
            &[open("ship_parcel", SHIP_PARCEL, false)],
            false,
            true,
        );
        assert_eq!(
            blocked["actions"][0],
            json!({"id":"approve","kind":"order","state":"completed","enabled":false,"reason":"openObligations"})
        );
        assert_eq!(blocked["actions"][1], workflow()["actions"][1]);
        assert_eq!(blocked["actions"][2]["reason"], "lifecyclePermission");
        // The screen gives the reason the refused request gives.
        assert_eq!(blocked["actions"][3]["reason"], "openObligations");
        assert_eq!(blocked["openObligations"][0]["nodeKey"], "ship_parcel");
        // Any other final state is reached under the same rule; a state on the way there is not.
        assert_eq!(blocked["actions"][4]["reason"], "openObligations");
        assert_eq!(blocked["actions"][5], workflow()["actions"][5]);

        // A delivered order with an authorized payment is captured by completing it.
        let waiting = [
            open("capture_payment", CAPTURE_PAYMENT, false),
            open("attest_delivery", CONFIRM_DELIVERY, true),
        ];
        let mut settles = workflow();
        describe(&mut settles, &waiting, true, true);
        assert_eq!(settles["actions"], workflow()["actions"]);
        let mut unpaid = workflow();
        describe(&mut unpaid, &waiting, false, true);
        assert_eq!(unpaid["actions"][0]["enabled"], false);

        let mut done = workflow();
        describe(&mut done, &[], false, true);
        assert_eq!(done["actions"], workflow()["actions"]);
        assert_eq!(done["openObligations"], json!([]));
    }

    #[test]
    fn a_reader_sees_what_is_owed_and_no_way_to_settle_it() {
        let mut settled_by_word = open("hand_over", SHIP_PARCEL, false);
        settled_by_word.confirm = Some(Confirmation::Word);
        let described = |may_confirm| {
            let mut order = workflow();
            describe(
                &mut order,
                std::slice::from_ref(&settled_by_word),
                false,
                may_confirm,
            );
            order["openObligations"][0].clone()
        };
        assert_eq!(described(true)["confirm"], json!({"kind":"word"}));
        let read = described(false);
        assert_eq!(read["nodeKey"], "hand_over");
        assert!(read.get("confirm").is_none(), "{read}");
    }
}
