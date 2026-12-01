//! Risk decisions without I/O: the merchant's risk policy and its validation, the signals snapshot as Rule Builder facts, rule hits through the native rule evaluator, the strictest-wins combination of provider verdicts, rules and score thresholds with a safe default for failed providers, and the money action a decline asks for.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad};

/// The decisions a risk assessment can reach, ordered from the most to the least permissive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Approve,
    Review,
    Decline,
}

impl Decision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Review => "review",
            Self::Decline => "decline",
        }
    }
    pub fn parse(v: &str) -> Option<Self> {
        match v {
            "approve" => Some(Self::Approve),
            "review" => Some(Self::Review),
            "decline" => Some(Self::Decline),
            _ => None,
        }
    }
}

/// The score thresholds (0..=100) at which a score alone asks for review or decline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Thresholds {
    pub review: u8,
    pub decline: u8,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            review: 65,
            decline: 90,
        }
    }
}

/// One merchant rule: a native Rule Builder condition and the decision it asks for when it matches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    /// Localized display name, keyed by content language.
    #[serde(default)]
    pub name: BTreeMap<String, String>,
    #[serde(default = "yes")]
    pub active: bool,
    /// A Rule Builder condition tree (`{type, config}`) over the risk facts.
    pub condition: Value,
    pub decision: Decision,
    /// The stable reason code the assessment records when the rule matches.
    pub reason: String,
}

fn yes() -> bool {
    true
}

/// The shop's risk policy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    #[serde(default)]
    pub enabled: bool,
    /// Installed risk provider apps, consulted in this order.
    #[serde(default)]
    pub providers: Vec<String>,
    /// Signals a payment provider reports on its receipts (for example Stripe Radar) take part.
    #[serde(default = "yes")]
    pub payment_signals: bool,
    #[serde(default)]
    pub thresholds: Thresholds,
    /// What a failed or unavailable source counts as; never `approve`.
    #[serde(default = "review")]
    pub failure: Decision,
    /// The window of the velocity counts, in hours.
    #[serde(default = "day")]
    pub velocity_hours: u16,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

fn review() -> Decision {
    Decision::Review
}

fn day() -> u16 {
    24
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            enabled: false,
            providers: vec![],
            payment_signals: true,
            thresholds: Thresholds::default(),
            failure: Decision::Review,
            velocity_hours: 24,
            rules: vec![],
        }
    }
}

/// The Rule Builder condition types a risk rule may use: containers and the conditions whose facts the risk snapshot provides.
pub const CONDITIONS: &[&str] = &[
    "andContainer",
    "orContainer",
    "xorContainer",
    "notContainer",
    "alwaysValid",
    "orderCustomField",
    "cartCartAmount",
    "customerLoggedIn",
    "customerIsGuest",
    "customerDifferentAddresses",
    "customerBillingCountry",
    "customerShippingCountry",
];

/// The risk signals a rule reads through `orderCustomField`, with their custom field types.
pub const SIGNALS: &[(&str, &str)] = &[
    ("risk_agent_present", "bool"),
    ("risk_agent_verified", "bool"),
    ("risk_mandate_present", "bool"),
    ("risk_credential_present", "bool"),
    ("risk_agent_linked", "bool"),
    ("risk_device_present", "bool"),
    ("risk_address_mismatch", "bool"),
    ("risk_score", "int"),
    ("risk_account_age_days", "int"),
    ("risk_velocity_agent", "int"),
    ("risk_velocity_instrument", "int"),
    ("risk_velocity_customer", "int"),
    ("risk_prior_chargebacks", "int"),
    ("risk_provider_decision", "text"),
];

