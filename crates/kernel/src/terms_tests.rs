//! Agreed terms: what a commit fixes, how a period is rated, and which changes are refused.
use super::{
    AgreementTerms, DueRule, MeteredUsage, PositionAmount, PositionPrice, PublishedPrice,
    StatedTerms, TermsChange, TermsPosition, check_published, period_begin,
};
use crate::binding::{ModelDefinition, ModelLock};
use crate::obligation_dag::{ObligationNode, ObligationState};
use crate::traits::{PolicyError, ValuationPort, VersionedPortId};
use crate::valuation::{
    ReferenceLinearValuation, SettledTaxValuation, TaxBasis, ValuationInput, ValuationOutput,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn node(key: &str, payload: Value) -> ObligationNode {
    ObligationNode {
        node_key: key.into(),
        debtor_party: "buyer".into(),
        creditor_party: "merchant".into(),
        type_uri: "test:usage".into(),
        payload,
        state: ObligationState::Pending,
        trigger_kind: "manual".into(),
    }
}

fn lock(obligations: Vec<ObligationNode>, parameters: Value) -> ModelLock {
    ModelLock {
        id: "plan@1.0.0".into(),
        model_id: "plan".into(),
        version: "1.0.0".into(),
        digest: "d".repeat(64),
        project_lock_digest: "p".repeat(64),
        definition: ModelDefinition {
            model_id: "plan".into(),
            version: "1.0.0".into(),
            obligations,
            edges: vec![],
            parameters: serde_json::from_value(parameters).unwrap(),
            required_capabilities: vec![],
        },
    }
}

fn linear() -> ReferenceLinearValuation {
    ReferenceLinearValuation::new("eval.linear", "1.0.0")
}

/// The stored output of a quote over `quantity` units at `unit_minor` and 19 percent tax.
fn quoted(rule: &dyn ValuationPort, unit_minor: i64, quantity: u64) -> Value {
    let input = ValuationInput {
        selection_key: "seat".into(),
        unit_minor,
        quantity,
        usage_units: 0,
        tax_bps: 1_900,
        currency: "EUR".into(),
        time_epoch_secs: 0,
        context: BTreeMap::new(),
    };
    let basis = rule.tax_basis(&input);
    let mut output = serde_json::to_value(rule.evaluate(input).unwrap()).unwrap();
    output["priceRule"] = json!(rule.port_id());
    output["taxBasis"] = json!(basis);
    output
}

fn agreed(obligations: Vec<ObligationNode>, parameters: Value) -> AgreementTerms {
    AgreementTerms::at_commit(
        &lock(obligations, parameters),
        &BTreeMap::new(),
        &quoted(&linear(), 500, 2),
        StatedTerms::default(),
    )
    .unwrap()
}

fn used(unit: &str, meter: &str, quantity: i64) -> MeteredUsage {
    MeteredUsage {
        unit: unit.into(),
        meter_key: meter.into(),
        quantity,
    }
}

/// Total and tax of a period per rated position.
fn totals(terms: &AgreementTerms, usage: &[MeteredUsage]) -> Result<Vec<(i64, i64)>, String> {
    terms
        .rate("2027-01", usage, &linear(), 0)
        .map(|rated| {
            rated
                .iter()
                .map(|part| (part.total_minor, part.tax_minor))
                .collect()
        })
        .map_err(|e| e.code)
}

#[test]
fn a_commit_fixes_model_rule_positions_currency_and_due_dates() {
    let terms = agreed(
        vec![
            node("pay", json!({"dueAfterSecs": 1_209_600})),
            node(
                "calls",
                json!({"tariff": {"unit": "call", "currency": "EUR", "baseMinor": 100, "minorPerUnit": 7}}),
            ),
        ],
        json!({}),
    );
    assert_eq!(terms.model.digest, "d".repeat(64));
    assert_eq!(&terms.price_rule, linear().port_id());
    assert_eq!(
        (terms.currency.code.as_str(), terms.currency.minor_digits),
        ("EUR", 2)
    );
    assert_eq!(terms.tax_basis, TaxBasis::Net);
    assert_eq!(terms.due["pay"].due_at(1_000), 1_210_600);
    let keys: Vec<_> = terms.positions.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["seat", "calls"]);
    assert_eq!(
        terms.positions[0].price,
        PositionPrice::Amount(PositionAmount {
            unit_minor: 500,
            quantity: 2,
            total_minor: 1_190,
            tax_minor: 190,
        })
    );
    // The stored form reads back unchanged and says what it means.
    let stored = serde_json::to_value(&terms).unwrap();
    assert_eq!(
        stored["positions"][1],
        json!({"key": "calls", "taxBps": 1900,
               "tariff": {"unit": "call", "baseMinor": 100, "includedUnits": 0, "minorPerUnit": 7}})
    );
    assert_eq!(
        serde_json::from_value::<AgreementTerms>(stored).unwrap(),
        terms
    );
}

