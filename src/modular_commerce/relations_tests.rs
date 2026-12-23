//! The judgement over the relations of a composition: every refusal with its code, what passes, and the edges a published model gets.
use super::{
    Implied, Judgement, KernelModel, Line, PARTS, Part, Parts, RELATIONS, admit_definition, edges,
    judge, moments, sold_as, steps, taken,
};
use proptest::prelude::{Strategy, prop, prop_assert, prop_assert_eq, proptest};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::Result;
use veyndo_host::composition::{ModelDefinition, ParameterSpec};
use veyndo_host::model_relations::{
    ModelRelation, OpenParts, RelationGraph, RelationKind, TemporalAnchor,
};
use veyndo_kernel::binding::ModelLock;
use veyndo_kernel::obligation_dag::ObligationState;
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode};
use veyndo_orders::domain::kernel_steps::{HAND_OVER_RENTAL, LineKind};

fn relations(stated: Value) -> Vec<ModelRelation> {
    serde_json::from_value(stated).unwrap()
}

fn state(definition: &mut ModelDefinition, relations: &[ModelRelation]) -> Result<Judgement> {
    super::state(definition, relations, &BTreeSet::new())
}

fn definition() -> ModelDefinition {
    ModelDefinition {
        id: "day".into(),
        version: "1.0.0".into(),
        parameters: BTreeMap::new(),
        values: BTreeMap::from([(
            PARTS.into(),
            json!({"goods": {}, "lesson": {}, "usage": {}}),
        )]),
        entries: Vec::new(),
        exports: Vec::new(),
    }
}

fn node(key: &str) -> ObligationNode {
    ObligationNode {
        node_key: key.into(),
        debtor_party: "merchant".into(),
        creditor_party: "buyer".into(),
        type_uri: "veyndo:commitment:deliver".into(),
        payload: json!({}),
        state: ObligationState::Ready,
        trigger_kind: "manual".into(),
    }
}

#[test]
fn a_part_waits_for_every_line_of_the_part_it_depends_on() {
    let mut model = definition();
    state(
        &mut model,
        &relations(json!([
            {"kind": "depends_on", "from": "goods", "to": "lesson"},
            {"kind": "depends_on", "from": "goods", "to": "lesson"},
            {"kind": "parallel", "from": "goods", "to": "usage"},
        ])),
    )
    .unwrap();
    let nodes = [
        "goods:a",
        "goods:b",
        "goodsplus:x",
        "lesson:one",
        "usage:meter",
    ]
    .map(node);
    let found: Vec<(String, String)> = edges(&model.values, &nodes)
        .unwrap()
        .into_iter()
        .map(|edge| (edge.from_node, edge.to_node))
        .collect();
    assert_eq!(
        found,
        [
            ("goods:a".into(), "lesson:one".into()),
            ("goods:b".into(), "lesson:one".into())
        ]
    );
}

#[test]
fn the_order_of_a_composition_holds_where_it_is_a_part_of_another_one() {
    let mut inner = definition();
    let stated = |kind: &str| json!({"kind": kind, "from": "goods", "to": "lesson"});
    state(&mut inner, &relations(json!([stated("depends_on")]))).unwrap();
    let mut outer = definition();
    let part = |inner: &ModelDefinition| json!({"day": {"version": "1.0.0", "parameters": inner.values}, "usage": {}});
    outer.values.insert(PARTS.into(), part(&inner));
    let nodes = ["day:goods:a", "day:lesson:one", "usage:meter", "goods:a"].map(node);
    let order = |outer: &ModelDefinition| -> Vec<(String, String)> {
        let edges = edges(&outer.values, &nodes).unwrap().into_iter();
        edges.map(|edge| (edge.from_node, edge.to_node)).collect()
    };
    let own = ("day:goods:a".to_string(), "day:lesson:one".to_string());
    assert_eq!(order(&outer), std::slice::from_ref(&own));
    // The order of the parts applies to every line of the composition beside its own order.
    let after = json!([{"kind": "depends_on", "from": "day", "to": "usage"}]);
    state(&mut outer, &relations(after)).unwrap();
    let usage = |first: &str| (first.to_string(), "usage:meter".to_string());
    assert_eq!(
        order(&outer),
        [own, usage("day:goods:a"), usage("day:lesson:one")]
    );
    // A part with a contradiction from an earlier release cannot be used in a new model, and where it is sold already
    // its order is read as it stands.
    let both = json!([stated("depends_on"), stated("parallel")]);
    inner.values.insert(RELATIONS.into(), both);
    let before = order(&outer);
    outer.values.insert(PARTS.into(), part(&inner));
    let refused = admit_definition(&outer).unwrap_err().1;
    assert!(refused.contains("(goods, lesson)"), "{refused}");
    assert_eq!(order(&outer), before);
}

