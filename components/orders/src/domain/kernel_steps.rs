//! The named kernel obligations of an order: the steps of a delivery, access grant, booking, rental or metered usage, and the blueprint they form.
use super::obligations::FulfilmentKind;
use serde_json::json;
use std::collections::BTreeMap;
use veyndo_kernel::algebra::AlgebraicBlueprint;
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};

/// Steps every order has once. The retail blueprint in `profiles/dtc-retail` uses the same types.
pub const RESERVE_STOCK: &str = "veyndo:allocation:reserve";
pub const BOOK_RECEIVABLE: &str = "veyndo:ledger:receivable";
pub const CAPTURE_PAYMENT: &str = "veyndo:effect:psp.capture";
pub const SHIP_PARCEL: &str = "veyndo:obligation:shipment";
pub const CONFIRM_DELIVERY: &str = "veyndo:attest:delivery";

pub const GRANT_ACCESS: &str = "veyndo:access:grant";
pub const RESERVE_CAPACITY: &str = "veyndo:capacity:reserve";
pub const PROVIDE_CAPACITY: &str = "veyndo:capacity:provide";
pub const RESERVE_RENTAL: &str = "veyndo:rental:reserve";
pub const HOLD_DEPOSIT: &str = "veyndo:rental:deposit.hold";
pub const HAND_OVER_RENTAL: &str = "veyndo:rental:handover";
pub const RETURN_RENTAL: &str = "veyndo:rental:return";
/// The facts that a rented thing left and that it is back. A composed model has one obligation for the whole rental, so
/// only they tell where the thing is.
pub const RENTAL_HANDED_OVER: &str = "rental.handed_over";
pub const RENTAL_RETURNED: &str = "rental.returned";
pub const RENTAL_DAMAGED: &str = "rental.damage_claimed";
/// The access right of a line started.
pub const ACCESS_GRANTED: &str = "access.granted";
pub const SETTLE_DEPOSIT: &str = "veyndo:rental:deposit.settle";
pub const METER_USAGE: &str = "veyndo:usage:meter";
pub const BILL_USAGE: &str = "veyndo:usage:bill";
/// The fact that a period of metered use was billed.
pub const USAGE_BILLED: &str = "usage.period_billed";
/// The facts that a bill of metered use was paid, and that money for it went back.
pub const USAGE_PAID: &str = "usage.paid";
pub const USAGE_REFUNDED: &str = "usage.refunded";
pub const PERFORM_SERVICE: &str = "veyndo:service:perform";
pub const ACCEPT_SERVICE: &str = "veyndo:service:accept";
pub const SPLIT_SETTLEMENT: &str = "veyndo:settlement:split";
pub const PAY_OUT_SHARES: &str = "veyndo:settlement:payout";
pub const ACCEPT_QUOTE: &str = "veyndo:quote:accept";
/// Goods coming back. No order starts with it: the first fact about a return adds the pair to its agreement.
pub const RECEIVE_RETURN: &str = "veyndo:return:receive";
pub const REFUND_RETURN: &str = "veyndo:return:refund";
pub const FULFIL_EXTENSION: &str = "veyndo:extension:fulfil";

/// Evidence on the first step of a line that names the record behind it, such as a rental.
pub const LINE_CLAIMED: &str = "line.claimed";
/// The second part of the types that money, external effects and held stock settle, never a word.
const RECORDED_FAMILIES: [&str; 3] = ["ledger", "effect", "allocation"];

const MERCHANT: &str = "merchant";
const BUYER: &str = "buyer";
/// Prefix of the one obligation per line that a published composition binds.
const COMMITMENT: &str = "veyndo:commitment:";

/// One step of a line: key suffix, obligation type and the party that owes it.
type Step = (&'static str, &'static str, &'static str);

/// What a line of an order promises. Deliveries of one order share their steps, every other line has its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineKind {
    Access,
    Capacity,
    Delivery,
    Extension,
    Quote,
    Rental,
    Return,
    Service,
    Settlement,
    Usage,
}

impl LineKind {
    const ALL: [Self; 10] = [
        Self::Access,
        Self::Capacity,
        Self::Delivery,
        Self::Extension,
        Self::Quote,
        Self::Rental,
        Self::Return,
        Self::Service,
        Self::Settlement,
        Self::Usage,
    ];

