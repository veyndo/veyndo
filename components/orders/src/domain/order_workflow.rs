//! One server-derived action catalogue drives UI, HTTP and MCP; built-in business guards cannot be bypassed.
use crate::domain::open_obligations::COMPLETED;
use crate::domain::order_machine::{MachineEdge, OrderMachine};
use crate::domain::order_transitions::{
    HAND_OVER, can_be_handed_over, fulfillment_blocker, paid_at_register,
};
use crate::domain::returns::{returns, settled_parcel, without_goods};
use crate::domain::shown_facts::shown;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::RequestContext;
use veyndo_core::document::{lenient, view};
use veyndo_identity::permit;
use veyndo_pricing::verified_kernel;
/// Whether an order in `state` accepts no further change: a terminal state of its machine or a
/// payment review state the ledger sets (`expired`, `payment_review`).
pub fn terminal(m: &OrderMachine, state: &str) -> bool {
    m.states.iter().any(|s| s.id == state && s.terminal)
        || ["expired", "payment_review"].contains(&state)
}

/// Whether an order that reaches `target` is done for good: `completed`, or a final state a shop or an app added.
/// Such an order owes nothing any more. A cancelled one gives everything back instead.
pub fn finishes(m: &OrderMachine, target: &str) -> bool {
    target != "cancelled"
        && (target == COMPLETED || m.states.iter().any(|s| s.id == target && s.terminal))
}

/// The listed edge that moves an order from `current` to `target` (and, when given, has the
/// requested action id), if the proved `order_transition_admissible` rule admits the move:
/// the edge is listed, its target is a listed state and `current` is not terminal. Over any
/// request sequence this keeps every reachable state listed and terminal orders unchanged
/// (`order_run_listed`, `order_run_terminal_absorbing`).
pub fn admitted_edge<'m>(
    m: &'m OrderMachine,
    current: &str,
    target: &str,
    action: Option<&str>,
) -> Option<&'m MachineEdge> {
    let edge = m
        .transitions
        .iter()
        .find(|e| e.from == current && e.to == target && action.is_none_or(|id| id == e.id));
    let listed = m.states.iter().any(|s| s.id == target);
    verified_kernel::order_transition_admissible(edge.is_some(), listed, terminal(m, current))
        .then_some(edge)
        .flatten()
}

/// The shortest way from `current` to `target` over steps no app attached a rule to; `None` when the lifecycle has none.
pub fn open_way<'m>(
    m: &'m OrderMachine,
    current: &str,
    target: &str,
) -> Option<Vec<&'m MachineEdge>> {
    let mut ways: Vec<(&str, Vec<&'m MachineEdge>)> = vec![(current, Vec::new())];
    let mut seen = std::collections::BTreeSet::from([current]);
    let mut next = 0;
    while let Some((state, way)) = ways.get(next).cloned() {
        if state == target {
            return Some(way);
        }
        next += 1;
        for edge in m.transitions.iter().filter(|e| e.from == state) {
            let step = edge.policy.is_none()
                && admitted_edge(m, state, &edge.to, Some(&edge.id)).is_some();
            if step && seen.insert(&edge.to) {
                ways.push((&edge.to, way.iter().copied().chain([edge]).collect()));
            }
        }
    }
    None
}