#[test]
fn a_model_without_relations_stays_as_it_was() {
    let mut model = definition();
    state(&mut model, &[]).unwrap();
    assert_eq!(model, definition());
    assert!(edges(&model.values, &[node("goods:a")]).unwrap().is_empty());
}

#[test]
fn statements_that_exclude_each_other_are_refused_wherever_a_definition_states_them() {
    for (stated, expected) in [
        (
            json!([{"kind": "depends_on", "from": "goods", "to": "lesson", "offsetSecs": 60}]),
            "'offsetSecs' does not belong to the relation depends_on between 'goods' and 'lesson'",
        ),
        (
            json!([{"kind": "depends_on", "from": "goods", "to": "rental"}]),
            "unknown instance",
        ),
        (
            json!([{"kind": "depends_on", "from": "goods", "to": "goods"}]),
            "self-referential",
        ),
        (
            json!([{"kind": "depends_on", "from": "goods", "to": "lesson"}, {"kind": "depends_on", "from": "lesson", "to": "goods"}]),
            "cycle",
        ),
        (
            json!([{"kind": "parallel", "from": "goods", "to": "lesson"}, {"kind": "depends_on", "from": "lesson", "to": "goods"}]),
            "contradictory relations on (goods, lesson): parallel conflicts with the dependency lesson -> goods",
        ),
        (
            json!([
                {"kind": "depends_on", "from": "goods", "to": "lesson"},
                {"kind": "depends_on", "from": "lesson", "to": "usage"},
                {"kind": "parallel", "from": "usage", "to": "goods"},
            ]),
            "contradictory relations on (usage, goods): parallel conflicts with the dependency goods -> lesson -> usage",
        ),
    ] {
        let mut model = definition();
        let refused = state(&mut model, &relations(stated.clone())).unwrap_err();
        assert!(refused.1.contains(expected), "{}", refused.1);
        // An imported definition states its relations itself and is checked the same way.
        model.values.insert(RELATIONS.into(), stated);
        assert_eq!(admit_definition(&model).unwrap_err().1, refused.1);
        // A value can come from the default of its parameter as well.
        let stated = model.values.remove(RELATIONS);
        assert!(admit_definition(&model).is_ok());
        let default = ParameterSpec {
            value_type: "array".into(),
            required: false,
            unit: None,
            default: stated,
        };
        model.parameters.insert(RELATIONS.into(), default);
        assert_eq!(admit_definition(&model).unwrap_err().1, refused.1);
    }
}

/// `rental:loan@pool` is a part `rental` that lends from `pool`; `=product` prices it and `+` adds a line.
fn part(described: &str) -> (String, Option<Part>) {
    let (name, lines) = described.split_once(':').unwrap();
    let lines = lines.split('+').map(|line| {
        let (line, product) = match line.split_once('=') {
            Some((line, product)) => (line, Some(product)),
            None => (line, None),
        };
        let (what, pool) = match line.split_once('@') {
            Some((what, pool)) => (what, Some(pool)),
            None => (line, None),
        };
        let kind = match what {
            "loan" => LineKind::Rental,
            "time" => LineKind::Capacity,
            "access" => LineKind::Access,
            "goods" => LineKind::Delivery,
            "service" => LineKind::Service,
            "use" => LineKind::Usage,
            "split" => LineKind::Settlement,
            other => panic!("{other}"),
        };
        Line {
            kind,
            pool: pool.map(str::to_owned),
            product: product.map(str::to_owned),
            paid: product.is_some() || matches!(kind, LineKind::Delivery | LineKind::Usage),
        }
    });
    let part = Part {
        lines: lines.collect(),
        own_rules: name == "nested",
    };
    (name.to_owned(), Some(part))
}

