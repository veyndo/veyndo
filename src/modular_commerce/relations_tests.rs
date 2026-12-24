//! The judgement over the relations of a composition: every refusal with its code, what passes, and the edges a published model gets.
use super::{
    Implied, Judgement, KernelModel, PARTS, Parts, RELATIONS, admit_definition, admits_renewal,
    bound_products, composition, edges, judge, moments, repeated, sold_as, sold_with, steps, taken,
};
use crate::modular_commerce::release_units::refused_offer;
use proptest::prelude::{Strategy, prop, prop_assert, prop_assert_eq, proptest};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::Result;
use veyndo_host::composition::{ModelDefinition, ParameterSpec};
use veyndo_host::model_relations::{ModelRelation, RelationGraph, RelationKind, TemporalAnchor};
use veyndo_kernel::binding::ModelLock;
use veyndo_kernel::obligation_dag::ObligationState;
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode};
use veyndo_orders::domain::kernel_steps::HAND_OVER_RENTAL;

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
    let refused = admit_definition(&outer, &BTreeSet::new()).unwrap_err().1;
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
        assert_eq!(
            admit_definition(&model, &BTreeSet::new()).unwrap_err().1,
            refused.1
        );
        // A value can come from the default of its parameter as well.
        let stated = model.values.remove(RELATIONS);
        assert!(admit_definition(&model, &BTreeSet::new()).is_ok());
        let default = ParameterSpec {
            value_type: "array".into(),
            required: false,
            unit: None,
            default: stated,
        };
        model.parameters.insert(RELATIONS.into(), default);
        assert_eq!(
            admit_definition(&model, &BTreeSet::new()).unwrap_err().1,
            refused.1
        );
    }
}

/// A refused offer is named by its ID and version. Only when the plans of the shop are all that stands in its way, the
/// pointer states that a change of a plan helps.
#[test]
fn a_refusal_names_the_offer_and_says_when_a_plan_is_the_reason() {
    let mut offer = definition();
    offer.values = values("rental:loan@pool=van access:access=pass", "");
    let named = format!("{}@{}", offer.id, offer.version);
    let refused = |offer: &ModelDefinition| {
        let planned = BTreeSet::from(["pass".to_owned()]);
        refused_offer(offer, admit_definition(offer, &planned).unwrap_err())
    };
    offer.values.insert(
        RELATIONS.into(),
        json!(stated("after_start rental access 60")),
    );
    let by_plan = refused(&offer);
    let pointer = format!("/release/renews/{named}");
    assert_eq!(by_plan.pointer(), Some(pointer.as_str()));
    assert_eq!(by_plan.unit(), Some(format!("model:{named}").as_str()));
    assert!(
        by_plan.1.contains(&named) && by_plan.1.contains("rental"),
        "{}",
        by_plan.1
    );
    offer.values.insert(
        RELATIONS.into(),
        json!([{"kind": "parallel", "from": "rental", "to": "access"}, {"kind": "depends_on", "from": "access", "to": "rental"}]),
    );
    let by_itself = refused(&offer);
    assert_eq!(by_itself.pointer(), None);
    assert!(by_itself.1.contains(&named), "{}", by_itself.1);
}

/// The values of a composition. `rental:loan@pool` is a part `rental` that lends from `pool`; `=product` prices it and `+`
/// adds a line. `box:rental:loan@pool` is a part `rental` of a composition `box`, and `inner` is what that one states.
fn values(described: &str, inner: &str) -> BTreeMap<String, Value> {
    let (mut parts, mut lines, mut products) = (json!({}), Vec::new(), json!({}));
    for one in described.split(' ') {
        let (part, promises) = one.rsplit_once(':').unwrap();
        match part.split_once(':') {
            Some((around, part)) => {
                let own = &mut parts[around]["parameters"];
                own[PARTS][part] = json!({});
                own[RELATIONS] = json!(stated(inner));
            }
            None => parts[part] = json!({}),
        }
        for promise in promises.split('+') {
            let (promise, product) = match promise.split_once('=') {
                Some((promise, product)) => (promise, Some(product)),
                None => (promise, None),
            };
            let (what, pool) = match promise.split_once('@') {
                Some((what, pool)) => (what, Some(pool)),
                None => (promise, None),
            };
            let line = format!("{part}:{what}");
            lines.push(json!({
                "lineId": line, "commitment": promised(what), "charge": "once", "resourceKey": pool,
                "resourceType": if pool.is_some() { "capacity_window" } else { "commitment" },
                "tariff": (what == "use").then(|| json!({"minorPerUnit": 1})),
            }));
            if let Some(product) = product {
                products[line] = json!(product);
            }
        }
    }
    BTreeMap::from([
        (PARTS.to_owned(), parts),
        ("commitments".to_owned(), json!(lines)),
        ("priceProducts".to_owned(), products),
    ])
}