    /// The kind behind a declared commitment code; an unknown code is an extension's own promise.
    pub fn of_commitment(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.commitment() == code)
            .unwrap_or(Self::Extension)
    }

    /// The kind of an order line by how it is fulfilled.
    pub fn of_fulfilment(fulfilment: &FulfilmentKind) -> Self {
        match fulfilment {
            FulfilmentKind::Shipment => Self::Delivery,
            FulfilmentKind::Entitlement => Self::Access,
            FulfilmentKind::CapacityReservation => Self::Capacity,
            FulfilmentKind::RentalHandover => Self::Rental,
            FulfilmentKind::MeteredSettlement => Self::Usage,
            FulfilmentKind::Extension { code } => Self::of_commitment(code),
        }
    }

    /// The kind of line an obligation belongs to, whether it is a named step or the one obligation of a composed line.
    pub fn of_obligation(type_uri: &str) -> Option<Self> {
        match type_uri.strip_prefix(COMMITMENT) {
            Some(code) => Some(Self::of_commitment(code)),
            None => Self::of_step(type_uri),
        }
    }

    /// The kind whose chain contains an obligation type.
    pub fn of_step(type_uri: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.steps().iter().any(|step| step.1 == type_uri))
    }

    pub fn commitment(self) -> &'static str {
        match self {
            Self::Access => "grant_access",
            Self::Capacity => "reserve_window",
            Self::Delivery => "deliver",
            Self::Extension => "extension",
            Self::Quote => "quote_agreement",
            Self::Rental => "loan_and_return",
            Self::Return => "take_back",
            Self::Service => "provide_service",
            Self::Settlement => "split_settlement",
            Self::Usage => "meter_usage",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Access => "access",
            Self::Capacity => "capacity",
            Self::Delivery => "delivery",
            Self::Extension => "extension",
            Self::Quote => "quote",
            Self::Rental => "rental",
            Self::Return => "return",
            Self::Service => "service",
            Self::Settlement => "settlement",
            Self::Usage => "usage",
        }
    }

    fn steps(self) -> &'static [Step] {
        match self {
            Self::Access => &[("grant", GRANT_ACCESS, MERCHANT)],
            Self::Capacity => &[
                ("reserve", RESERVE_CAPACITY, MERCHANT),
                ("provide", PROVIDE_CAPACITY, MERCHANT),
            ],
            Self::Delivery => &[
                ("allocate_stock", RESERVE_STOCK, MERCHANT),
                ("ship_parcel", SHIP_PARCEL, MERCHANT),
                ("attest_delivery", CONFIRM_DELIVERY, MERCHANT),
            ],
            Self::Extension => &[("fulfil", FULFIL_EXTENSION, MERCHANT)],
            Self::Quote => &[("accept", ACCEPT_QUOTE, BUYER)],
            Self::Rental => &[
                ("reserve", RESERVE_RENTAL, MERCHANT),
                ("hold_deposit", HOLD_DEPOSIT, BUYER),
                ("hand_over", HAND_OVER_RENTAL, MERCHANT),
                ("return", RETURN_RENTAL, BUYER),
                ("settle_deposit", SETTLE_DEPOSIT, MERCHANT),
            ],
            Self::Return => &[
                ("receive", RECEIVE_RETURN, BUYER),
                ("refund", REFUND_RETURN, MERCHANT),
            ],
            Self::Service => &[
                ("perform", PERFORM_SERVICE, MERCHANT),
                ("accept", ACCEPT_SERVICE, BUYER),
            ],
            Self::Settlement => &[
                ("split", SPLIT_SETTLEMENT, MERCHANT),
                ("pay_out", PAY_OUT_SHARES, MERCHANT),
            ],
            Self::Usage => &[
                ("meter", METER_USAGE, MERCHANT),
                ("bill", BILL_USAGE, MERCHANT),
            ],
        }
    }

    /// The obligation a record of this kind claims first.
    pub fn opening_step(self) -> &'static str {
        self.steps()[0].1
    }

    /// The step that completes a line. A composed offer binds one obligation per line; this step settles it.
    pub fn closing_step(self) -> &'static str {
        self.steps()[self.steps().len() - 1].1
    }

    /// The type of the single obligation a composed offer binds for a line of this kind.
    pub fn composed_type(self) -> String {
        format!("{COMMITMENT}{}", self.commitment())
    }

    /// The name of the `index`-th line of this kind, such as `rental_1`.
    pub fn line_name(self, index: usize) -> String {
        format!("{}_{index}", self.name())
    }

    /// The number of a line of this kind, such as 2 for `return_2`.
    pub fn place(self, line: &str) -> usize {
        line.strip_prefix(self.name())
            .and_then(|rest| rest.strip_prefix('_')?.parse().ok())
            .unwrap_or(usize::MAX)
    }

    /// The obligations of the `index`-th line of this kind, each waiting for the one before it.
    pub fn line(self, index: usize) -> (Vec<ObligationNode>, Vec<ObligationEdge>) {
        let line = self.line_name(index);
        let nodes: Vec<ObligationNode> = self
            .steps()
            .iter()
            .map(|(suffix, type_uri, debtor)| {
                step(&format!("{line}_{suffix}"), type_uri, debtor, &line)
            })
            .collect();
        let edges = chain(nodes.iter().map(|n| n.node_key.as_str()));
        (nodes, edges)
    }

    /// The first index of this kind that no obligation of the agreement uses yet.
    pub fn next_index<'a>(self, nodes: impl IntoIterator<Item = &'a ObligationNode>) -> usize {
        let prefix = format!("{}_", self.name());
        nodes
            .into_iter()
            .filter_map(|n| line_of(n)?.strip_prefix(&prefix)?.parse::<usize>().ok())
            .max()
            .unwrap_or(0)
            + 1
    }
}