/// `after_start rental access 60; terminate rental access`: a kind, policy or moment, its two parts and what it states.
fn stated(described: &str) -> Vec<ModelRelation> {
    let statements = described.split(';').filter(|one| !one.trim().is_empty());
    let statements = statements.map(|one| {
        let words: Vec<&str> = one.split_whitespace().collect();
        let more = words.get(3).copied();
        let stated = match words[0] {
            moment @ ("after_start" | "after_completion" | "before_end") => {
                let offset: i64 = more.unwrap_or("0").parse().unwrap();
                json!({"kind": "temporal_coupling", "temporalAnchor": moment, "offsetSecs": offset})
            }
            policy @ ("terminate" | "cascade" | "keep") => {
                json!({"kind": "compensates_with", "compensationPolicy": policy})
            }
            "when" => json!({"kind": "conditional", "condition": more}),
            "with" => json!({"kind": "shared_resource", "resourceKey": more}),
            "bill" => {
                let shares = words[4..].iter().map(|share| {
                    let (party, bps) = share.split_once(':').unwrap();
                    json!({"partyId": party, "role": "service", "shareBps": bps.parse::<u32>().unwrap()})
                });
                let shares: Vec<Value> = shares.collect();
                json!({"kind": "shared_settlement", "settlementGroup": more, "shares": shares})
            }
            kind => json!({"kind": kind, "resourceKey": more}),
        };
        let mut relation = stated;
        relation["from"] = json!(words[1]);
        relation["to"] = json!(words[2]);
        relation
    });
    relations(statements.collect())
}

fn judged(parts: &str, stated: &[ModelRelation]) -> Judgement {
    let parts = Parts::named(parts.split(' ').map(part));
    let renewing = BTreeSet::from(["plan".to_owned()]);
    judge(&parts, stated, &renewing)
}

const MACHINE: &str = "rental:loan@excavator=r access:access=a meter:use briefing:time@excavator=b kit:goods=k start:service=s check:service";
const TWO: &str = "a:goods=a b:service=b";