/// A stable code: lower-case letters, digits, `_`, `.` and `-`, at most 64 characters.
pub fn code(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

/// An app identifier as the package registry accepts it.
fn app_id(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

impl Policy {
    /// Checks bounds, the safe default and every rule against the native Rule Builder grammar.
    pub fn validate(&self) -> Result<()> {
        if self.providers.len() > 4
            || self.providers.iter().any(|p| !app_id(p))
            || self
                .providers
                .iter()
                .enumerate()
                .any(|(i, p)| self.providers[..i].contains(p))
        {
            return Err(bad("At most four distinct risk provider apps"));
        }
        if self.failure == Decision::Approve {
            return Err(bad("A failed risk source must count as review or decline"));
        }
        let t = &self.thresholds;
        if t.review == 0 || t.review > 100 || t.decline > 100 || t.decline < t.review {
            return Err(bad("Score thresholds need 1 <= review <= decline <= 100"));
        }
        if !(1..=720).contains(&self.velocity_hours) {
            return Err(bad("Velocity window must be 1..720 hours"));
        }
        if self.rules.len() > 50 {
            return Err(bad("At most 50 risk rules"));
        }
        for (i, r) in self.rules.iter().enumerate() {
            if !code(&r.id) || self.rules[..i].iter().any(|o| o.id == r.id) {
                return Err(bad("Risk rule IDs must be unique codes"));
            }
            if !code(&r.reason) {
                return Err(bad("Risk rule reason must be a code"));
            }
            if r.name.len() > 16
                || r.name
                    .iter()
                    .any(|(k, v)| k.len() > 16 || v.is_empty() || v.len() > 200)
            {
                return Err(bad("Invalid risk rule name"));
            }
            condition(&r.condition, 0)?;
        }
        Ok(())
    }
}

/// One Rule Builder condition node as the native grammar writes it: `{type, config}`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Node {
    #[serde(rename = "type", deserialize_with = "lenient")]
    kind: String,
    config: Value,
}

/// The parts of a node's configuration the risk validation reads.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct NodeConfig {
    #[serde(deserialize_with = "lenient")]
    rendered_field: RenderedField,
    #[serde(deserialize_with = "lenient")]
    children: Vec<Value>,
}

/// The custom field a node compares.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RenderedField {
    #[serde(deserialize_with = "lenient")]
    name: String,
    #[serde(rename = "type", deserialize_with = "lenient")]
    kind: String,
}

/// One condition node: an allowed type, risk signals only in custom fields, and the native grammar's own validation.
fn condition(v: &Value, depth: usize) -> Result<()> {
    let node: Node = view(v);
    if depth > 6 || !CONDITIONS.contains(&node.kind.as_str()) {
        return Err(bad(
            "Risk rules use containers and the risk, amount, customer and country conditions",
        ));
    }
    let config: NodeConfig = view(&node.config);
    if node.kind == "orderCustomField"
        && !SIGNALS
            .iter()
            .any(|(n, k)| *n == config.rendered_field.name && *k == config.rendered_field.kind)
    {
        return Err(bad("Unknown risk signal"));
    }
    for c in &config.children {
        condition(c, depth + 1)?;
    }
    veyndo_automation::rules::validate(&node.kind, &node.config, 0).map_err(bad)
}

/// What the risk snapshot knows about the buyer, the addresses, the device and the agent at checkout.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Signals {
    pub logged_in: bool,
    pub account_age_days: Option<i64>,
    pub billing_country: Option<String>,
    pub shipping_country: Option<String>,
    pub different_addresses: bool,
    /// The opaque device or session reference the storefront collected (for example a fraud provider's beacon ID).
    pub device_session: Option<String>,
    pub agent: AgentSignals,
}

/// The agent side of a purchase, as the protocol adapters presented it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentSignals {
    pub present: bool,
    pub verified: bool,
    pub agent_id: Option<String>,
    pub scheme: Option<String>,
    pub protocol: Option<String>,
    pub mandate: bool,
    pub credential: bool,
    pub credential_kind: Option<String>,
    pub linked: bool,
}

/// Velocity counts: earlier assessments with the same key inside the policy window; `chargebacks` counts every earlier chargeback of the same customer or instrument.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Velocity {
    pub agent: i64,
    pub instrument: i64,
    pub customer: i64,
    pub chargebacks: i64,
}

/// One source's verdict: a risk provider app, or the payment provider's receipt signals.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Verdict {
    /// `app:<id>` for a risk provider, `payment:<provider>` for receipt signals.
    pub source: String,
    pub score: Option<u8>,
    pub decision: Option<Decision>,
    pub reasons: Vec<String>,
    pub reference: Option<String>,
    pub guarantee: Option<Guarantee>,
    /// The source could not be reached or answered something Core cannot accept.
    pub failed: bool,
    pub error: Option<String>,
}