fn promised(what: &str) -> &'static str {
    match what {
        "loan" => "loan_and_return",
        "time" => "reserve_window",
        "access" => "grant_access",
        "goods" => "deliver",
        "service" => "provide_service",
        "use" => "meter_usage",
        "split" => "split_settlement",
        other => panic!("{other}"),
    }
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
    judged_with(parts, "", stated)
}

/// The same where one of the parts is a composition that states relations of its own.
fn judged_with(parts: &str, inner: &str, stated: &[ModelRelation]) -> Judgement {
    let parts = Parts::of(&values(parts, inner)).unwrap();
    let renewing = ["plan", "plan2", "plan3"].map(str::to_owned).into();
    judge(&parts, stated, &renewing)
}

const MACHINE: &str = "rental:loan@excavator=r access:access=a meter:use briefing:time@excavator=b kit:goods=k start:service=s check:service";
const TWO: &str = "a:goods=a b:service=b";

/// Parts, what is stated about them, the code of the refusal and what its sentence names.
const REFUSED: [(&str, &str, &str, &str); 49] = [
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
        "a:access=plan b:access=plan2",
        "after_start a b",
        "renews",
        "'b' counts its time from 'a'",
    ),
    (
        "a:access=plan b:access=plan2",
        "cascade a b",
        "renews",
        "'b' cannot end with 'a' for good",
    ),
    (
        "a:access=plan b:service",
        "when a b started",
        "renews",
        "adds 'b' after 'a' again",
    ),
    (
        "a:loan@x=plan b:time@x=plan2",
        "with a b x",
        "renews",
        "'a' and 'b' could share",
    ),
    (
        "a:goods=plan b:goods=plan2 c:loan@x=plan3",
        "alternative a b",
        "renews_kind",
        "'c' promises more",
    ),
    (
        "a:goods=plan b:goods=k c:access=plan3",
        "alternative a b",
        "renews_alone",
        "'b' has no subscription plan",
    ),
];

#[test]
fn a_choice_shares_and_the_order_of_the_parts_hold_in_every_period_of_a_plan() {
    let parts = "box:goods=plan talk:service=plan2 key:access=plan3";
    for described in [
        "alternative box talk",
        "alternative box talk; bill key box all p:1500; bill key talk all",
        "alternative box talk; depends_on talk key; parallel box key",
    ] {
        let judged = judged(parts, &stated(described));
        assert!(judged.refusals.is_empty(), "{:?}", judged.refusals);
    }
    let sold = |described: &str| {
        let mut parameters = values(parts, "");
        parameters.insert(RELATIONS.into(), json!(stated(described)));
        parameters
    };
    // A plan that comes after the publication is judged where the offer is sold.
    let renewing = |products: &[&str]| products.iter().map(|one| (*one).to_owned()).collect();
    let all = ["plan", "plan2", "plan3"];
    for (described, plans, admitted) in [
        ("alternative box talk", &all[..], true),
        ("alternative box talk", &all[..2], false),
        ("alternative box talk", &[], true),
        ("alternative box talk; cascade talk key", &all[..], false),
        ("alternative box talk; cascade talk key", &[], true),
    ] {
        let found = admits_renewal(&sold(described), &renewing(plans)).unwrap();
        assert_eq!(found, admitted, "{described} {plans:?}");
        assert_eq!(bound_products(&sold(described)).unwrap(), all);
    }
    assert!(
        bound_products(&sold("depends_on box key"))
            .unwrap()
            .is_empty()
    );
}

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