/// Parts, what is stated about them, the code of the refusal and what its sentence names.
const REFUSED: [(&str, &str, &str, &str); 45] = [
    (
        MACHINE,
        "depends_on kit nowhere",
        "unknown_part",
        "'nowhere'",
    ),
    (
        MACHINE,
        "depends_on kit start; after_start rental kit; depends_on start rental",
        "circle",
        "kit, rental, start",
    ),
    (
        MACHINE,
        "when rental check damaged; when check check fulfilled",
        "circle",
        "'check'",
    ),
    (MACHINE, "before_end access access", "circle", "self"),
    (
        MACHINE,
        "parallel rental kit; after_start rental kit",
        "parallel_waits",
        "rental -> kit",
    ),
    (
        MACHINE,
        "terminate rental access; cascade rental access",
        "second_policy",
        "Cascade",
    ),
    (
        MACHINE,
        "when rental check",
        "missing_field",
        "requires condition",
    ),
    (
        MACHINE,
        "parallel rental kit excavator",
        "foreign_field",
        "'resourceKey'",
    ),
    (
        MACHINE,
        "alternative kit start; alternative start access",
        "choice_incomplete",
        "'access' and 'kit'",
    ),
    (
        MACHINE,
        "alternative kit start; depends_on kit start",
        "choice_only",
        "kit -> start",
    ),
    (
        MACHINE,
        "alternative kit start; depends_on kit access; depends_on access start",
        "choice_only",
        "kit -> access -> start",
    ),
    (
        MACHINE,
        "alternative kit start; parallel start kit",
        "choice_only",
        "parallel",
    ),
    (
        MACHINE,
        "alternative kit start; cascade start kit",
        "choice_only",
        "'start' or 'kit'",
    ),
    (
        MACHINE,
        "alternative kit check; when rental check damaged",
        "choice_only",
        "'check'",
    ),
    (
        MACHINE,
        "depends_on kit check; when rental check damaged",
        "later_only",
        "'check'",
    ),
    (
        MACHINE,
        "when rental start damaged",
        "later_priced",
        "'start'",
    ),
    (MACHINE, "when rental kit damaged", "later_kind", "'kit'"),
    (
        MACHINE,
        "when rental meter damaged",
        "later_kind",
        "'meter'",
    ),
    (
        MACHINE,
        "when rental check approved",
        "unknown_condition",
        "'approved'",
    ),
    (MACHINE, "when kit check returned", "no_such_fact", "'kit'"),
    (
        MACHINE,
        "when access check damaged",
        "no_such_fact",
        "'access'",
    ),
    (MACHINE, "with rental kit excavator", "not_booked", "'kit'"),
    (
        MACHINE,
        "with rental briefing digger",
        "not_booked",
        "'digger'",
    ),
    (
        "a:loan@x b:time@x c:loan@x",
        "with a b x; with b c x",
        "one_loan",
        "'a' and 'c'",
    ),
    (
        "a:loan@x=1 b:time@x+access=2",
        "with a b x; after_start a b 60",
        "one_window",
        "'a' and 'b'",
    ),
    (
        MACHINE,
        "bill rental access one; bill access kit two",
        "second_group",
        "'",
    ),
    (
        "a:goods=a b:service=b c:service=c",
        "bill a b one p:1500",
        "outside_group",
        "'c'",
    ),
    (TWO, "bill a b one merchant:1", "invalid_shares", "10000"),
    (TWO, "bill a b one p:6000 q:4001", "invalid_shares", "10000"),
    (TWO, "bill a b one p:1 p:1", "invalid_shares", "10000"),
    (
        "a:goods=a b:split=b",
        "bill a b one p:1500",
        "split_twice",
        "'b'",
    ),
    (MACHINE, "terminate rental kit", "needs_cascade", "'kit'"),
    (
        MACHINE,
        "keep rental access; after_start rental access",
        "cannot_keep",
        "'access' starts with 'rental'",
    ),
    (
        MACHINE,
        "terminate rental access; terminate access meter",
        "chain_open",
        "'meter' when 'rental' ends",
    ),
    (
        MACHINE,
        "depends_on rental access; terminate rental access",
        "ends_before_start",
        "'access'",
    ),
    (
        MACHINE,
        "depends_on rental kit; depends_on kit access; terminate rental access",
        "ends_before_start",
        "'access'",
    ),
    (MACHINE, "after_start kit access", "no_start", "'kit'"),
    (MACHINE, "before_end kit access", "no_agreed_end", "'kit'"),
    (
        MACHINE,
        "after_start rental kit 60",
        "offset_access_only",
        "'kit'",
    ),
    (
        MACHINE,
        "after_start rental access -1",
        "offset_negative",
        "'rental' and 'access'",
    ),
    (
        MACHINE,
        "after_start rental access 3153600001",
        "offset_too_long",
        "36500 days",
    ),
    (
        "a:loan@x b:loan@y c:access",
        "after_start a c 60; after_start b c 90",
        "second_moment",
        "'c'",
    ),
    (
        "a:loan@x=1 b:access=1",
        "after_start a b",
        "same_product",
        "'a' and 'b'",
    ),
    (
        "a:loan@x=1 b:access=plan",
        "after_start a b",
        "renews",
        "'b'",
    ),
    ("a:goods nested:service=1", "", "nested", "'nested'"),
];

#[test]
fn every_refusal_names_its_relation_whatever_the_order_of_the_list() {
    for (parts, described, code, says) in REFUSED {
        let mut list = stated(described);
        for _ in 0..2 {
            let judged = judged(parts, &list);
            let found = judged.refusals.iter().find(|one| one.code == code);
            let found = found.unwrap_or_else(|| panic!("{described}: {:?}", judged.refusals));
            assert!(found.reason.contains(says), "{code}: {}", found.reason);
            assert_eq!(judged.publishable, Some(false), "{code}");
            if let Some(index) = found.index {
                assert_eq!(judged.relations[index].carried_out, Some(false), "{code}");
            }
            let refused = judged.admit().unwrap_err();
            assert!(refused.1.contains(&found.reason));
            assert_eq!(refused.problem()["reasons"], json!(judged.refusals));
            list.reverse();
        }
    }
}