/// A provider's chargeback guarantee for an approved order, in exact minor units of the payment currency.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Guarantee {
    pub source: String,
    pub amount_minor: i64,
    pub currency: String,
    pub reference: Option<String>,
}

/// The Rule Builder facts of an assessment; amounts in major units as Rule Builder compares them.
pub fn facts(
    s: &Signals,
    v: &Velocity,
    (amount_minor, scale): (i64, i16),
    score: Option<u8>,
    provider: Option<Decision>,
) -> Value {
    let total = amount_minor as f64 / 10f64.powi(i32::from(scale));
    json!({
        "price": {"totalPrice": total},
        "customer": {"loggedIn": s.logged_in, "guest": !s.logged_in, "differentAddresses": s.different_addresses},
        "billing": {"country": s.billing_country},
        "shipping": {"country": s.shipping_country},
        "order": {"customFields": {
            "risk_agent_present": s.agent.present,
            "risk_agent_verified": s.agent.verified,
            "risk_mandate_present": s.agent.mandate,
            "risk_credential_present": s.agent.credential,
            "risk_agent_linked": s.agent.linked,
            "risk_device_present": s.device_session.is_some(),
            "risk_address_mismatch": s.billing_country.is_some() && s.shipping_country.is_some() && s.billing_country != s.shipping_country,
            "risk_score": score.map(i64::from).unwrap_or(0),
            "risk_account_age_days": s.account_age_days.unwrap_or(0),
            "risk_velocity_agent": v.agent,
            "risk_velocity_instrument": v.instrument,
            "risk_velocity_customer": v.customer,
            "risk_prior_chargebacks": v.chargebacks,
            "risk_provider_decision": provider.map_or("none", Decision::as_str),
        }}
    })
}

/// One matched rule: its decision and reason; a rule that cannot be evaluated counts as the policy's safe default.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub decision: Decision,
    pub reason: String,
}

/// The active rules that match the facts, through the native Rule Builder evaluator.
pub fn hits(p: &Policy, facts: &Value) -> Vec<Hit> {
    p.rules
        .iter()
        .filter(|r| r.active)
        .filter_map(|r| {
            let node: Node = view(&r.condition);
            match veyndo_automation::rules::evaluate(&node.kind, &node.config, facts) {
                Ok(true) => Some(Hit {
                    decision: r.decision,
                    reason: format!("rule:{}", r.reason),
                }),
                Ok(false) => None,
                // A rule Core cannot evaluate never lets an order pass unexamined.
                Err(_) => Some(Hit {
                    decision: p.failure,
                    reason: format!("rule_unavailable:{}", r.id),
                }),
            }
        })
        .collect()
}

/// The combined result of an assessment.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub score: u8,
    pub decision: Decision,
    pub reasons: Vec<String>,
    pub guarantee: Option<Guarantee>,
}

/// The highest score any source reported; 0 without scores.
pub fn score(verdicts: &[Verdict]) -> u8 {
    verdicts
        .iter()
        .filter(|v| !v.failed)
        .filter_map(|v| v.score)
        .max()
        .unwrap_or(0)
}

/// The strictest decision a provider stated, if any.
pub fn provider_decision(verdicts: &[Verdict]) -> Option<Decision> {
    verdicts
        .iter()
        .filter(|v| !v.failed)
        .filter_map(|v| v.decision)
        .max()
}