pub fn guard(o: &Value, m: &OrderMachine, kind: &str, target: &str) -> Option<&'static str> {
    let order: WorkflowOrder = view(o);
    let state = order.state.as_deref().unwrap_or("");
    let terminal = terminal(m, state);
    if !verified_kernel::order_edit_admissible(terminal) {
        return Some("terminalOrder");
    }
    let external = order.external();
    let ps = order.payment.state.as_str().unwrap_or("");
    // A provider that paid everything back holds nothing of this order any more.
    let holds_money = external && ps != "refunded";
    let refund = [
        "paid",
        "captured",
        "partially_captured",
        "partially_refunded",
    ]
    .contains(&ps);
    let deliveries = order.deliveries();
    let deliveries_open = deliveries
        .as_ref()
        .is_none_or(|ds| ds.iter().all(|d| d.state == "open" || d.settled()));
    let idle = without_goods(o);
    let delivered = deliveries.as_ref().is_none_or(|ds| {
        ds.iter().enumerate().all(|(index, d)| {
            d.state == "delivered" || d.settled() || idle.get(index) == Some(&true)
        })
    });
    let payment_ready =
        ["paid", "captured"].contains(&ps) || settles_payment(o) || paid_back(o, ps) || waived(o);
    match (kind, target) {
        ("order", "cancelled")
            if !verified_kernel::cancellation_admissible(
                terminal,
                holds_money,
                refund,
                deliveries_open,
            ) =>
        {
            Some(if holds_money || refund {
                "refundFirst"
            } else {
                "returnFirst"
            })
        }
        ("order", target)
            if finishes(m, target)
                && !verified_kernel::completion_admissible(terminal, payment_ready, delivered) =>
        {
            Some(if !payment_ready {
                "paymentFirst"
            } else {
                "deliveryFirst"
            })
        }
        ("payment", _) if external => Some("providerConfirmation"),
        ("delivery", "shipped") if fulfillment_blocker(o).is_some() => Some("riskReview"),
        ("delivery", "shipped") if paid_at_register(o) => Some("takenAlong"),
        _ => None,
    }
}

/// Whether the buyer had paid everything before some or all of it went back.
fn paid_back(o: &Value, payment: &str) -> bool {
    let shown = shown(o);
    ["partially_refunded", "refunded"].contains(&payment) && shown.captured_minor >= shown.due_minor
}

/// Whether withdrawals waived all that was still to be paid.
fn waived(o: &Value) -> bool {
    let shown = shown(o);
    !returns(o).is_empty() && shown.captured_minor >= shown.due_minor
}

/// What the shop's own word can still record as paid back: money it took without a payment provider, and money the
/// channel of the order collected, because no receipt of that channel's refund reaches the shop.
pub fn refundable_minor(o: &Value) -> i64 {
    let payment = view::<WorkflowOrder>(o).payment;
    if !payment.externally_paid
        && !matches!(
            payment.provider.as_str(),
            Some("manual" | "simulated" | "cash") | None
        )
    {
        return 0;
    }
    let shown = shown(o);
    (shown.captured_minor - shown.refunded_minor).max(0)
}

/// What comes back to the shop or the buyer, also after the order is over: withdrawn goods and money.
fn coming_back(o: &Value) -> Vec<Value> {
    let goods = returns(o).into_iter().filter(|entry| !entry.received()).map(|entry| {
        json!({"id":format!("return_{}_received",entry.id),"kind":"return","from":entry.state,"state":"received","returnId":entry.id,"enabled":true,"reason":null})
    });
    let left = refundable_minor(o);
    let money = (left > 0).then(|| {
        let payment = view::<WorkflowOrder>(o).payment;
        json!({"id":"record_refund","kind":"payment","from":payment.state,"state":"refunded","amountMinor":left,"enabled":true,"reason":null})
    });
    goods.chain(money).collect()
}

/// Whether the member may change orders, as every step of the catalogue asks when it runs.
pub fn may_change(h: &RequestContext) -> bool {
    ["orders.write", "customers.pii"]
        .iter()
        .all(|right| permit(h, right).is_ok())
}