/// The account of a partner is named by its reference as it stands, so a blank would stop the payment of the buyer.
#[test]
fn a_share_names_its_partner_and_role_exactly() {
    let shared = |party: &str, role: &str| {
        let share = json!({"partyId": party, "role": role, "shareBps": 1500});
        let stated = json!([{"kind": "shared_settlement", "from": "a", "to": "b", "settlementGroup": "one", "shares": [share]}]);
        let judged = judged(TWO, &relations(stated));
        let codes = judged.refusals.iter().map(|one| one.code);
        codes.collect::<Vec<_>>()
    };
    assert!(shared("service-partner", "service").is_empty());
    for (party, role) in [
        (" service-partner", "service"),
        ("service-partner ", "service"),
        ("service partner", "service"),
        ("merchant ", "service"),
        ("service-partner", " platform"),
        ("service-partner", " "),
    ] {
        assert_eq!(
            shared(party, role),
            ["invalid_shares"],
            "{party:?} {role:?}"
        );
    }
}

#[test]
fn the_reference_business_and_what_only_looks_like_a_contradiction_pass() {
    let business = "after_start rental access; terminate rental access; after_start rental meter; terminate rental meter; with rental briefing excavator;
        alternative kit start; when rental check damaged; depends_on briefing start; parallel rental kit;
        bill rental access all p:1500; bill rental briefing all; bill rental kit all; bill rental start all; bill rental meter all";
    let found = judged(MACHINE, &stated(business));
    assert!(found.refusals.is_empty(), "{:?}", found.refusals);
    assert_eq!(found.publishable, Some(true));
    assert_eq!(found.choices, [["kit", "start"]]);
    assert_eq!(found.later, ["check"]);
    let withdrawn = ["access", "meter"].map(|part| Implied {
        part: part.into(),
        from: "rental".into(),
        effect: "withdrawn",
        when: "'rental' is withdrawn before it starts".into(),
    });
    assert_eq!(found.implied, withdrawn);
    for (parts, described) in [
        // Two loans of one thing, of which a buyer takes one.
        (
            "a:loan@x=1 b:loan@x=2 c:time@x=3",
            "alternative a b; with a c x; with b c x",
        ),
        // A chain whose end is stated for the first part as well.
        (
            "a:loan@x b:access c:use",
            "terminate a b; terminate b c; keep a c",
        ),
        // Three parts of which one is taken.
        (
            "a:goods b:goods c:goods",
            "alternative a b; alternative b c; alternative a c",
        ),
        (
            "a:loan@x b:service c:service",
            "when a b damaged; when b c fulfilled",
        ),
    ] {
        let found = judged(parts, &stated(described));
        assert!(
            found.refusals.is_empty(),
            "{described}: {:?}",
            found.refusals
        );
    }
}

#[test]
fn a_part_nobody_sells_leaves_the_answer_open() {
    let mut parts: Vec<_> = ["goods:goods"].map(part).into();
    parts.push(("elsewhere".into(), None));
    let judged = judge(
        &Parts::named(parts),
        &stated("depends_on goods elsewhere"),
        &BTreeSet::new(),
    );
    assert!(judged.fits && judged.refusals.is_empty());
    assert_eq!(judged.publishable, None);
    let row = json!(judged.relations[0]);
    assert_eq!(row["carriedOut"], Value::Null);
    assert_eq!(row["code"], "unknown_part");
}