/// Strictest wins: provider decisions, rule hits, the score thresholds and, for every failed source, the safe default.
pub fn combine(p: &Policy, verdicts: &[Verdict], hits: &[Hit]) -> Outcome {
    let score = score(verdicts);
    let mut decision = Decision::Approve;
    let mut reasons = vec![];
    for v in verdicts {
        if v.failed {
            decision = decision.max(p.failure);
            reasons.push(format!("source_failed:{}", v.source));
            continue;
        }
        if let Some(d) = v.decision {
            decision = decision.max(d);
            if d != Decision::Approve {
                reasons.push(format!("{}:{}", v.source, d.as_str()));
            }
        }
        for r in v.reasons.iter().take(8) {
            reasons.push(format!("{}:{}", v.source, r));
        }
    }
    if score >= p.thresholds.decline {
        decision = Decision::Decline;
        reasons.push("score_decline".into());
    } else if score >= p.thresholds.review {
        decision = decision.max(Decision::Review);
        reasons.push("score_review".into());
    }
    for h in hits {
        decision = decision.max(h.decision);
        reasons.push(h.reason.clone());
    }
    reasons.dedup();
    reasons.truncate(64);
    // A guarantee covers an approved order; its provider must itself have approved.
    let guarantee = verdicts
        .iter()
        .filter(|v| !v.failed && v.decision == Some(Decision::Approve))
        .find_map(|v| v.guarantee.clone());
    Outcome {
        score,
        decision,
        reasons,
        guarantee,
    }
}

/// The money action a decline asks for in the payment's current state, and the operation that performs it.
pub fn decline_action(state: &str) -> Option<&'static str> {
    match state {
        "pending" | "ready" | "approved" => Some("cancel"),
        "authorized" => Some("void"),
        "captured" | "partially_captured" | "partially_refunded" | "captured_late" => {
            Some("refund")
        }
        _ => None,
    }
}

/// A risk provider's answer to `assess`, as it arrives.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    api_version: Value,
    provider: Value,
    tenant: Value,
    assessment_id: Value,
    score: Value,
    decision: Value,
    reasons: Value,
    reference: Value,
    guarantee: Option<AnswerGuarantee>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AnswerGuarantee {
    guaranteed: Value,
    amount_minor: Value,
    currency: Value,
    reference: Value,
}

/// The identity a risk answer must echo and the money a guarantee may cover.
pub struct Expect<'a> {
    pub provider: &'a str,
    pub tenant: &'a str,
    pub assessment: &'a str,
    pub amount_minor: i64,
    pub currency: &'a str,
}

/// A bounded opaque provider reference.
pub fn reference(v: &Value) -> Result<Option<String>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s)
            if !s.is_empty()
                && s.len() <= 200
                && s.bytes().all(|b| b.is_ascii_graphic() && b != b'"') =>
        {
            Ok(Some(s.clone()))
        }
        _ => Err(bad("Invalid risk reference")),
    }
}

fn reasons(v: &Value) -> Result<Vec<String>> {
    match v {
        Value::Null => Ok(vec![]),
        Value::Array(a) if a.len() <= 20 => a
            .iter()
            .map(|r| {
                r.as_str()
                    .filter(|r| code(r))
                    .map(str::to_owned)
                    .ok_or(bad("Risk reasons must be codes"))
            })
            .collect(),
        _ => Err(bad("Risk reasons must be codes")),
    }
}

fn score_of(v: &Value) -> Result<Option<u8>> {
    match v {
        Value::Null => Ok(None),
        v => v
            .as_u64()
            .filter(|s| *s <= 100)
            .map(|s| Some(s as u8))
            .ok_or(bad("Risk score must be an integer 0..100")),
    }
}

/// Checks a risk provider's `assess` answer: exact identity echo, bounded score/reasons and a guarantee within the payment.
pub fn verdict(e: &Expect<'_>, v: &Value) -> Result<Verdict> {
    let a: Answer = serde_json::from_value(v.clone()).map_err(|_| bad("Invalid risk answer"))?;
    if a.api_version != "1"
        || a.provider != e.provider
        || a.tenant != e.tenant
        || a.assessment_id != e.assessment
    {
        return Err(bad("Risk answer identity mismatch"));
    }
    let decision = match a.decision.as_str() {
        Some(d) => Some(Decision::parse(d).ok_or(bad("Unknown risk decision"))?),
        None => None,
    };
    let score = score_of(&a.score)?;
    if decision.is_none() && score.is_none() {
        return Err(bad("Risk answer needs a score or a decision"));
    }
    let guarantee = match a.guarantee {
        Some(g) if g.guaranteed == true => {
            let amount = g
                .amount_minor
                .as_i64()
                .filter(|m| *m > 0 && *m <= e.amount_minor)
                .ok_or(bad("Guarantee must cover 1..the payment amount"))?;
            if g.currency != e.currency || decision != Some(Decision::Approve) {
                return Err(bad(
                    "A guarantee covers an approved order in the payment currency",
                ));
            }
            Some(Guarantee {
                source: format!("app:{}", e.provider),
                amount_minor: amount,
                currency: e.currency.into(),
                reference: reference(&g.reference)?,
            })
        }
        _ => None,
    };
    Ok(Verdict {
        source: format!("app:{}", e.provider),
        score,
        decision,
        reasons: reasons(&a.reasons)?,
        reference: reference(&a.reference)?,
        guarantee,
        failed: false,
        error: None,
    })
}