/// The states of the machine and the steps the member may run on the order now. A step with a `reason` is one the order
/// does not allow yet; a step the member has no right to is left out.
pub fn workflow(o: &Value, m: &OrderMachine, revision: i64, h: &RequestContext) -> Value {
    let may = may_change(h);
    let mut actions = if may { coming_back(o) } else { Vec::new() };
    let order: WorkflowOrder = view(o);
    let current = order.state.as_deref().unwrap_or("placed");
    if !may || m.states.iter().any(|s| s.id == current && s.terminal) {
        return json!({"revision":revision,"mainLocale":order.native_lifecycle.main_locale,"states":m.states,"actions":actions});
    }
    let permitted = |edge: &&MachineEdge| {
        edge.policy.as_ref().is_none_or(|policy| {
            let mut rights = policy.required_permissions.iter();
            rights.all(|right| permit(h, right).is_ok())
        })
    };
    for e in m
        .transitions
        .iter()
        .filter(|e| e.from == current)
        .filter(permitted)
    {
        let reason = guard(o, m, "order", &e.to)
            .or_else(|| veyndo_app_model::native_lifecycle::reason(e, o, |p| permit(h, p).is_ok()));
        actions.push(json!({"id":e.id,"kind":"order","from":e.from,"state":e.to,"label":e.label,"enabled":reason.is_none(),"reason":reason,"source":e.policy}));
    }
    if ["pending", "authorized"].contains(&order.payment.state.as_str().unwrap_or(""))
        && !order.external()
    {
        let reason = guard(o, m, "payment", "paid");
        actions.push(json!({"id":"mark_paid","kind":"payment","from":order.payment.state,"state":"paid","enabled":reason.is_none(),"reason":reason}));
    }
    if can_be_handed_over(o) {
        let reason = fulfillment_blocker(o).map(|_| "riskReview");
        actions.push(json!({"id":HAND_OVER,"kind":"delivery","from":"open","state":"delivered","enabled":reason.is_none(),"reason":reason}));
    }
    // Nothing of a sale that was paid at the register leaves by a carrier, whether it is goods, a loan or an access right.
    let along = paid_at_register(o);
    let deliveries = order.deliveries();
    if let Some(ds) = &deliveries {
        for (index, d) in ds.iter().enumerate() {
            let next = match d.state.as_str() {
                Some("open") if along && d.booking.is_null() => None,
                Some("open") => Some("shipped"),
                Some("shipped") => Some("delivered"),
                _ => None,
            };
            if let Some(next) = next {
                let reason = if !d.booking.is_null() {
                    Some("carrierBooking")
                } else {
                    guard(o, m, "delivery", next)
                };
                actions.push(json!({"id":format!("delivery_{index}_{next}"),"kind":"delivery","from":d.state,"state":next,"deliveryIndex":index,"enabled":reason.is_none(),"reason":reason}));
            }
        }
    }
    let splits = deliveries.as_ref().map(|ds| ds.iter().enumerate().map(|(index,d)| {
        let quantity = d.positions.as_ref().map(|ps| ps.iter().filter_map(|p| view::<Position>(p).quantity).sum::<u64>()).unwrap_or(0);
        json!({"deliveryIndex":index,"enabled":verified_kernel::delivery_split_admissible(d.state=="open",guard(o,m,"delivery","shipped").is_some(),quantity,1) && d.label.is_null() && d.booking.is_null() && ds.len()<30})
    }).collect::<Vec<_>>()).unwrap_or_default();
    json!({"revision":revision,"mainLocale":order.native_lifecycle.main_locale,"states":m.states,"actions":actions,"shipmentSplits":splits})
}

/// Whether an external payment provider holds the money of this order; manual and simulated payments do not.
pub fn external(o: &Value) -> bool {
    view::<WorkflowOrder>(o).external()
}

/// Whether completing the order captures its payment: the simulated provider authorizes at checkout and settles with the order.
pub fn settles_payment(o: &Value) -> bool {
    let payment = view::<WorkflowOrder>(o).payment;
    payment.provider == "simulated" && payment.state == "authorized"
}

/// The order facts its action catalogue and business guards read.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct WorkflowOrder {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    payment: WorkflowPayment,
    #[serde(deserialize_with = "lenient")]
    deliveries: Option<Vec<Value>>,
    #[serde(deserialize_with = "lenient")]
    native_lifecycle: Lifecycle,
}