#[test]
fn an_order_follows_the_parts_it_took_and_nothing_else() {
    let edge = |from: &str, to: &str| ObligationEdge {
        from_node: from.into(),
        to_node: to.into(),
        edge_kind: "depends_on".into(),
    };
    let published = ModelLock {
        id: "hire@2.0.0".into(),
        model_id: "hire".into(),
        version: "2.0.0".into(),
        project_lock_digest: "p".into(),
        digest: "d".into(),
        definition: KernelModel {
            model_id: "hire".into(),
            version: "2.0.0".into(),
            required_capabilities: vec!["orders.create".into()],
            parameters: serde_json::from_value(json!({
                "composedOf": {"machine": {}, "kit": {}, "start": {}, "check": {}},
                "relations": stated("alternative kit start; when machine check damaged"),
                "commitments": [{"lineId": "machine:loan"}, {"lineId": "kit:box"}, {"lineId": "start:talk"}, {"lineId": "check:look"}],
                "priceProducts": {"machine:loan": "p-1", "kit:box": "p-2", "start:talk": "p-3"},
                "bindings": {"x": 1},
            }))
            .unwrap(),
            obligations: ["machine:loan", "machine:loan:hand_over", "kit:box", "start:talk", "check:look"].map(node).into(),
            edges: vec![edge("machine:loan:hand_over", "kit:box"), edge("machine:loan:hand_over", "start:talk")],
        },
    };
    let bought = |lines: &[&str]| taken(&published, &lines.iter().copied().collect()).unwrap();
    let lock = bought(&["machine:loan", "start:talk"]);
    let model = &lock.definition;
    let keys: Vec<&str> = (model.obligations.iter())
        .map(|node| node.node_key.as_str())
        .collect();
    assert_eq!(
        keys,
        ["machine:loan", "machine:loan:hand_over", "start:talk"]
    );
    assert_eq!(model.edges, [edge("machine:loan:hand_over", "start:talk")]);
    assert_eq!(
        json!(model.parameters),
        json!({
            "commitments": [{"lineId": "machine:loan"}, {"lineId": "start:talk"}],
            "priceProducts": {"machine:loan": "p-1", "start:talk": "p-3"},
            "bindings": {"x": 1},
            "partsTaken": ["machine", "start"],
            "soldAs": "hire@2.0.0",
        })
    );
    // It is the record of a purchase: never on sale, and the same for everybody who took these parts.
    assert!(!lock.is_composition());
    let (version, digits) = lock.version.split_once("+parts.1.").unwrap();
    assert!(version == "2.0.0" && digits.len() == 16, "{}", lock.version);
    assert!(semver::Version::parse(&lock.version).is_ok());
    assert_eq!(lock.id, format!("hire@{}", lock.version));
    assert_eq!(lock, bought(&["start:talk", "machine:loan"]));
    assert_ne!(lock.id, bought(&["machine:loan", "kit:box"]).id);
    let (sold, parts) = sold_as(&lock).unwrap();
    assert_eq!((sold, parts.len()), ("hire@2.0.0", 2));
    assert!(sold_as(&published).is_none());
}

#[test]
fn a_tool_takes_every_kind_with_all_of_its_fields() {
    let tool = super::super::schema_core("commerce.models.compile").unwrap();
    let relation = tool.pointer("/properties/relations/items").unwrap();
    let taken = relation["properties"].as_object().unwrap();
    assert_eq!(taken["kind"]["enum"], json!(RelationKind::ALL));
    let full = relations(json!([{
        "kind": "conditional", "from": "a", "to": "b", "condition": "started", "resourceKey": "pool", "settlementGroup": "bill",
        "shares": [{"partyId": "partner", "role": "service", "shareBps": 1}], "compensationPolicy": "keep",
        "temporalAnchor": "before_end", "offsetSecs": 1
    }]));
    let stored = json!(full[0]);
    let fields: BTreeSet<&String> = stored.as_object().unwrap().keys().collect();
    assert_eq!(fields, taken.keys().collect());
}

#[test]
fn what_starts_with_a_loan_waits_for_its_handover_and_not_for_its_end() {
    let of = |key: &str, promise: &str| ObligationNode {
        type_uri: format!("veyndo:commitment:{promise}"),
        ..node(key)
    };
    let lines = [
        of("rental:loan", "loan_and_return"),
        of("access:open", "grant_access"),
        of("goods:box", "deliver"),
        of("review:talk", "provide_service"),
    ];
    let couple = |to: &str, anchor: &str| json!({"kind": "temporal_coupling", "from": "rental", "to": to, "temporalAnchor": anchor, "offsetSecs": 0});
    let mut model = BTreeMap::from([(
        PARTS.to_owned(),
        json!({"rental": {}, "access": {}, "goods": {}, "review": {}}),
    )]);
    model.insert(
        RELATIONS.to_owned(),
        json!([
            couple("access", "after_start"),
            couple("review", "after_completion"),
            {"kind": "depends_on", "from": "goods", "to": "rental"},
        ]),
    );
    let start = steps(&model, &lines).unwrap();
    let named: Vec<&str> = start.iter().map(|step| step.node_key.as_str()).collect();
    assert_eq!(named, ["rental:loan:hand_over"]);
    assert_eq!(start[0].type_uri, HAND_OVER_RENTAL);
    let nodes: Vec<ObligationNode> = lines.iter().cloned().chain(start).collect();
    let found: Vec<(String, String)> = (edges(&model, &nodes).unwrap().into_iter())
        .map(|edge| (edge.from_node, edge.to_node))
        .collect();
    let pair = |from: &str, to: &str| (from.to_owned(), to.to_owned());
    assert_eq!(
        found,
        [
            pair("goods:box", "rental:loan"),
            pair("goods:box", "rental:loan:hand_over"),
            pair("rental:loan", "review:talk"),
            pair("rental:loan:hand_over", "access:open"),
        ]
    );
    // Without a part that starts with it, a loan stays one obligation.
    model.insert(
        RELATIONS.to_owned(),
        json!([couple("review", "after_completion")]),
    );
    assert!(steps(&model, &lines).unwrap().is_empty());
}