#[test]
fn a_published_price_per_unit_is_the_tariff_of_metered_usage() {
    let terms = agreed(vec![node("access", json!({}))], json!({"unitMinor": 9_999}));
    // The agreed price counts, not the one the model shows.
    assert_eq!(
        totals(&terms, &[used("call", "calls", 3)]),
        Ok(vec![(1_785, 285)])
    );
    let without = agreed(vec![node("access", json!({}))], json!({}));
    assert!(!without.has_tariff());
    assert_eq!(
        totals(&without, &[used("call", "calls", 3)]),
        Err("conflict".into())
    );
}

#[test]
fn a_commit_needs_the_rule_of_its_quote_and_one_currency() {
    let mut quote = quoted(&linear(), 500, 1);
    let tariff = json!({"tariff": {"currency": "USD", "minorPerUnit": 7}});
    let commit = |obligations, quote: &Value| {
        AgreementTerms::at_commit(
            &lock(obligations, json!({})),
            &BTreeMap::new(),
            quote,
            StatedTerms::default(),
        )
        .map_err(|e| e.code)
    };
    assert_eq!(
        commit(vec![node("calls", tariff)], &quote).unwrap_err(),
        "conflict"
    );
    quote.as_object_mut().unwrap().remove("priceRule");
    assert_eq!(commit(vec![], &quote).unwrap_err(), "conflict");
}

#[test]
fn a_tariff_bills_base_included_units_and_cap() {
    let terms = agreed(
        vec![node(
            "calls",
            json!({"tariff": {"baseMinor": 1_000, "includedUnits": 10, "minorPerUnit": 50, "capMinor": 3_000}}),
        )],
        json!({}),
    );
    let net = |units| {
        totals(&terms, &[used("call", "calls", units)]).map(|parts| parts[0].0 - parts[0].1)
    };
    assert_eq!(net(0), Ok(1_000));
    assert_eq!(net(10), Ok(1_000));
    assert_eq!(net(12), Ok(1_100));
    assert_eq!(net(10_000), Ok(3_000));
    // Tax comes on top of net terms, from the agreed rate.
    assert_eq!(
        totals(&terms, &[used("call", "calls", 12)]),
        Ok(vec![(1_309, 209)])
    );
    // No reading at all still owes the base fee.
    assert_eq!(totals(&terms, &[]), Ok(vec![(1_190, 190)]));
}

/// A shop's own rule: it charges every amount at this many percent of itself.
struct Percent(ReferenceLinearValuation, i64);

impl ValuationPort for Percent {
    fn port_id(&self) -> &VersionedPortId {
        self.0.port_id()
    }

    fn evaluate(&self, mut input: ValuationInput) -> Result<ValuationOutput, PolicyError> {
        input.unit_minor = input.unit_minor * self.1 / 100;
        self.0.evaluate(input)
    }
}

#[test]
fn a_period_never_costs_more_than_its_cap_whatever_the_rule_adds() {
    let terms = agreed(
        vec![node(
            "calls",
            json!({"tariff": {"minorPerUnit": 50, "capMinor": 3_000}}),
        )],
        json!({}),
    );
    for percent in [100, 170, 60] {
        let rated = terms
            .rate(
                "2027-01",
                &[used("call", "calls", 10_000)],
                &Percent(linear(), percent),
                0,
            )
            .unwrap();
        // The cap is owed in full and taxed at the agreed rate.
        let owed = (rated[0].total_minor, rated[0].tax_minor);
        assert_eq!(owed, (3_570, 570), "{percent}");
    }
}

#[test]
fn every_unit_has_exactly_one_tariff() {
    let tariff = |unit: &str, price: i64| json!({"tariff": {"unit": unit, "minorPerUnit": price}});
    let terms = agreed(
        vec![
            node("calls", tariff("call", 100)),
            node("storage", tariff("gb", 200)),
            node("archive", tariff("gb", 20)),
        ],
        json!({}),
    );
    assert_eq!(
        totals(&terms, &[used("call", "x", 1), used("gb", "archive", 10)]),
        Ok(vec![(119, 19), (238, 38)])
    );
    // Each meter that names its line is billed with the tariff of that line, also in one period.
    let both = [used("gb", "archive", 10), used("gb", "storage", 10)];
    assert_eq!(totals(&terms, &both), Ok(vec![(238, 38), (2_380, 380)]));
    // A meter that names no line is not billed with the tariff of another meter.
    let unnamed = vec![used("gb", "archive", 10), used("gb", "x", 1)];
    for refused in [
        unnamed,
        vec![used("gb", "x", 1)],
        vec![used("seat", "x", 1)],
        vec![],
    ] {
        assert_eq!(totals(&terms, &refused), Err("conflict".into()));
    }
    let unitless = agreed(
        vec![node("calls", json!({"tariff": {"minorPerUnit": 1}}))],
        json!({}),
    );
    assert_eq!(
        totals(&unitless, &[used("call", "a", 1), used("gb", "b", 1)]),
        Err("conflict".into())
    );
}