/// A composition `box` among the parts, what it states, what is stated around it, the code of the refusal, what its
/// sentence names and whether it is about the composition around it.
const REFUSED_WITH_INNER: [(&str, &str, &str, &str, &str, bool); 12] = [
    (
        "box:kit:goods=k box:start:service=s other:goods=o",
        "alternative kit start",
        "alternative box other",
        "choice_inside",
        "'box' leaves its buyer a choice",
        true,
    ),
    (
        "crane:loan@y=c box:look:service box:key:access",
        "alternative look key",
        "when crane box damaged",
        "choice_inside",
        "'box'",
        true,
    ),
    (
        "box:rental:loan@x=r box:crew:service=s kit:goods=k",
        "bill rental crew all p:1500",
        "depends_on box kit",
        "outside_group",
        "'kit' is paid",
        false,
    ),
    (
        "box:rental:loan@x=r box:crew:service=s kit:goods=k",
        "bill rental crew all p:1500",
        "bill box kit all",
        "second_group",
        "'box:all'",
        true,
    ),
    (
        "box:rental:loan@other=r box:briefing:time@x=b kit:goods=k",
        "with rental briefing x",
        "depends_on box kit",
        "not_booked",
        "'box:rental' books no time of 'x'",
        false,
    ),
    (
        "box:key:access=k box:late:access=l crane:loan@y=c",
        "after_completion key late 60",
        "after_start crane box 60",
        "second_moment",
        "'box'",
        true,
    ),
    (
        "box:rental:loan@x=r box:briefing:time@x=b crane:loan@x=c",
        "with rental briefing x",
        "with box:briefing crane x",
        "unknown_part",
        "'box:briefing' belongs to 'box'",
        true,
    ),
    (
        "box:rental:loan@x=r box:briefing:time@x=b crane:loan@x=c",
        "with rental briefing x",
        "with box crane x",
        "one_loan",
        "'box:rental' and 'crane'",
        false,
    ),
    (
        "box:rental:loan@x=r box:key:access=k kit:goods=r",
        "after_start rental key",
        "depends_on box kit",
        "same_product",
        "'box:rental' and 'kit'",
        false,
    ),
    (
        "box:rental:loan@x=r box:key:access=plan kit:goods=k",
        "after_start rental key",
        "depends_on box kit",
        "renews",
        "'box:key'",
        false,
    ),
    (
        "box:key:access=k box:talk:service=t crane:loan@y=c",
        "cascade key talk",
        "terminate crane box",
        "needs_cascade",
        "'box' is delivered once",
        true,
    ),
    (
        "box:rental:loan@x=r box:key:access=k use:use",
        "terminate rental key",
        "depends_on box use; terminate box use",
        "ends_before_start",
        "'use' waits until 'box' is back",
        true,
    ),
];

#[test]
fn a_composition_among_the_parts_is_judged_with_the_one_around_it() {
    for (parts, inner, around, code, says, own) in REFUSED_WITH_INNER {
        let judged = judged_with(parts, inner, &stated(around));
        let found = judged.refusals.iter().find(|one| one.code == code);
        let found = found.unwrap_or_else(|| panic!("{code}: {:?}", judged.refusals));
        assert!(found.reason.contains(says), "{code}: {}", found.reason);
        // A place in the list belongs to a statement of the caller, not to one of the inner composition.
        assert_eq!(found.index.is_some(), own, "{code}");
        assert_eq!(judged.relations.len(), stated(around).len());
        assert_eq!(judged.publishable, Some(false));
    }
}

#[test]
fn a_refused_inner_choice_names_the_composition_that_leaves_it_first() {
    let parts = "box:kit:goods=k box:start:service=s crane:loan@y=c";
    for around in [
        "alternative box crane",
        "alternative crane box",
        "when crane box damaged",
    ] {
        let judged = judged_with(parts, "alternative kit start", &stated(around));
        let mut found = judged.refusals.iter();
        let found = found.find(|one| one.code == "choice_inside").unwrap();
        let named = (found.from.as_str(), found.to.as_str(), found.index);
        assert_eq!(named, ("box", "crane", Some(0)), "{around}");
    }
}

#[test]
fn a_period_can_repeat_goods_access_and_services_but_no_booking_and_no_use() {
    for (parts, whole) in [
        ("box:goods=a key:access=b talk:service=c", true),
        ("box:goods=a crane:loan@y=c", false),
        ("box:goods=a hour:time@y=c", false),
        ("box:goods=a use:use", false),
    ] {
        assert_eq!(repeated(&values(parts, "")).unwrap(), whole, "{parts}");
    }
}

/// A machine with a manual that ends with it, a choice of two extras and a check after damage, sold with a course.
const DAY: &str = "box:rental:loan@x=r box:manual:access=m box:kit:goods=k box:start:service=s box:check:service course:access=c";
const HIRE: &str = "after_start rental manual 60; terminate rental manual; alternative kit start; when rental check damaged";