#[test]
fn access_carries_the_moments_of_the_part_its_time_depends_on() {
    let of = |key: &str, promise: &str| ObligationNode {
        type_uri: format!("veyndo:commitment:{promise}"),
        ..node(key)
    };
    let model = BTreeMap::from([(
        RELATIONS.to_owned(),
        json!(stated(
            "after_start rental access 60; before_end rental access 5; after_completion goods other 7; after_start rental late"
        )),
    )]);
    let mut nodes = vec![
        of("rental:loan", "loan_and_return"),
        of("access:open", "grant_access"),
        of("goods:box", "deliver"),
        of("other:open", "grant_access"),
        of("late:open", "grant_access"),
    ];
    let start = steps(
        &BTreeMap::from([
            (PARTS.to_owned(), json!({"rental": {}, "access": {}})),
            (
                RELATIONS.to_owned(),
                json!(stated("after_start rental access 60")),
            ),
        ]),
        &nodes,
    );
    nodes.extend(start.unwrap());
    moments(&model, &mut nodes).unwrap();
    let coupled = |key: &str| {
        let node = nodes.iter().find(|node| node.node_key == key).unwrap();
        node.payload.get("coupled").cloned()
    };
    assert_eq!(
        coupled("access:open"),
        Some(json!({
            "after": {"steps": ["rental:loan:hand_over"], "secs": 60},
            "until": {"steps": ["rental:loan"], "secs": 5},
        }))
    );
    let after_goods = json!({"after": {"steps": ["goods:box"], "secs": 7}});
    assert_eq!(coupled("other:open"), Some(after_goods));
    // What starts right with another part needs nothing but its turn.
    assert_eq!((coupled("late:open"), coupled("rental:loan")), (None, None));
}

/// Statements about five parts of every kind, some of which a check refuses.
fn statements() -> impl Strategy<Value = Vec<String>> {
    const NAMES: [&str; 6] = ["rental", "access", "meter", "briefing", "start", "check"];
    const KINDS: [&str; 13] = [
        "depends_on",
        "parallel",
        "alternative",
        "when",
        "with",
        "bill",
        "terminate",
        "cascade",
        "keep",
        "after_start",
        "after_completion",
        "before_end",
        "cascade",
    ];
    let name = || prop::sample::select(&NAMES[..]);
    let one = (prop::sample::select(&KINDS[..]), name(), name(), 0..3_usize);
    let one = one.prop_map(|(kind, from, to, pick)| {
        let more = match kind {
            "when" => ["damaged", "returned", "fulfilled"][pick],
            "with" => "excavator",
            "bill" => "all",
            "after_start" | "after_completion" | "before_end" => ["0", "0", "60"][pick],
            _ => "",
        };
        format!("{kind} {from} {to} {more}")
    });
    prop::collection::vec(one, 0..24)
}

/// The nodes of a model that never get their turn, when everything whose turn comes is done.
fn stuck(lock: &ModelLock) -> Vec<String> {
    let mut open: Vec<&str> = (lock.definition.obligations.iter())
        .map(|node| node.node_key.as_str())
        .collect();
    loop {
        let waits = |to: &&str| {
            (lock.definition.edges.iter())
                .any(|edge| edge.to_node == **to && !done_with(&open, &edge.from_node))
        };
        let next: Vec<&str> = open.iter().copied().filter(waits).collect();
        if next.len() == open.len() {
            return open.into_iter().map(str::to_owned).collect();
        }
        open = next;
    }
}

fn done_with(open: &[&str], node: &str) -> bool {
    !open.contains(&node)
}