const STARTED: &str = ":hand_over";

/// Whether an obligation is the start of a lent line, by its name.
pub fn is_start_of_loan(name: &str) -> bool {
    name.ends_with(STARTED)
}

/// The step that says a lent line has started. A composed offer binds one obligation for the whole loan, which is done when
/// the loan is closed; a part that waits for its start waits for this one.
pub fn start_of_loan(line: &str) -> ObligationNode {
    let mut start = step(
        &format!("{line}{STARTED}"),
        HAND_OVER_RENTAL,
        MERCHANT,
        line,
    );
    start.state = ObligationState::Ready;
    start
}

/// The deliveries of an agreement a parcel is about: the one its goods share (`None`), or every line of a composed
/// offer that promises one, by its key. Empty when nothing is delivered.
pub fn delivery_lines(obligations: &[(String, ObligationNode)]) -> Vec<Option<&str>> {
    let shared = obligations
        .iter()
        .any(|(_, node)| matches!(node.type_uri.as_str(), SHIP_PARCEL | CONFIRM_DELIVERY));
    if shared {
        return vec![None];
    }
    let composed = LineKind::Delivery.composed_type();
    obligations
        .iter()
        .filter(|(_, node)| node.type_uri == composed)
        .map(|(_, node)| Some(node.node_key.as_str()))
        .collect()
}

/// Whether the word of the merchant settles a step: no payment, parcel, return, access right, booking or rental of the
/// shop does. A type of an extension or of the shop's own model counts unless it declares money, an effect or stock.
pub fn settled_by_word(type_uri: &str) -> bool {
    let kind = LineKind::of_step(type_uri).or_else(|| {
        LineKind::ALL
            .into_iter()
            .find(|kind| kind.composed_type() == type_uri)
    });
    match kind {
        Some(LineKind::Access | LineKind::Delivery | LineKind::Rental | LineKind::Return) => false,
        Some(_) => !matches!(type_uri, RESERVE_CAPACITY | SPLIT_SETTLEMENT),
        None => type_uri
            .split(':')
            .nth(1)
            .is_some_and(|family| !RECORDED_FAMILIES.contains(&family)),
    }
}

/// The line a named obligation belongs to, such as `rental_1`.
pub fn line_of(node: &ObligationNode) -> Option<&str> {
    node.payload.get("line")?.as_str()
}