impl WorkflowOrder {
    fn external(&self) -> bool {
        !matches!(
            self.payment.provider.as_str(),
            Some("manual" | "simulated") | None
        )
    }
    fn deliveries(&self) -> Option<Vec<WorkflowDelivery>> {
        self.deliveries
            .as_ref()
            .map(|ds| ds.iter().map(view).collect())
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct WorkflowPayment {
    state: Value,
    provider: Value,
    /// The channel the order came from collected the money. No payment attempt of this shop stands behind it.
    #[serde(deserialize_with = "lenient")]
    externally_paid: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Lifecycle {
    main_locale: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct WorkflowDelivery {
    state: Value,
    booking: Value,
    label: Value,
    #[serde(deserialize_with = "lenient")]
    positions: Option<Vec<Value>>,
}

impl WorkflowDelivery {
    /// Whether its goods stay in the shop or are back.
    fn settled(&self) -> bool {
        self.state.as_str().is_some_and(settled_parcel)
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Position {
    #[serde(deserialize_with = "lenient")]
    quantity: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::{admitted_edge, external, finishes, guard, open_way, settles_payment, workflow};
    use crate::domain::order_machine::{MachineState, default_machine};
    use serde_json::{Value, json};
    use veyndo_core::RequestContext;

    fn order(state: &str, provider: &str, payment: &str, delivery: &str) -> Value {
        json!({"state":state,"payment":{"provider":provider,"state":payment},
            "deliveries":[{"state":delivery,"positions":[{"quantity":2}]}]})
    }

    #[test]
    fn the_way_to_the_end_follows_the_steps_of_the_lifecycle() {
        let mut m = default_machine();
        let steps = |m: &crate::domain::order_machine::OrderMachine, from: &str| {
            open_way(m, from, "completed")
                .map(|way| way.iter().map(|edge| edge.id.clone()).collect::<Vec<_>>())
        };
        assert_eq!(steps(&m, "placed").unwrap(), ["start", "complete"]);
        assert_eq!(steps(&m, "in_progress").unwrap(), ["complete"]);
        assert_eq!(steps(&m, "cancelled"), None);
        m.transitions.retain(|edge| edge.id != "complete");
        assert_eq!(steps(&m, "placed"), None);
    }

    #[test]
    fn only_another_provider_holds_the_money() {
        assert!(external(&json!({"payment":{"provider":"paypal"}})));
        for provider in [json!("manual"), json!("simulated"), Value::Null] {
            assert!(!external(&json!({"payment":{"provider":provider}})));
        }
    }

    #[test]
    fn only_an_authorized_simulated_payment_settles_with_the_order() {
        for (provider, state, settles) in [
            ("simulated", "authorized", true),
            ("simulated", "paid", false),
            ("manual", "authorized", false),
            ("stripe", "authorized", false),
        ] {
            let o = order("packed", provider, state, "delivered");
            assert_eq!(settles_payment(&o), settles, "{provider} {state}");
        }
    }

    #[test]
    fn a_risk_hold_stops_shipping_until_the_payment_is_approved() {
        let m = default_machine();
        let mut o = order("placed", "stripe", "captured", "open");
        assert_eq!(guard(&o, &m, "delivery", "shipped"), None);
        o["payment"]["risk"] = json!({"status":"decided","decision":"review","hold":true});
        assert_eq!(guard(&o, &m, "delivery", "shipped"), Some("riskReview"));
        assert!(
            crate::domain::order_transitions::delivery(&mut o.clone(), &json!({}), "shipped")
                .is_err()
        );
        o["payment"]["risk"]["hold"] = json!(false);
        assert_eq!(guard(&o, &m, "delivery", "shipped"), None);
    }

    #[test]
    fn a_register_sale_is_handed_over_and_shipped_only_when_it_was_sold_on_account() {
        let (m, owner) = (default_machine(), member("orders.write customers.pii"));
        let steps = |sale: &Value| {
            let flow = workflow(sale, &m, 1, &owner);
            let open = |id: &str| action(&flow, id).map(|step| step["enabled"] == json!(true));
            let split = flow["shipmentSplits"][0]["enabled"] == json!(true);
            (open("hand_over"), open("delivery_0_shipped"), split)
        };
        let sale = |provider: &str, payment: &str, parcel: &str| {
            let mut o = order("placed", provider, payment, parcel);
            o["deliveries"][0]["positions"] = json!([{"id":"mug","quantity":3}]);
            o["pos"] = json!({"cashierId":"c"});
            o
        };
        assert_eq!(
            steps(&sale("cash", "paid", "open")),
            (Some(true), None, false)
        );
        assert_eq!(
            steps(&sale("cards", "captured", "open")),
            (Some(true), None, false)
        );
        assert_eq!(
            steps(&sale("cash", "paid", "delivered")),
            (None, None, false)
        );
        // Nobody knows whether the goods of a sale on account left with the buyer.
        assert_eq!(
            steps(&sale("manual", "pending", "open")),
            (None, Some(true), true)
        );
        assert_eq!(
            steps(&sale("manual", "paid", "open")),
            (Some(true), Some(true), true)
        );
        let mut web = sale("manual", "paid", "open");
        web["pos"] = Value::Null;
        assert_eq!(steps(&web), (None, Some(true), true));
        // A parcel that only lists an access right waits for nobody, and nothing of it is shipped either.
        let mut pass = sale("cash", "paid", "open");
        pass["cart"] = json!({"lineItems":[{"id":"mug","quantity":3}]});
        pass["obligations"] = json!([{"subject":{"id":"mug"},"fulfilment":{"kind":"entitlement"}}]);
        assert_eq!(steps(&pass), (None, None, false));
        let mut held = sale("cards", "captured", "open");
        held["payment"]["risk"] = json!({"hold":true});
        assert_eq!(steps(&held), (Some(false), None, false));
        assert_eq!(
            guard(&sale("cash", "paid", "open"), &m, "delivery", "shipped"),
            Some("takenAlong")
        );
    }

    #[test]
    fn business_guards_name_what_has_to_happen_first() {
        let m = default_machine();
        assert_eq!(
            guard(
                &order("completed", "manual", "paid", "delivered"),
                &m,
                "order",
                "cancelled"
            ),
            Some("terminalOrder")
        );
        assert_eq!(
            guard(
                &order("expired", "manual", "pending", "open"),
                &m,
                "payment",
                "paid"
            ),
            Some("terminalOrder")
        );
        assert_eq!(
            guard(
                &order("placed", "manual", "pending", "open"),
                &m,
                "order",
                "cancelled"
            ),
            None
        );
        assert_eq!(
            guard(
                &order("placed", "manual", "paid", "open"),
                &m,
                "order",
                "cancelled"
            ),
            Some("refundFirst")
        );
        assert_eq!(
            guard(
                &order("placed", "paypal", "pending", "open"),
                &m,
                "order",
                "cancelled"
            ),
            Some("refundFirst")
        );
        assert_eq!(
            guard(
                &order("placed", "manual", "pending", "shipped"),
                &m,
                "order",
                "cancelled"
            ),
            Some("returnFirst")
        );
        assert_eq!(
            guard(
                &order("in_progress", "manual", "pending", "delivered"),
                &m,
                "order",
                "completed"
            ),
            Some("paymentFirst")
        );
        assert_eq!(
            guard(
                &order("in_progress", "manual", "paid", "shipped"),
                &m,
                "order",
                "completed"
            ),
            Some("deliveryFirst")
        );
        assert_eq!(
            guard(
                &order("in_progress", "manual", "paid", "delivered"),
                &m,
                "order",
                "completed"
            ),
            None
        );
        assert_eq!(
            guard(
                &order("in_progress", "simulated", "authorized", "delivered"),
                &m,
                "order",
                "completed"
            ),
            None
        );
        assert_eq!(
            guard(
                &order("placed", "paypal", "pending", "open"),
                &m,
                "payment",
                "paid"
            ),
            Some("providerConfirmation")
        );
        assert_eq!(
            guard(
                &order("placed", "manual", "pending", "open"),
                &m,
                "payment",
                "paid"
            ),
            None
        );
        assert_eq!(
            guard(
                &order("placed", "manual", "pending", "open"),
                &m,
                "delivery",
                "shipped"
            ),
            None
        );
    }

    #[test]
    fn every_final_state_but_cancelled_needs_what_completion_needs() {
        let mut m = default_machine();
        m.states.push(MachineState {
            id: "archived".into(),
            label: m.states[0].label.clone(),
            terminal: true,
        });
        for (state, expected) in [
            ("completed", true),
            ("archived", true),
            ("cancelled", false),
            ("in_progress", false),
            ("unlisted", false),
        ] {
            assert_eq!(finishes(&m, state), expected, "{state}");
        }
        for (payment, delivery, refused) in [
            ("pending", "delivered", Some("paymentFirst")),
            ("paid", "shipped", Some("deliveryFirst")),
            ("paid", "delivered", None),
        ] {
            let o = order("in_progress", "manual", payment, delivery);
            assert_eq!(guard(&o, &m, "order", "archived"), refused);
        }
        let open = order("placed", "manual", "pending", "open");
        assert_eq!(guard(&open, &m, "order", "in_progress"), None);
    }

    fn member(rights: &str) -> RequestContext {
        let mut h = RequestContext::new();
        h.insert("x-rac-role", "member".parse().unwrap());
        let rights = json!(rights.split(' ').collect::<Vec<_>>()).to_string();
        h.insert("x-rac-permissions", rights.parse().unwrap());
        h
    }

    fn action<'a>(w: &'a Value, id: &str) -> Option<&'a Value> {
        w["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == id)
    }

    #[test]
    fn the_catalogue_lists_enabled_and_blocked_actions_of_an_open_order() {
        let m = default_machine();
        let h = member("orders.write customers.pii");
        let w = workflow(&order("placed", "manual", "pending", "open"), &m, 7, &h);
        assert_eq!(w["revision"], 7);
        assert_eq!(w["states"].as_array().unwrap().len(), m.states.len());
        assert_eq!(action(&w, "mark_paid").unwrap()["enabled"], true);
        let ship = action(&w, "delivery_0_shipped").unwrap();
        assert_eq!(
            (ship["enabled"].clone(), ship["deliveryIndex"].clone()),
            (json!(true), json!(0))
        );
        assert!(
            w["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["kind"] == "order" && a["from"] == "placed")
        );
        assert_eq!(
            w["shipmentSplits"],
            json!([{"deliveryIndex":0,"enabled":true}])
        );

        let provider = workflow(&order("placed", "paypal", "pending", "open"), &m, 1, &h);
        assert!(action(&provider, "mark_paid").is_none());
        let mut booked = order("placed", "manual", "paid", "shipped");
        booked["deliveries"][0]["booking"] = json!({"carrier":"dhl"});
        let w = workflow(&booked, &m, 1, &h);
        assert!(action(&w, "mark_paid").is_none());
        let deliver = action(&w, "delivery_0_delivered").unwrap();
        assert_eq!(
            (deliver["enabled"].clone(), deliver["reason"].clone()),
            (json!(false), json!("carrierBooking"))
        );
        assert_eq!(w["shipmentSplits"][0]["enabled"], false);
    }

    #[test]
    fn only_listed_edges_into_listed_states_leave_a_nonterminal_state() {
        let mut m = default_machine();
        assert_eq!(
            admitted_edge(&m, "placed", "in_progress", None).map(|e| e.id.as_str()),
            Some("start")
        );
        assert!(admitted_edge(&m, "placed", "in_progress", Some("complete")).is_none());
        assert!(admitted_edge(&m, "placed", "completed", None).is_none());
        // A stored snapshot that bypassed validation still cannot leave a terminal state
        // or move an order into a state its machine does not list.
        m.transitions[0].from = "completed".into();
        assert!(admitted_edge(&m, "completed", "in_progress", None).is_none());
        m.transitions[1].to = "unlisted".into();
        assert!(admitted_edge(&m, "in_progress", "unlisted", None).is_none());
        m.transitions[2].from = "expired".into();
        assert!(admitted_edge(&m, "expired", "cancelled", None).is_none());
    }

    #[test]
    fn a_step_without_its_right_is_left_out() {
        let mut m = default_machine();
        let placed = order("placed", "manual", "pending", "open");
        let every = workflow(&placed, &m, 1, &member("orders.write customers.pii"));
        assert!(action(&every, "start").is_some() && action(&every, "mark_paid").is_some());
        for rights in ["orders.read customers.pii", "orders.write"] {
            let w = workflow(&placed, &m, 1, &member(rights));
            assert_eq!(w["actions"], json!([]), "{rights}");
            assert!(w.get("shipmentSplits").is_none());
            assert_eq!(w["states"], every["states"]);
        }
        // An app asks for a right of its own before a member may take its step.
        let edge = m.transitions.iter_mut().find(|e| e.id == "start").unwrap();
        edge.policy = Some(
            serde_json::from_value(json!({"app":"review","version":"1.0.0","digest":"d",
                "requiredPermissions":["payments.manage"],"guards":[]}))
            .unwrap(),
        );
        let without = workflow(&placed, &m, 1, &member("orders.write customers.pii"));
        assert!(action(&without, "start").is_none() && action(&without, "mark_paid").is_some());
        let with = member("orders.write customers.pii payments.manage");
        assert!(action(&workflow(&placed, &m, 1, &with), "start").is_some());
    }

    #[test]
    fn what_was_paid_back_no_longer_holds_up_the_end_of_the_order() {
        let m = default_machine();
        let paid = |payment: Value, parcel: &str| json!({"state":"in_progress","money":{"minor":1000},"payment":payment,"deliveries":[{"state":parcel}]});
        let refunded = json!({"provider":"cards","state":"refunded","capturedMinor":1000,"refundedMinor":1000});
        let part = json!({"provider":"cards","state":"partially_refunded","capturedMinor":1000,"refundedMinor":300});
        for (payment, parcel, target, refused) in [
            (&refunded, "open", "cancelled", None),
            (&refunded, "withdrawn", "cancelled", None),
            (&refunded, "returned", "cancelled", None),
            (&refunded, "shipped", "cancelled", Some("returnFirst")),
            (&part, "open", "cancelled", Some("refundFirst")),
            (&part, "delivered", "completed", None),
            (&part, "returned", "completed", None),
            (&part, "open", "completed", Some("deliveryFirst")),
        ] {
            let o = paid(payment.clone(), parcel);
            assert_eq!(guard(&o, &m, "order", target), refused, "{o} {target}");
        }
        // A part payment that went back does not make an order paid.
        let short = json!({"provider":"cards","state":"partially_refunded","capturedMinor":600,"refundedMinor":100});
        assert_eq!(
            guard(&paid(short.clone(), "delivered"), &m, "order", "completed"),
            Some("paymentFirst")
        );
        let mut waived = paid(short, "delivered");
        waived["returns"] = json!([{"id":"w","state":"received","creditMinor":400}]);
        assert_eq!(guard(&waived, &m, "order", "completed"), None);
    }

    #[test]
    fn an_order_whose_parcel_lists_no_goods_needs_no_delivery() {
        let m = default_machine();
        let mut o = json!({"state":"in_progress","money":{"minor":1000},"payment":{"provider":"manual","state":"paid"},
            "cart":{"lineItems":[{"id":"a","referencedId":"course","quantity":1}]},
            "obligations":[{"subject":{"id":"ent-course"},"fulfilment":{"kind":"entitlement"}}],
            "deliveries":[{"state":"open","positions":[{"id":"course","quantity":1}]}]});
        assert_eq!(guard(&o, &m, "order", "completed"), None);
        o["obligations"][0] = json!({"subject":{"id":"course"},"fulfilment":{"kind":"shipment"}});
        assert_eq!(guard(&o, &m, "order", "completed"), Some("deliveryFirst"));
    }

    #[test]
    fn goods_and_money_come_back_after_the_order_is_over_too() {
        let m = default_machine();
        let mut o = order("completed", "manual", "paid", "delivered");
        o["money"] = json!({"minor":1000});
        o["payment"]["refundedMinor"] = json!(250);
        o["returns"] = json!([{"id":"w1","state":"received"},{"id":"w2","state":"expected"}]);
        let w = workflow(&o, &m, 1, &member("orders.write customers.pii"));
        assert_eq!(w["actions"].as_array().unwrap().len(), 2);
        assert_eq!(action(&w, "return_w2_received").unwrap()["returnId"], "w2");
        assert_eq!(action(&w, "record_refund").unwrap()["amountMinor"], 750);
        // Only its provider pays back what a provider took.
        o["payment"]["provider"] = json!("cards");
        let w = workflow(&o, &m, 1, &member("orders.write customers.pii"));
        assert!(action(&w, "record_refund").is_none());
    }

    #[test]
    fn a_finished_order_offers_no_actions() {
        let w = workflow(
            &order("cancelled", "manual", "pending", "open"),
            &default_machine(),
            3,
            &member("orders.write customers.pii"),
        );
        assert_eq!(w["actions"], json!([]));
        assert!(w.get("shipmentSplits").is_none());
    }
}