#[test]
fn a_period_uses_the_agreed_rule_and_tax_basis_or_none() {
    let mut terms = agreed(
        vec![node("calls", json!({"tariff": {"minorPerUnit": 119}}))],
        json!({}),
    );
    let usage = [used("call", "calls", 10)];
    let other = ReferenceLinearValuation::new("eval.linear", "2.0.0");
    assert_eq!(
        terms.rate("2027-01", &usage, &other, 0).unwrap_err().code,
        "conflict"
    );
    terms.tax_basis = TaxBasis::Gross;
    // A rule that adds tax cannot price amounts that already contain it.
    assert_eq!(totals(&terms, &usage), Err("conflict".into()));
    let settled = SettledTaxValuation::new();
    terms.price_rule = settled.port_id().clone();
    let rated = terms.rate("2027-01", &usage, &settled, 0).unwrap();
    assert_eq!((rated[0].total_minor, rated[0].tax_minor), (1_190, 190));
}

#[test]
fn models_publish_only_tariffs_and_due_rules_that_can_be_agreed() {
    for refused in [
        json!({"tariff": {"minorPerUnit": -1}}),
        json!({"tariff": {"baseMinor": 5}}),
        json!({"tariff": {"minorPerUnit": 1, "discount": 2}}),
        json!({"tariff": {"minorPerUnit": 1, "unit": " "}}),
        json!({"dueAfterSecs": -1}),
        json!({"dueAfterSecs": "14 days"}),
        // PostgreSQL has no such date, so nobody could commit on this model.
        json!({"dueAfterSecs": 9_000_000_000_000_000_000_i64}),
    ] {
        assert!(check_published(&[node("calls", refused)]).is_err());
    }
    assert!(check_published(&[node("calls", json!({"tariff": null}))]).is_ok());
}

#[test]
fn a_change_keeps_model_currency_and_what_it_does_not_name() {
    let terms = agreed(
        vec![node("calls", json!({"tariff": {"minorPerUnit": 7}}))],
        json!({}),
    );
    let apply = |raw: Value| {
        TermsChange::parse(&raw).and_then(|change| {
            AgreementTerms::changed(
                Some(&terms),
                terms.model.clone(),
                Some(terms.price_rule.clone()),
                &change,
            )
        })
    };
    let cheaper = apply(
        json!({"positions": [{"key": "calls", "taxBps": 1900, "tariff": {"minorPerUnit": 5}}]}),
    )
    .unwrap();
    assert_eq!(
        (&cheaper.model, &cheaper.currency),
        (&terms.model, &terms.currency)
    );
    assert_eq!(
        totals(&cheaper, &[used("call", "x", 100)]),
        Ok(vec![(595, 95)])
    );
    for refused in [
        json!({}),
        json!({"positions": []}),
        json!({"model": {"id": "other"}}),
        json!({"currency": {"code": "USD", "minorDigits": 2}}),
        json!({"positions": [{"key": "calls", "tariff": {"minorPerUnit": -5}}]}),
        json!({"positions": [{"key": "calls", "discount": 1, "tariff": {"minorPerUnit": 5}}]}),
        json!({"positions": [{"key": "calls"}]}),
        json!({"positions": [{"key": "a", "tariff": {"minorPerUnit": 5}}, {"key": "a", "tariff": {"minorPerUnit": 6}}]}),
        json!({"positions": [{"key": "calls", "taxBps": 10_001, "tariff": {"minorPerUnit": 5}}]}),
    ] {
        assert_eq!(
            apply(refused.clone()).unwrap_err().code,
            "validation_error",
            "{refused}"
        );
    }
    // An agreement without terms needs all of them.
    let first = |raw: Value| {
        AgreementTerms::changed(
            None,
            terms.model.clone(),
            Some(terms.price_rule.clone()),
            &TermsChange::parse(&raw).unwrap(),
        )
    };
    let positions = json!([{"key": "calls", "tariff": {"minorPerUnit": 5}}]);
    assert!(first(json!({"positions": positions})).is_err());
    assert!(
        first(json!({"positions": positions, "currency": {"code": "EUR", "minorDigits": 2}}))
            .is_ok()
    );
}