#[test]
fn an_inner_composition_keeps_its_relations_under_names_of_its_own() {
    let judged = judged_with(DAY, HIRE, &stated("depends_on box course"));
    assert!(judged.refusals.is_empty(), "{:?}", judged.refusals);
    assert_eq!(judged.choices, [["box:kit", "box:start"]]);
    assert_eq!(judged.later, ["box:check"]);
    let mut values = values(DAY, HIRE);
    let before = values.clone();
    values.insert(RELATIONS.into(), json!(stated("depends_on box course")));
    let says = composition(&values).unwrap();
    let names = [
        "box:check",
        "box:kit",
        "box:manual",
        "box:rental",
        "box:start",
        "course",
    ];
    assert_eq!(says.parts.iter().collect::<Vec<_>>(), names);
    assert_eq!(says.opened.iter().collect::<Vec<_>>(), ["box"]);
    let lock = published(values);
    assert_eq!(lock.definition.parameters[PARTS], before[PARTS]);
    let pairs: Vec<(&str, &str)> = (lock.definition.edges.iter())
        .map(|edge| (edge.from_node.as_str(), edge.to_node.as_str()))
        .collect();
    assert!(pairs.contains(&("box:rental:loan:hand_over", "box:manual:access")));
    let order = bought(&lock, 1);
    let (_, parts) = sold_as(&order).unwrap();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    assert_eq!(parts, ["box:manual", "box:rental", "box:start", "course"]);
    // The course waits for what was bought of the inner composition, not for what a fact adds to it.
    let first: Vec<&str> = (order.definition.edges.iter())
        .filter(|edge| edge.to_node == "course:access")
        .map(|edge| edge.from_node.as_str())
        .collect();
    assert_eq!(
        first,
        ["box:manual:access", "box:rental:loan", "box:start:service"]
    );
    let of = |key: &str| {
        let nodes = &order.definition.obligations;
        let node = nodes.iter().find(|node| node.node_key == key).unwrap();
        node.payload.get("coupled").cloned()
    };
    let after = json!({"after": {"steps": ["box:rental:loan:hand_over"], "secs": 60}});
    assert_eq!(of("box:manual:access"), Some(after));
}