/// The `risk` object a payment provider may add to any receipt (for example Stripe Radar's outcome).
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReceiptRisk {
    score: Value,
    decision: Value,
    reasons: Value,
    reference: Value,
    instrument_fingerprint: Value,
}

/// The payment provider's receipt signals and the instrument fingerprint they carry; `None` without a `risk` object.
pub fn receipt_signals(
    provider: &str,
    receipt: &Value,
) -> Result<Option<(Verdict, Option<String>)>> {
    let Some(raw) = receipt.get("risk").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let r: ReceiptRisk =
        serde_json::from_value(raw.clone()).map_err(|_| bad("Invalid receipt risk signals"))?;
    let decision = match r.decision.as_str() {
        Some(d) => Some(Decision::parse(d).ok_or(bad("Unknown risk decision"))?),
        None => None,
    };
    let fingerprint = reference(&r.instrument_fingerprint)?;
    Ok(Some((
        Verdict {
            source: format!("payment:{provider}"),
            score: score_of(&r.score)?,
            decision,
            reasons: reasons(&r.reasons)?,
            reference: reference(&r.reference)?,
            guarantee: None,
            failed: false,
            error: None,
        },
        fingerprint,
    )))
}

/// A failed source: unreachable, refused or an answer Core cannot accept.
pub fn failed(source: &str, error: &str) -> Verdict {
    Verdict {
        source: source.into(),
        failed: true,
        error: Some(error.chars().take(200).collect()),
        ..Verdict::default()
    }
}