#[test]
fn calendar_periods_begin_where_the_calendar_says() {
    for (key, begin) in [
        ("1970", 0),
        ("1970-01-02", 86_400),
        ("2027-01", 1_798_761_600),
        ("subscription-9:2027-01", 1_798_761_600),
        ("2027-Q1", 1_798_761_600),
        ("2027-Q2", 1_806_537_600),
        ("2028-02-29", 1_835_395_200),
        ("2028-03-01", 1_835_481_600),
        // ISO week 1 of 2027 begins on Monday, 4 January; week 1 of 2026 on 29 December 2025.
        ("2027-W01", 1_799_020_800),
        ("2026-W01", 1_766_966_400),
    ] {
        assert_eq!(period_begin(key), Some(begin), "{key}");
    }
    for open in [
        "p1",
        "2027-13",
        "2027-Q5",
        "2027-1",
        "20271",
        "2027-01-01-x",
        "",
    ] {
        assert_eq!(period_begin(open), None, "{open}");
    }
}

#[test]
fn a_tariff_shares_the_tax_of_its_line_and_keeps_its_own_basis() {
    let line = |key: &str, tax_bps: u32| TermsPosition {
        key: key.into(),
        tax_bps,
        price: PositionPrice::Amount(PositionAmount {
            unit_minor: 100,
            quantity: 1,
            total_minor: 107,
            tax_minor: 7,
        }),
    };
    let rule = SettledTaxValuation::new();
    let terms = AgreementTerms::at_commit(
        &lock(
            vec![node(
                "meter",
                json!({"dueAfterSecs": 60, "tariff": {"unit": "call", "taxBasis": "gross", "minorPerUnit": 107}}),
            )],
            json!({}),
        ),
        &BTreeMap::new(),
        &quoted(&rule, 100, 1),
        StatedTerms {
            positions: vec![line("goods", 1_900), line("meter", 700)],
            tax_basis: Some(TaxBasis::Net),
            due: BTreeMap::from([("meter".to_string(), DueRule::AfterSecs(0))]),
            ..StatedTerms::default()
        },
    )
    .unwrap();
    // The model publishes when the obligation is due; what the caller states does not replace it.
    assert_eq!(terms.due["meter"], DueRule::AfterSecs(60));
    let rated = terms
        .rate("2027-01", &[used("call", "calls", 10)], &rule, 0)
        .unwrap();
    assert_eq!((rated[0].total_minor, rated[0].tax_minor), (1_070, 70));
    // A rule that only adds tax on top cannot price amounts that contain it: nobody can agree on that.
    let linear_terms = AgreementTerms {
        price_rule: linear().port_id().clone(),
        ..terms
    };
    assert_eq!(
        linear_terms.validate().unwrap_err().code,
        "validation_error"
    );
    let refused = linear_terms.rate("2027-01", &[used("call", "calls", 10)], &linear(), 0);
    assert_eq!(refused.unwrap_err().code, "conflict");
}

#[test]
fn a_model_publishes_unit_price_currency_and_tax() {
    let priced = |obligations, parameters| PublishedPrice::of(&lock(obligations, parameters));
    assert_eq!(
        priced(
            vec![],
            json!({"unitMinor": {"amountMinor": 500, "currency": "USD"}, "taxBps": 700})
        ),
        Ok(PublishedPrice {
            unit_minor: 500,
            tax_bps: 700,
            currency: Some("USD".into()),
        })
    );
    let tariff = json!({"tariff": {"currency": "CHF", "minorPerUnit": 2}});
    assert_eq!(
        priced(vec![node("calls", tariff)], json!({"currency": "EUR"}))
            .unwrap()
            .currency,
        Some("CHF".into())
    );
    assert_eq!(priced(vec![], json!({})), Ok(PublishedPrice::default()));
}

#[test]
fn a_meter_reading_service_bills_its_base_fee_and_every_reading_beyond_the_included() {
    let tariff = json!({"tariff": {
        "unit": "reading", "taxBasis": "gross", "baseMinor": 2_900, "includedUnits": 1_000, "minorPerUnit": 2,
    }});
    let nodes = vec![node("usage-meter", tariff)];
    let rule = SettledTaxValuation::new();
    let commit = |rule: &dyn ValuationPort| {
        AgreementTerms::at_commit(
            &lock(nodes.clone(), json!({})),
            &BTreeMap::new(),
            &quoted(rule, 500, 2),
            StatedTerms::default(),
        )
    };
    // The amounts include tax, so a rule that only adds it is refused when the agreement is made.
    assert_eq!(commit(&linear()).unwrap_err().code, "validation_error");
    let terms = commit(&rule).unwrap();
    let bill = |units: i64| {
        terms
            .rate(
                "2027-01",
                &[used("reading", "usage-meter", units)],
                &rule,
                0,
            )
            .map(|rated| (rated[0].billable_units, rated[0].total_minor))
    };
    assert_eq!(bill(1_000), Ok((0, 2_900)));
    assert_eq!(bill(1_300), Ok((300, 3_500)));
}