#[test]
fn a_composition_with_only_an_order_stays_one_part() {
    let parts = "box:goods:goods=g box:lesson:service=l course:access=c";
    let mut values = values(parts, "depends_on goods lesson");
    values.insert(RELATIONS.into(), json!(stated("depends_on box course")));
    let says = composition(&values).unwrap();
    assert_eq!(says.parts.iter().collect::<Vec<_>>(), ["box", "course"]);
    assert!(says.opened.is_empty() && says.relations.len() == 1);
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
    let mut parts = Parts::of(&values("goods:goods", "")).unwrap();
    parts.known.insert("elsewhere".into(), None);
    let judged = judge(
        &parts,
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
    let model = BTreeMap::from([
        (
            PARTS.to_owned(),
            json!({"rental": {}, "access": {}, "goods": {}, "other": {}, "late": {}}),
        ),
        (
            RELATIONS.to_owned(),
            json!(stated(
                "after_start rental access 60; before_end rental access 5; after_completion goods other 7; after_start rental late"
            )),
        ),
    ]);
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

/// The lock a composition with these values is published as.
fn published(parameters: BTreeMap<String, Value>) -> ModelLock {
    let lines = parameters["commitments"].as_array().unwrap();
    let mut nodes: Vec<ObligationNode> = (lines.iter())
        .map(|line| ObligationNode {
            type_uri: format!("veyndo:commitment:{}", line["commitment"].as_str().unwrap()),
            ..node(line["lineId"].as_str().unwrap())
        })
        .collect();
    nodes.extend(steps(&parameters, &nodes).unwrap());
    moments(&parameters, &mut nodes).unwrap();
    ModelLock {
        id: "m@1".into(),
        model_id: "m".into(),
        version: "1".into(),
        project_lock_digest: "p".into(),
        digest: "d".into(),
        definition: KernelModel {
            model_id: "m".into(),
            version: "1".into(),
            required_capabilities: Vec::new(),
            edges: edges(&parameters, &nodes).unwrap(),
            parameters,
            obligations: nodes,
        },
    }
}

/// The lock behind an order whose buyer takes the part at `pick` of every choice.
fn bought(published: &ModelLock, pick: usize) -> ModelLock {
    let (open, ..) = sold_with(&published.definition.parameters, &[]).unwrap();
    let within = |part: &str, line: &str| line.starts_with(&format!("{part}:"));
    let nodes = published.definition.obligations.iter();
    let lines = nodes.map(|node| node.node_key.as_str()).filter(|line| {
        !open.later.iter().any(|part| within(part, line))
            && open.choices.iter().all(|group| {
                let other =
                    |(at, part): (usize, &String)| at != pick % group.len() && within(part, line);
                !group.iter().enumerate().any(other)
            })
    });
    taken(published, &lines.collect()).unwrap()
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
        let names: Vec<&str> = LINES.split(' ').map(|one| one.split_once(':').unwrap().0).collect();
        let mut parameters = values(LINES, "");
        parameters.insert(RELATIONS.to_owned(), json!(relations));
        prop_assert_eq!(stuck(&bought(&published(parameters), pick)), Vec::<String>::new());

        let graph = RelationGraph { instances: names.iter().map(|name| (*name).to_owned()).collect(), relations };
        let begun: BTreeSet<String> = names.iter().enumerate().filter(|(at, _)| begun >> at & 1 == 1).map(|(_, name)| (*name).to_owned()).collect();
        let everything = graph.instances.clone();
        for name in &names {
            let plan = graph.reversal_plan(name).unwrap();
            let all = graph.withdrawal(&[name], &everything, &BTreeSet::new());
            prop_assert_eq!(all.withdrawn.keys().cloned().collect::<BTreeSet<_>>(), plan.cascade_reverse);
            prop_assert_eq!(all.ended.keys().cloned().collect::<BTreeSet<_>>(), plan.terminate);

            let found = graph.withdrawal(&[name], &begun, &BTreeSet::new());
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

    /// The same holds for a composition among the parts: whatever it and the one around it state, every promise gets its
    /// turn, and what is withdrawn are single parts, all of them where the inner composition is named.
    #[test]
    fn an_inner_composition_can_be_carried_out_with_what_is_around_it(within in statements(), around in statements(), pick in 0..2_usize, begun in 0..128_u32) {
        const INNER: &str = "rental:loan@excavator=r access:access=a briefing:time@excavator=b start:service=s check:service";
        const OUTER: &str = "box:rental:loan@excavator=r box:access:access=a box:briefing:time@excavator=b box:start:service=s box:check:service crane:loan@tower=c meter:use look:service";
        let (mut inner, mut outer) = (String::new(), Vec::new());
        for one in within.iter().filter(|one| !one.contains("meter")) {
            let more = format!("{inner};{one}");
            if judged(INNER, &stated(&more)).refusals.is_empty() {
                inner = more;
            }
        }
        for one in around {
            let mut words: Vec<&str> = one.split_whitespace().collect();
            for name in &mut words[1..3] {
                *name = match *name {
                    "rental" => "box",
                    "access" => "crane",
                    "meter" => "meter",
                    _ => "look",
                };
            }
            let one = words.join(" ");
            outer.extend(stated(&one));
            if !judged_with(OUTER, &inner, &outer).refusals.is_empty() {
                outer.pop();
            }
        }
        let mut parameters = values(OUTER, &inner);
        parameters.insert(RELATIONS.to_owned(), json!(outer));
        let says = composition(&parameters).unwrap();
        let lock = published(parameters);
        prop_assert_eq!(stuck(&bought(&lock, pick)), Vec::<String>::new());

        let graph = RelationGraph { instances: says.parts.union(&says.opened).cloned().collect(), relations: says.relations.clone() };
        let later: BTreeSet<String> = says.open().later.iter().flat_map(|part| says.behind(part)).map(str::to_owned).collect();
        let begun: BTreeSet<String> = says.parts.iter().enumerate().filter(|(at, _)| begun >> at & 1 == 1).map(|(_, name)| name.clone()).collect();
        for name in &graph.instances {
            let found = graph.withdrawal(&[name], &begun, &later);
            let gone: BTreeSet<&String> = found.withdrawn.keys().chain(found.ended.keys()).collect();
            prop_assert!(gone.iter().all(|part| says.parts.contains(*part)), "{:?}", found);
            let named: Vec<&str> = says.behind(name).collect();
            prop_assert!(named.iter().all(|part| found.withdrawn.get(*part) == Some(&None)), "{:?}", found);
            prop_assert!(found.ended.keys().all(|ended| begun.contains(ended)));
            // Naming the parts one by one says the same as naming the composition.
            prop_assert_eq!(&graph.withdrawal(&named, &begun, &later), &found);
        }
    }
}