proptest! {
    /// Whatever passes the check gives every promise of a purchase its turn, and a withdrawal takes along what the reversal
    /// plan names and what can never start, nothing else.
    #[test]
    fn what_is_published_can_be_carried_out(stated_in_turn in statements(), pick in 0..2_usize, begun in 0..64_u32) {
        const LINES: &str = "rental:loan@excavator=r access:access=a meter:use briefing:time@excavator=b start:service=s check:service";
        let mut relations: Vec<ModelRelation> = Vec::new();
        for one in stated_in_turn {
            relations.extend(stated(&one));
            if !judged(LINES, &relations).refusals.is_empty() {
                relations.pop();
            }
        }
        let promise = |line: &str| match line {
            "loan" => "loan_and_return", "access" => "grant_access", "use" => "meter_usage", "time" => "reserve_window", _ => "provide_service",
        };
        let names: Vec<&str> = LINES.split(' ').map(|one| one.split_once(':').unwrap().0).collect();
        let mut nodes: Vec<ObligationNode> = LINES.split(' ').map(|one| {
            let (name, line) = one.split_once(':').unwrap();
            let line = line.split(['@', '=']).next().unwrap();
            ObligationNode { type_uri: format!("veyndo:commitment:{}", promise(line)), ..node(&format!("{name}:{line}")) }
        }).collect();
        let named: serde_json::Map<String, Value> = names.iter().map(|name| ((*name).to_owned(), json!({}))).collect();
        let parameters = BTreeMap::from([(PARTS.to_owned(), Value::Object(named)), (RELATIONS.to_owned(), json!(relations))]);
        nodes.extend(steps(&parameters, &nodes).unwrap());
        moments(&parameters, &mut nodes).unwrap();
        let edges = edges(&parameters, &nodes).unwrap();
        let published = ModelLock {
            id: "m@1".into(), model_id: "m".into(), version: "1".into(), project_lock_digest: "p".into(), digest: "d".into(),
            definition: KernelModel { model_id: "m".into(), version: "1".into(), required_capabilities: Vec::new(), parameters, obligations: nodes, edges },
        };
        let open = OpenParts::of(&relations);
        let bought = published.definition.obligations.iter().map(|node| node.node_key.as_str()).filter(|key| {
            let part = key.split(':').next().unwrap().to_owned();
            !open.later.contains(&part) && open.choices.iter().all(|group| !group.contains(&part) || group[pick % group.len()] == part)
        });
        let lock = taken(&published, &bought.collect()).unwrap();
        prop_assert_eq!(stuck(&lock), Vec::<String>::new());

        let graph = RelationGraph { instances: names.iter().map(|name| (*name).to_owned()).collect(), relations };
        let begun: BTreeSet<String> = names.iter().enumerate().filter(|(at, _)| begun >> at & 1 == 1).map(|(_, name)| (*name).to_owned()).collect();
        let everything = graph.instances.clone();
        for name in &names {
            let plan = graph.reversal_plan(name).unwrap();
            let all = graph.withdrawal(&[name], &everything);
            prop_assert_eq!(all.withdrawn.keys().cloned().collect::<BTreeSet<_>>(), plan.cascade_reverse);
            prop_assert_eq!(all.ended.keys().cloned().collect::<BTreeSet<_>>(), plan.terminate);

            let found = graph.withdrawal(&[name], &begun);
            let planned = found.withdrawn.keys().map(|gone| graph.reversal_plan(gone).unwrap());
            let planned: BTreeSet<String> = planned.flat_map(|plan| plan.cascade_reverse.into_iter().chain(plan.terminate)).collect();
            let ends: BTreeSet<String> = found.withdrawn.keys().chain(found.ended.keys()).cloned().collect();
            prop_assert_eq!(&ends, &planned);
            for (gone, because) in &found.withdrawn {
                let Some(because) = because else { continue };
                let never = graph.relations.iter().any(|one| {
                    one.temporal_anchor == Some(TemporalAnchor::AfterStart) && (&one.from, &one.to) == (because, gone)
                });
                let reversed = graph.reversal_plan(because).unwrap();
                prop_assert!(reversed.cascade_reverse.contains(gone) || !begun.contains(gone) && (never || reversed.terminate.contains(gone)));
            }
            prop_assert!(found.ended.keys().all(|ended| begun.contains(ended)));
        }
    }
}