fn step(key: &str, type_uri: &str, debtor: &str, line: &str) -> ObligationNode {
    ObligationNode {
        node_key: key.into(),
        debtor_party: debtor.into(),
        creditor_party: if debtor == MERCHANT { BUYER } else { MERCHANT }.into(),
        type_uri: type_uri.into(),
        payload: json!({ "line": line }),
        state: ObligationState::Pending,
        trigger_kind: "manual".into(),
    }
}

fn chain<'a>(keys: impl Iterator<Item = &'a str>) -> Vec<ObligationEdge> {
    let keys: Vec<&str> = keys.collect();
    keys.windows(2)
        .map(|pair| ObligationEdge {
            from_node: pair[0].into(),
            to_node: pair[1].into(),
            edge_kind: "precondition".into(),
        })
        .collect()
}

/// The obligations of an order with the given lines, as a blueprint that depends on nothing but their number and kind.
///
/// The version names that shape after a `+`, so equal orders share one published lock and another shape
/// never meets an existing lock id with a different digest. Goods wait for the payment; access, bookings,
/// rentals and usage do not.
pub fn order_blueprint(
    model_id: &str,
    version: &str,
    required_capabilities: Vec<String>,
    lines: &[LineKind],
) -> AlgebraicBlueprint {
    let mut counts: BTreeMap<LineKind, usize> = BTreeMap::new();
    for line in lines {
        *counts.entry(*line).or_default() += 1;
    }
    let order = |key: &str, type_uri: &str, debtor: &str| step(key, type_uri, debtor, "order");
    let mut obligations = vec![
        order("book_receivable", BOOK_RECEIVABLE, BUYER),
        order("capture_payment", CAPTURE_PAYMENT, MERCHANT),
    ];
    let mut path = vec!["book_receivable", "capture_payment"];
    let mut edges = Vec::new();
    let mut shape = Vec::new();
    for (kind, count) in counts {
        if kind == LineKind::Delivery {
            shape.push(kind.name().to_string());
            for (key, type_uri, debtor) in kind.steps() {
                obligations.push(order(key, type_uri, debtor));
            }
            path.insert(0, "allocate_stock");
            path.extend(["ship_parcel", "attest_delivery"]);
            continue;
        }
        shape.push(format!("{}.{count}", kind.name()));
        for index in 1..=count {
            let (nodes, steps) = kind.line(index);
            obligations.extend(nodes);
            edges.extend(steps);
        }
    }
    edges.extend(chain(path.iter().copied()));
    let exports = vec![path[path.len() - 1].to_string()];
    AlgebraicBlueprint {
        model_id: model_id.into(),
        version: format!("{version}+named.1.{}", shape.join(".")),
        required_capabilities,
        pinned_ports: BTreeMap::new(),
        parameters: BTreeMap::new(),
        values: BTreeMap::new(),
        obligations,
        edges,
        submodels: Vec::new(),
        cross_edges: Vec::new(),
        exports,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_kernel::obligation_dag::ObligationDag;

    fn keys(blueprint: &AlgebraicBlueprint) -> Vec<&str> {
        blueprint
            .obligations
            .iter()
            .map(|n| n.node_key.as_str())
            .collect()
    }

    #[test]
    fn an_order_has_one_delivery_and_named_steps_for_each_other_line() {
        use LineKind::{Access, Delivery, Rental, Usage};
        let lines = [Rental, Delivery, Access, Delivery, Usage, Rental];
        let blueprint = order_blueprint("offer-lines", "1.0.0", Vec::new(), &lines);
        assert_eq!(
            blueprint.version,
            "1.0.0+named.1.access.1.delivery.rental.2.usage.1"
        );
        assert_eq!(
            keys(&blueprint),
            [
                "book_receivable",
                "capture_payment",
                "access_1_grant",
                "allocate_stock",
                "ship_parcel",
                "attest_delivery",
                "rental_1_reserve",
                "rental_1_hold_deposit",
                "rental_1_hand_over",
                "rental_1_return",
                "rental_1_settle_deposit",
                "rental_2_reserve",
                "rental_2_hold_deposit",
                "rental_2_hand_over",
                "rental_2_return",
                "rental_2_settle_deposit",
                "usage_1_meter",
                "usage_1_bill",
            ]
        );
        let dag = ObligationDag::new(blueprint.obligations.clone(), blueprint.edges.clone());
        assert!(dag.validate_acyclic().is_ok());
        // Goods wait for the payment, the rental does not.
        let before = |to: &str| -> Vec<&str> {
            blueprint
                .edges
                .iter()
                .filter(|e| e.to_node == to)
                .map(|e| e.from_node.as_str())
                .collect()
        };
        assert_eq!(before("ship_parcel"), ["capture_payment"]);
        assert_eq!(before("book_receivable"), ["allocate_stock"]);
        assert!(before("rental_1_reserve").is_empty());
        assert_eq!(before("rental_2_return"), ["rental_2_hand_over"]);
        // The order of the lines changes neither the version nor the obligations.
        let mut reversed = lines;
        reversed.reverse();
        assert_eq!(
            blueprint,
            order_blueprint("offer-lines", "1.0.0", Vec::new(), &reversed)
        );
    }

    #[test]
    fn a_parcel_is_about_the_shared_delivery_or_every_composed_one() {
        let named = |nodes: Vec<ObligationNode>| -> Vec<(String, ObligationNode)> {
            nodes.into_iter().map(|n| (n.node_key.clone(), n)).collect()
        };
        let lines = [LineKind::Delivery, LineKind::Delivery, LineKind::Rental];
        let order = named(order_blueprint("m", "1", Vec::new(), &lines).obligations);
        assert_eq!(delivery_lines(&order), [None]);
        let composed = LineKind::Delivery.composed_type();
        let offer = named(vec![
            step("first", &composed, MERCHANT, "first"),
            step(
                "course",
                &LineKind::Access.composed_type(),
                MERCHANT,
                "course",
            ),
            step("second", &composed, MERCHANT, "second"),
        ]);
        assert_eq!(delivery_lines(&offer), [Some("first"), Some("second")]);
        let (access, _) = LineKind::Access.line(1);
        assert!(delivery_lines(&named(access)).is_empty());
    }

    #[test]
    fn only_steps_without_a_record_of_their_own_are_settled_by_word() {
        for step in [
            PROVIDE_CAPACITY,
            PERFORM_SERVICE,
            ACCEPT_SERVICE,
            ACCEPT_QUOTE,
            METER_USAGE,
            BILL_USAGE,
            PAY_OUT_SHARES,
            FULFIL_EXTENSION,
            "veyndo:commitment:reserve_window",
            "acme:calibration:run",
        ] {
            assert!(settled_by_word(step), "{step}");
        }
        for step in [
            RESERVE_STOCK,
            BOOK_RECEIVABLE,
            CAPTURE_PAYMENT,
            SHIP_PARCEL,
            CONFIRM_DELIVERY,
            GRANT_ACCESS,
            RESERVE_CAPACITY,
            HAND_OVER_RENTAL,
            RETURN_RENTAL,
            SETTLE_DEPOSIT,
            SPLIT_SETTLEMENT,
            RECEIVE_RETURN,
            REFUND_RETURN,
            "veyndo:commitment:deliver",
            "veyndo:commitment:loan_and_return",
            "acme:effect:charge",
            "unnamed",
        ] {
            assert!(!settled_by_word(step), "{step}");
        }
    }

    #[test]
    fn every_step_leads_back_to_its_kind_and_new_lines_take_a_free_index() {
        for kind in LineKind::ALL {
            assert_eq!(LineKind::of_commitment(kind.commitment()), kind);
            for step in kind.steps() {
                assert_eq!(LineKind::of_step(step.1), Some(kind));
            }
        }
        assert_eq!(
            LineKind::of_commitment("calibrate_sensor"),
            LineKind::Extension
        );
        assert_eq!(LineKind::of_step("veyndo:agreement:obligation"), None);
        assert_eq!(LineKind::Rental.next_index([]), 1);
        let (rental, _) = LineKind::Rental.line(2);
        let (access, _) = LineKind::Access.line(7);
        let nodes: Vec<_> = rental.iter().chain(&access).collect();
        assert_eq!(LineKind::Rental.next_index(nodes.iter().copied()), 3);
        assert_eq!(LineKind::Access.next_index(nodes.iter().copied()), 8);
        assert_eq!(LineKind::Return.next_index(nodes), 1);
    }
}