/// Whether fulfillment must wait: no decision yet, an open review or a decline.
pub fn holds(status: &str, decision: Option<&str>) -> bool {
    status != "decided" || decision != Some("approve")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &str, condition: Value, decision: Decision) -> Rule {
        Rule {
            id: id.into(),
            name: BTreeMap::new(),
            active: true,
            condition,
            decision,
            reason: id.into(),
        }
    }

    fn signal(name: &str, kind: &str, op: &str, value: Value) -> Value {
        json!({"type":"orderCustomField","config":{"renderedField":{"name":name,"type":kind},"operator":op,"renderedFieldValue":value}})
    }

    fn unverified_over_100() -> Value {
        json!({"type":"andContainer","config":{"children":[
            signal("risk_agent_present", "bool", "=", json!(true)),
            signal("risk_agent_verified", "bool", "=", json!(false)),
            {"type":"cartCartAmount","config":{"operator":">","amount":100}}
        ]}})
    }

    fn agent(verified: bool, mandate: bool) -> Signals {
        Signals {
            agent: AgentSignals {
                present: true,
                verified,
                mandate,
                credential: true,
                ..AgentSignals::default()
            },
            ..Signals::default()
        }
    }

    #[test]
    fn agent_rules_run_through_the_native_rule_builder() {
        let p = Policy {
            rules: vec![
                rule(
                    "unverified_over_limit",
                    unverified_over_100(),
                    Decision::Review,
                ),
                rule(
                    "mandate_missing",
                    json!({"type":"andContainer","config":{"children":[
                        signal("risk_credential_present", "bool", "=", json!(true)),
                        signal("risk_mandate_present", "bool", "=", json!(false))
                    ]}}),
                    Decision::Decline,
                ),
                rule(
                    "agent_velocity",
                    signal("risk_velocity_agent", "int", ">=", json!(3)),
                    Decision::Review,
                ),
            ],
            ..Policy::default()
        };
        p.validate().unwrap();
        let v = Velocity::default();
        // 150.00 EUR from an unverified agent with a mandate: review, not decline.
        let f = facts(&agent(false, true), &v, (15000, 2), None, None);
        let h = hits(&p, &f);
        assert_eq!(combine(&p, &[], &h).decision, Decision::Review);
        // The same agent at 99.99 EUR passes.
        let f = facts(&agent(false, true), &v, (9999, 2), None, None);
        assert_eq!(combine(&p, &[], &hits(&p, &f)).decision, Decision::Approve);
        // A verified agent that pays with a credential but no mandate is declined.
        let f = facts(&agent(true, false), &v, (500, 2), None, None);
        let o = combine(&p, &[], &hits(&p, &f));
        assert_eq!(o.decision, Decision::Decline);
        assert!(o.reasons.contains(&"rule:mandate_missing".to_string()));
        // Velocity per agent.
        let busy = Velocity {
            agent: 3,
            ..Velocity::default()
        };
        let f = facts(&agent(true, true), &busy, (500, 2), None, None);
        assert_eq!(combine(&p, &[], &hits(&p, &f)).decision, Decision::Review);
        // Without an agent none of the agent rules match.
        let f = facts(&Signals::default(), &v, (50000, 2), None, None);
        assert_eq!(combine(&p, &[], &hits(&p, &f)).decision, Decision::Approve);
    }

    #[test]
    fn amounts_follow_the_currency_scale() {
        let p = Policy {
            rules: vec![rule("over_limit", unverified_over_100(), Decision::Review)],
            ..Policy::default()
        };
        // 101 JPY (scale 0) is over 100, 101 KWD fils (scale 3) is 0.101.
        let f = facts(
            &agent(false, true),
            &Velocity::default(),
            (101, 0),
            None,
            None,
        );
        assert_eq!(hits(&p, &f).len(), 1);
        let f = facts(
            &agent(false, true),
            &Velocity::default(),
            (101, 3),
            None,
            None,
        );
        assert!(hits(&p, &f).is_empty());
    }

    #[test]
    fn strictest_source_wins_and_failures_never_approve() {
        let p = Policy::default();
        let ok = Verdict {
            source: "app:shield".into(),
            score: Some(10),
            decision: Some(Decision::Approve),
            ..Verdict::default()
        };
        assert_eq!(
            combine(&p, std::slice::from_ref(&ok), &[]).decision,
            Decision::Approve
        );
        let down = failed("app:shield", "timeout");
        let o = combine(&p, std::slice::from_ref(&down), &[]);
        assert_eq!(o.decision, Decision::Review);
        assert!(o.reasons.contains(&"source_failed:app:shield".into()));
        let strict = Policy {
            failure: Decision::Decline,
            ..Policy::default()
        };
        assert_eq!(combine(&strict, &[down], &[]).decision, Decision::Decline);
        let radar = Verdict {
            source: "payment:stripe".into(),
            score: Some(70),
            ..Verdict::default()
        };
        assert_eq!(
            combine(&p, &[ok.clone(), radar.clone()], &[]).decision,
            Decision::Review
        );
        let high = Verdict {
            score: Some(95),
            ..radar
        };
        assert_eq!(combine(&p, &[ok, high], &[]).decision, Decision::Decline);
        let bad_policy = Policy {
            failure: Decision::Approve,
            ..Policy::default()
        };
        assert!(bad_policy.validate().is_err());
    }

    #[test]
    fn a_guarantee_needs_the_providers_own_approval_and_the_payment_currency() {
        let e = Expect {
            provider: "shield",
            tenant: "shop",
            assessment: "r1",
            amount_minor: 5000,
            currency: "EUR",
        };
        let base = json!({"apiVersion":"1","provider":"shield","tenant":"shop","assessmentId":"r1","score":5,"decision":"approve","reasons":["trusted_device"],"reference":"case-1","guarantee":{"guaranteed":true,"amountMinor":5000,"currency":"EUR","reference":"g-1"}});
        let v = verdict(&e, &base).unwrap();
        assert_eq!(v.guarantee.as_ref().unwrap().amount_minor, 5000);
        let o = combine(&Policy::default(), &[v], &[]);
        assert!(o.guarantee.is_some());
        for (k, bad_value) in [
            ("provider", json!("other")),
            ("tenant", json!("foreign")),
            ("assessmentId", json!("r2")),
            ("score", json!(101)),
            ("decision", json!("maybe")),
            ("reasons", json!(["Not A Code"])),
        ] {
            let mut wrong = base.clone();
            wrong[k] = bad_value;
            assert!(verdict(&e, &wrong).is_err(), "{k}");
        }
        let mut over = base.clone();
        over["guarantee"]["amountMinor"] = json!(5001);
        assert!(verdict(&e, &over).is_err());
        let mut usd = base.clone();
        usd["guarantee"]["currency"] = json!("USD");
        assert!(verdict(&e, &usd).is_err());
        let mut review = base.clone();
        review["decision"] = json!("review");
        assert!(verdict(&e, &review).is_err());
        // A rule escalation keeps no guarantee of a provider that did not approve.
        let mut plain = base;
        plain.as_object_mut().unwrap().remove("guarantee");
        plain["decision"] = json!("review");
        let o = combine(&Policy::default(), &[verdict(&e, &plain).unwrap()], &[]);
        assert_eq!((o.decision, o.guarantee), (Decision::Review, None));
    }

    #[test]
    fn policies_accept_only_risk_conditions_and_known_signals() {
        let ok = Policy {
            rules: vec![rule("r", unverified_over_100(), Decision::Review)],
            ..Policy::default()
        };
        assert!(ok.validate().is_ok());
        for c in [
            json!({"type":"cartLineItemStock","config":{"operator":">","stock":1}}),
            signal("risk_unknown", "bool", "=", json!(true)),
            signal("risk_score", "bool", "=", json!(true)),
            json!({"type":"andContainer","config":{"children":[{"type":"orderTag","config":{"operator":"=","identifiers":["x"]}}]}}),
        ] {
            let p = Policy {
                rules: vec![rule("r", c.clone(), Decision::Review)],
                ..Policy::default()
            };
            assert!(p.validate().is_err(), "{c}");
        }
        let thresholds = Policy {
            thresholds: Thresholds {
                review: 80,
                decline: 70,
            },
            ..Policy::default()
        };
        assert!(thresholds.validate().is_err());
        let duplicate = Policy {
            providers: vec!["shield".into(), "shield".into()],
            ..Policy::default()
        };
        assert!(duplicate.validate().is_err());
    }

    #[test]
    fn a_rule_that_cannot_be_evaluated_counts_as_the_safe_default() {
        let p = Policy {
            rules: vec![rule(
                "country",
                json!({"type":"customerBillingCountry","config":{"operator":"=","countryIds":["DE"]}}),
                Decision::Approve,
            )],
            ..Policy::default()
        };
        // Facts without the billing scope: the rule errs and the safe default applies.
        let h = hits(&p, &json!({}));
        assert_eq!(h[0].decision, Decision::Review);
    }

    #[test]
    fn a_decline_voids_before_capture_and_refunds_after() {
        assert_eq!(decline_action("approved"), Some("cancel"));
        assert_eq!(decline_action("authorized"), Some("void"));
        assert_eq!(decline_action("captured"), Some("refund"));
        assert_eq!(decline_action("partially_refunded"), Some("refund"));
        assert_eq!(decline_action("refunded"), None);
        assert_eq!(decline_action("cancelled"), None);
        assert!(holds("pending", None));
        assert!(holds("decided", Some("review")));
        assert!(holds("decided", Some("decline")));
        assert!(!holds("decided", Some("approve")));
    }

    #[test]
    fn receipt_signals_are_bounded_and_optional() {
        assert!(
            receipt_signals("stripe", &json!({"status":"captured"}))
                .unwrap()
                .is_none()
        );
        let (v, fp) = receipt_signals(
            "stripe",
            &json!({"risk":{"score":42,"reasons":["elevated_risk_level"],"instrumentFingerprint":"fp_123"}}),
        )
        .unwrap()
        .unwrap();
        assert_eq!((v.score, fp.as_deref()), (Some(42), Some("fp_123")));
        assert!(receipt_signals("stripe", &json!({"risk":{"score":-1}})).is_err());
        assert!(receipt_signals("stripe", &json!({"risk":{"decision":"block"}})).is_err());
    }
}
