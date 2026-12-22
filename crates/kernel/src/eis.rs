//! Ring-0 Economic Instruction Set (EIS v1) dispatcher, typed contracts, and deterministic ActionSpace computation.
use crate::binding::{Agreement, Amendment, ModelLock, OfferVersion};
use crate::effects::{EffectState, MeterReading, OutboxEffect};
use crate::ledger::LedgerTransaction;
use crate::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
use crate::principal::Mandate;
use crate::traits::{KernelError, PortRuntimeKind, ProjectLock, VersionedPortId};
use crate::validity;
use crate::valuation::ValuationInput;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "postgres")]
use crate::allocation::TimeWindow;
#[cfg(feature = "postgres")]
use crate::effects::Attestation;
#[cfg(feature = "postgres")]
use crate::ledger::{LedgerAccount, LedgerEntry};
#[cfg(feature = "postgres")]
use crate::references::stated_proof;
#[cfg(feature = "postgres")]
use crate::store::{AmendmentDelta, NewOutboxEffect, PgKernelStore, StoredEvaluator};
#[cfg(feature = "postgres")]
use crate::traits::{
    IdempotencyKey, KernelRegistry, OperationReceipt, RequestScope, ValuationPort,
};
#[cfg(feature = "postgres")]
use std::sync::{Arc, RwLock};

#[cfg(all(feature = "postgres", feature = "wasm"))]
use crate::wasm::{WasmResourceBudget, WasmValuationPort};

#[cfg(feature = "postgres")]
pub mod buyer;

/// Static descriptor of a canonical EIS v1 verb and its JSON Schema contract.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EisVerbDescriptor {
    pub verb: &'static str,
    pub group: &'static str,
    pub mutating: bool,
    pub risk_level: &'static str,
    pub requires_confirmation: bool,
    pub description: &'static str,
    pub input_schema: Value,
}

/// Evaluatable or registered port summary included in ActionSpace & ProjectLock inspection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluatorSummary {
    pub id: String,
    pub port_id: String,
    pub version: String,
    pub runtime_kind: String,
    pub artifact_digest: String,
    pub unit_schema: Value,
    pub status: String,
    pub mcp_tool_name: String,
}

/// One HATEOAS ActionSpace affordance derived purely from Kernel state, DAG preconditions, ModelLock, and Mandates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionSpaceEntry {
    pub action_id: String,
    pub verb: String,
    pub title: String,
    pub description: String,
    pub obligation_node_key: Option<String>,
    pub model_lock_id: Option<String>,
    pub port_id: Option<VersionedPortId>,
    pub mcp_tool_name: String,
    pub input_schema: Value,
    pub risk_level: String,
    pub requires_confirmation: bool,
    pub requires_mandate_approval: bool,
    pub permitted: bool,
    pub executable: bool,
    pub denial_reason: Option<String>,
    pub defaults: Value,
    pub expected_receipt_fields: Vec<String>,
}

/// Deterministic ActionSpace snapshot returned by `inspect_action_space`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionSpaceReport {
    pub tenant: String,
    pub actor: String,
    pub project_lock_digest: String,
    pub agreement_id: Option<String>,
    pub actions: Vec<ActionSpaceEntry>,
    pub blocked_actions: Vec<ActionSpaceEntry>,
    pub evaluators: Vec<EvaluatorSummary>,
    pub mcp_tools: Vec<Value>,
}

const EXPECTED_RECEIPT_FIELDS: &[&str] = &[
    "operation",
    "revision",
    "tenant",
    "actor",
    "idempotencyKey",
    "affectedIds",
    "events",
    "externalStatus",
    "nextActions",
    "result",
];

fn receipt_fields_vec() -> Vec<String> {
    EXPECTED_RECEIPT_FIELDS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

fn discovery_eis_verbs() -> Vec<EisVerbDescriptor> {
    vec![
        EisVerbDescriptor {
            verb: "inspect_project_lock",
            group: "discovery",
            mutating: false,
            risk_level: "read",
            requires_confirmation: false,
            description: "Inspect active ProjectLock capabilities, ModelLocks, and registered Rust/Wasm ports.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "discover_offers",
            group: "discovery",
            mutating: false,
            risk_level: "read",
            requires_confirmation: false,
            description: "List published OfferVersions including compiled ModelLock parameter schemas.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "modelId": { "type": ["string", "null"] }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "inspect_action_space",
            group: "discovery",
            mutating: false,
            risk_level: "read",
            requires_confirmation: false,
            description: "Compute permitted next EIS actions and schemas for the authenticated principal and context.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "agreementId": { "type": ["string", "null"] }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "read_ledger_statement",
            group: "discovery",
            mutating: false,
            risk_level: "read",
            requires_confirmation: false,
            description: "Read exact conserved minor-unit accounts and double-entry transactions.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "agreementId": { "type": ["string", "null"] },
                    "accountId": { "type": ["string", "null"] }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn binding_eis_verbs() -> Vec<EisVerbDescriptor> {
    vec![
        EisVerbDescriptor {
            verb: "reserve_allocation",
            group: "binding",
            mutating: true,
            risk_level: "low",
            requires_confirmation: false,
            description: "Reserve scarce pool capacity or exclusive time slot with TTL under PostgreSQL concurrency.",
            input_schema: json!({
                "type": "object",
                "required": ["poolId", "quantity", "ttlSeconds"],
                "properties": {
                    "poolId": { "type": "string", "minLength": 1 },
                    "quantity": { "type": "integer", "minimum": 1 },
                    "ttlSeconds": { "type": "integer", "minimum": 1, "maximum": validity::HOLD.max_secs },
                    "slotStartSecs": { "type": ["integer", "null"] },
                    "slotEndSecs": { "type": ["integer", "null"] }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "request_quote",
            group: "binding",
            mutating: true,
            risk_level: "low",
            requires_confirmation: false,
            description: "Evaluate offer pricing deterministically via a pinned Rust or Wasm ValuationPort and bind a time-limited Quote.",
            input_schema: json!({
                "type": "object",
                "required": ["offerId", "offerVersion", "valuationInput"],
                "properties": {
                    "offerId": { "type": "string", "minLength": 1 },
                    "offerVersion": { "type": "integer", "minimum": 1 },
                    "valuationPortId": { "type": ["string", "null"] },
                    "ttlSeconds": { "type": ["integer", "null"], "minimum": 1, "maximum": validity::QUOTE.max_secs },
                    "valuationInput": {
                        "type": "object",
                        "required": ["selectionKey", "unitMinor", "quantity", "usageUnits", "taxBps", "currency", "timeEpochSecs"],
                        "properties": {
                            "selectionKey": { "type": "string" },
                            "unitMinor": { "type": "integer" },
                            "quantity": { "type": "integer", "minimum": 0 },
                            "usageUnits": { "type": "integer", "minimum": 0 },
                            "taxBps": { "type": "integer", "minimum": 0 },
                            "currency": { "type": "string", "minLength": 3, "maxLength": 3 },
                            "timeEpochSecs": { "type": "integer", "minimum": 0 },
                            "context": { "type": "object" }
                        }
                    }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "commit_agreement",
            group: "binding",
            mutating: true,
            risk_level: "financial",
            requires_confirmation: true,
            description: "Atomically convert a valid Quote into an immutable Agreement, Obligation DAG, and conserved Ledger entries.",
            input_schema: json!({
                "type": "object",
                "required": ["quoteId"],
                "properties": {
                    "quoteId": { "type": "string", "minLength": 1 },
                    "allocationIds": { "type": "array", "items": { "type": "string" } },
                    "partyIds": { "type": "array", "items": { "type": "string" } },
                    "approvalDigest": { "type": ["string", "null"] },
                    "buyerAccountId": { "type": ["string", "null"] },
                    "sellerAccountId": { "type": ["string", "null"] },
                    "skipInitialLedger": { "type": ["boolean", "null"] },
                    "ledgerTransaction": { "type": ["object", "null"] }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "propose_amendment",
            group: "binding",
            mutating: true,
            risk_level: "low",
            requires_confirmation: false,
            description: "Propose a versioned DAG/ledger amendment against an active Agreement without mutating history.",
            input_schema: json!({
                "type": "object",
                "required": ["agreementId", "reason"],
                "properties": {
                    "agreementId": { "type": "string", "minLength": 1 },
                    "reason": { "type": "string", "minLength": 1 },
                    "amendmentId": { "type": ["string", "null"] },
                    "deltaDag": { "type": ["object", "null"] },
                    "deltaLedger": { "type": ["object", "null"] }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "accept_amendment",
            group: "binding",
            mutating: true,
            risk_level: "financial",
            requires_confirmation: true,
            description: "ACID-accept a proposed Amendment, verifying DAG acyclicity and ledger conservation.",
            input_schema: json!({
                "type": "object",
                "required": ["agreementId", "amendmentId"],
                "properties": {
                    "agreementId": { "type": "string", "minLength": 1 },
                    "amendmentId": { "type": "string", "minLength": 1 },
                    "approvalDigest": { "type": ["string", "null"] }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn execution_eis_verbs() -> Vec<EisVerbDescriptor> {
    vec![
        EisVerbDescriptor {
            verb: "submit_attestation",
            group: "execution",
            mutating: true,
            risk_level: "financial",
            requires_confirmation: true,
            description: "Submit signed fulfillment/handover/acceptance/return attestation unlocking dependent DAG obligations.",
            input_schema: json!({
                "type": "object",
                "required": ["agreementId", "obligationId", "attestationType", "proofDigest"],
                "properties": {
                    "agreementId": { "type": "string", "minLength": 1 },
                    "obligationId": { "type": "string", "minLength": 1 },
                    "attestationType": { "type": "string", "minLength": 1 },
                    "proofDigest": { "type": "string", "minLength": 1 },
                    "evidence": { "type": "object" },
                    "approvalDigest": { "type": ["string", "null"] },
                    "outboxEffect": { "type": ["object", "null"] }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "record_meter_reading",
            group: "execution",
            mutating: true,
            risk_level: "low",
            requires_confirmation: false,
            description: "Record deduplicated usage meter reading into an open billing period.",
            input_schema: json!({
                "type": "object",
                "required": ["agreementId", "periodKey", "meterKey", "quantity", "unit"],
                "properties": {
                    "agreementId": { "type": "string", "minLength": 1 },
                    "periodKey": { "type": "string", "minLength": 1 },
                    "meterKey": { "type": "string", "minLength": 1 },
                    "quantity": { "type": "integer", "minimum": 0 },
                    "unit": { "type": "string", "minLength": 1 }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "close_billing_period",
            group: "execution",
            mutating: true,
            risk_level: "financial",
            requires_confirmation: true,
            description: "Close a metered billing period exactly once, evaluate via pinned ValuationPort, and post conserved ledger entries.",
            input_schema: json!({
                "type": "object",
                "required": ["agreementId", "periodKey"],
                "properties": {
                    "agreementId": { "type": "string", "minLength": 1 },
                    "periodKey": { "type": "string", "minLength": 1 },
                    "valuationPortId": { "type": ["string", "null"] },
                    "unitMinorPerUnit": { "type": ["integer", "null"], "minimum": 0 },
                    "taxBps": { "type": ["integer", "null"], "minimum": 0 },
                    "currency": { "type": ["string", "null"], "minLength": 3, "maxLength": 3 },
                    "buyerAccountId": { "type": ["string", "null"] },
                    "sellerAccountId": { "type": ["string", "null"] },
                    "approvalDigest": { "type": ["string", "null"] }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "approve_mandate_action",
            group: "execution",
            mutating: true,
            risk_level: "irreversible",
            requires_confirmation: true,
            description: "Grant an explicit digest-bound approval on a Principal Mandate threshold or privileged operation.",
            input_schema: json!({
                "type": "object",
                "required": ["mandateId", "approvalDigest"],
                "properties": {
                    "mandateId": { "type": "string", "minLength": 1 },
                    "approvalDigest": { "type": "string", "minLength": 1 }
                },
                "additionalProperties": false
            }),
        },
        EisVerbDescriptor {
            verb: "reconcile_effect",
            group: "execution",
            mutating: true,
            risk_level: "financial",
            requires_confirmation: true,
            description: "Reconcile an OutboxEffect in Unknown or AwaitingReconciliation state against the external adapter outside DB TX.",
            input_schema: json!({
                "type": "object",
                "required": ["effectId"],
                "properties": {
                    "effectId": { "type": "string", "minLength": 1 },
                    "approvalDigest": { "type": ["string", "null"] }
                },
                "additionalProperties": false
            }),
        },
    ]
}

/// Return the canonical list of all 14 EIS v1 verbs with schemas and risk levels.
pub fn all_eis_verbs() -> Vec<EisVerbDescriptor> {
    let mut verbs = discovery_eis_verbs();
    verbs.extend(binding_eis_verbs());
    verbs.extend(execution_eis_verbs());
    verbs
}

/// Normalize verb name aliases (`commerce.eis.<verb>`, `eis.<verb>`, `<verb>`) or return None if unknown.
pub fn normalize_eis_verb_name(raw: &str) -> Option<&'static str> {
    let stripped = raw
        .trim()
        .strip_prefix("commerce.eis.")
        .or_else(|| raw.trim().strip_prefix("eis."))
        .unwrap_or_else(|| raw.trim());
    all_eis_verbs()
        .into_iter()
        .find(|d| d.verb == stripped)
        .map(|d| d.verb)
}

/// Sanitize a port identifier (`owner.port@1.0.0` -> `eis.port.owner_port_1_0_0`) into a valid MCP tool identifier.
pub fn port_mcp_tool_name(port_id: &str, version: &str) -> String {
    let clean: String = format!("{port_id}_{version}")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("eis.port.{clean}")
}

/// Normalize an MCP/HTTP dynamic evaluator name back to a matching active evaluator port.
pub fn match_port_tool_name(
    raw_name: &str,
    evaluators: &[EvaluatorSummary],
) -> Option<(String, String)> {
    let trimmed = raw_name.trim();
    evaluators
        .iter()
        .find(|e| {
            e.status == "active"
                && (e.mcp_tool_name == trimmed || e.id == trimmed || e.port_id == trimmed)
        })
        .map(|e| (e.port_id.clone(), e.version.clone()))
}

fn evaluate_mandate_permission(
    mandates: &[Mandate],
    verb: &str,
    requires_approval_check: bool,
) -> (bool, Option<String>) {
    let active: Vec<&Mandate> = mandates.iter().filter(|m| m.active).collect();
    if active.is_empty() {
        return (false, Some("principal holds no active mandate".into()));
    }
    let has_verb = active
        .iter()
        .any(|m| m.allowed_actions.contains(verb) || m.allowed_actions.contains("*"));
    if !has_verb {
        return (
            false,
            Some(format!("mandate does not permit EIS verb '{verb}'")),
        );
    }
    if requires_approval_check && active.iter().all(|m| m.approval_threshold_minor.is_some()) {
        // Callers still see the action with explicit approval requirement indicated.
        return (true, None);
    }
    (true, None)
}

/// Parameters that name the unit price of an offer; without one of them any other `*Minor` amount counts.
const PRICE_KEYS: [&str; 3] = ["priceMinor", "unitMinor", "basePriceMinor"];

/// The amounts a parameter set states, by name.
fn stated_amounts(params: &BTreeMap<String, Value>) -> impl Iterator<Item = (&str, i64)> {
    params
        .iter()
        .filter(|(k, _)| k.ends_with("Minor") && *k != "taxMinor")
        .filter_map(|(k, v)| {
            v.as_i64()
                .or_else(|| v.get("amountMinor").and_then(Value::as_i64))
                .map(|amount| (k.as_str(), amount))
        })
}

/// The unit price an offer or its model publishes.
fn published_unit_minor(params: &BTreeMap<String, Value>) -> Option<i64> {
    PRICE_KEYS
        .iter()
        .find_map(|key| stated_amounts(params).find(|(name, _)| name == key))
        .or_else(|| stated_amounts(params).next())
        .map(|(_, amount)| amount)
        .filter(|v| *v > 0)
}

fn default_valuation_input(
    offer: Option<&OfferVersion>,
    model_locks: &[ModelLock],
    mandates: &[Mandate],
) -> Value {
    let selection = offer.map(|o| o.id.as_str()).unwrap_or("default-offer");
    let model_lock = offer.and_then(|o| model_locks.iter().find(|m| m.id == o.model_lock_id));
    let unit_minor = offer
        .and_then(|o| published_unit_minor(&o.parameters))
        .or_else(|| model_lock.and_then(|m| published_unit_minor(&m.definition.parameters)))
        .unwrap_or(2500);
    let extract_currency = |params: &BTreeMap<String, Value>| -> Option<String> {
        params
            .get("currency")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                params.values().find_map(|v| {
                    v.get("currency")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
            })
    };
    let currency = offer
        .and_then(|o| extract_currency(&o.parameters))
        .or_else(|| model_lock.and_then(|m| extract_currency(&m.definition.parameters)))
        .or_else(|| {
            mandates
                .iter()
                .find(|m| m.active)
                .and_then(|m| m.budget_unit.clone())
        })
        .unwrap_or_else(|| "EUR".into());
    let tax_bps = offer
        .and_then(|o| o.parameters.get("taxBps").and_then(Value::as_i64))
        .or_else(|| {
            model_lock.and_then(|m| {
                m.definition
                    .parameters
                    .get("taxBps")
                    .and_then(Value::as_i64)
            })
        })
        .unwrap_or(0);
    json!({
        "selectionKey": selection,
        "unitMinor": unit_minor,
        "quantity": 1,
        "usageUnits": 0,
        "taxBps": tax_bps,
        "currency": currency,
    })
}

fn schema_of_descriptor(descriptors: &[EisVerbDescriptor], verb: &str) -> Value {
    descriptors
        .iter()
        .find(|d| d.verb == verb)
        .map(|d| d.input_schema.clone())
        .unwrap_or_else(|| json!({}))
}

fn push_action_entry(
    actions: &mut Vec<ActionSpaceEntry>,
    blocked_actions: &mut Vec<ActionSpaceEntry>,
    entry: ActionSpaceEntry,
) {
    if entry.executable && entry.permitted {
        actions.push(entry);
    } else {
        blocked_actions.push(entry);
    }
}

fn push_discovery_and_binding_actions(
    descriptors: &[EisVerbDescriptor],
    pools: &[crate::allocation::ResourcePool],
    agreement_id: Option<&str>,
    mandates: &[Mandate],
    actions: &mut Vec<ActionSpaceEntry>,
    blocked: &mut Vec<ActionSpaceEntry>,
) {
    for verb in [
        "inspect_project_lock",
        "discover_offers",
        "inspect_action_space",
        "read_ledger_statement",
    ] {
        let desc = descriptors.iter().find(|d| d.verb == verb).unwrap();
        let (permitted, denial) = evaluate_mandate_permission(mandates, verb, false);
        let mut defaults = json!({});
        if (verb == "inspect_action_space" || verb == "read_ledger_statement")
            && let Some(aid) = agreement_id
        {
            defaults = json!({ "agreementId": aid });
        }
        push_action_entry(
            actions,
            blocked,
            ActionSpaceEntry {
                action_id: verb.into(),
                verb: verb.into(),
                title: verb.replace('_', " "),
                description: desc.description.into(),
                obligation_node_key: None,
                model_lock_id: None,
                port_id: None,
                mcp_tool_name: format!("eis.{verb}"),
                input_schema: desc.input_schema.clone(),
                risk_level: desc.risk_level.into(),
                requires_confirmation: desc.requires_confirmation,
                requires_mandate_approval: false,
                permitted,
                executable: permitted,
                denial_reason: denial,
                defaults,
                expected_receipt_fields: receipt_fields_vec(),
            },
        );
    }

    let (permitted, denial) = evaluate_mandate_permission(mandates, "reserve_allocation", false);
    let pool_enum: Vec<Value> = pools.iter().map(|p| Value::String(p.id.clone())).collect();
    let mut schema = schema_of_descriptor(descriptors, "reserve_allocation");
    if !pool_enum.is_empty()
        && let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut)
    {
        props.insert(
            "poolId".into(),
            json!({ "type": "string", "enum": pool_enum }),
        );
    }
    push_action_entry(
        actions,
        blocked,
        ActionSpaceEntry {
            action_id: "reserve_allocation".into(),
            verb: "reserve_allocation".into(),
            title: "Reserve scarce resource allocation".into(),
            description: "Reserve pool units or time window with TTL under PostgreSQL concurrency."
                .into(),
            obligation_node_key: None,
            model_lock_id: None,
            port_id: None,
            mcp_tool_name: "eis.reserve_allocation".into(),
            input_schema: schema,
            risk_level: "low".into(),
            requires_confirmation: false,
            requires_mandate_approval: false,
            permitted,
            executable: permitted,
            denial_reason: denial,
            defaults: json!({
                "poolId": pools.first().map(|p| p.id.clone()).unwrap_or_default(),
                "quantity": 1,
                "ttlSeconds": 300
            }),
            expected_receipt_fields: receipt_fields_vec(),
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn push_offer_and_eval_actions(
    descriptors: &[EisVerbDescriptor],
    model_locks: &[ModelLock],
    offers: &[OfferVersion],
    active_evals: &[&EvaluatorSummary],
    mandates: &[Mandate],
    actions: &mut Vec<ActionSpaceEntry>,
    blocked: &mut Vec<ActionSpaceEntry>,
) {
    let eval_ids: Vec<Value> = active_evals
        .iter()
        .map(|e| Value::String(e.id.clone()))
        .collect();
    let locks_by_id: BTreeMap<&str, &ModelLock> =
        model_locks.iter().map(|l| (l.id.as_str(), l)).collect();
    for offer in offers.iter().filter(|o| o.active) {
        let model_lock = locks_by_id.get(offer.model_lock_id.as_str()).copied();
        let (permitted, denial) = evaluate_mandate_permission(mandates, "request_quote", false);
        let mut schema = schema_of_descriptor(descriptors, "request_quote");
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.insert(
                "offerId".into(),
                json!({ "type": "string", "const": offer.id }),
            );
            props.insert(
                "offerVersion".into(),
                json!({ "type": "integer", "const": offer.offer_version }),
            );
            if !eval_ids.is_empty() {
                props.insert(
                    "valuationPortId".into(),
                    json!({ "type": "string", "enum": eval_ids }),
                );
            }
            if let Some(lock) = model_lock {
                props.insert(
                    "modelParameters".into(),
                    serde_json::to_value(&lock.definition.parameters).unwrap_or_default(),
                );
            }
        }
        let default_port = active_evals
            .first()
            .map(|e| Value::String(e.id.clone()))
            .unwrap_or(Value::Null);
        push_action_entry(
            actions,
            blocked,
            ActionSpaceEntry {
                action_id: format!("request_quote:{}@v{}", offer.id, offer.offer_version),
                verb: "request_quote".into(),
                title: format!(
                    "Request quote for offer {} v{}",
                    offer.id, offer.offer_version
                ),
                description: format!(
                    "Compute deterministic server Quote using active Rust/Wasm ValuationPort for model {}.",
                    offer.model_lock_id
                ),
                obligation_node_key: None,
                model_lock_id: Some(offer.model_lock_id.clone()),
                port_id: None,
                mcp_tool_name: "eis.request_quote".into(),
                input_schema: schema,
                risk_level: "low".into(),
                requires_confirmation: false,
                requires_mandate_approval: false,
                permitted,
                executable: permitted,
                denial_reason: denial,
                defaults: json!({
                    "offerId": offer.id,
                    "offerVersion": offer.offer_version,
                    "valuationPortId": default_port,
                    "valuationInput": default_valuation_input(Some(offer), model_locks, mandates),
                }),
                expected_receipt_fields: receipt_fields_vec(),
            },
        );
    }

    for ev in active_evals {
        let (permitted, denial) = evaluate_mandate_permission(mandates, "request_quote", false);
        let mut schema = schema_of_descriptor(descriptors, "request_quote");
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.insert(
                "valuationPortId".into(),
                json!({ "type": "string", "const": ev.id }),
            );
            props.insert("evaluatorUnitSchema".into(), ev.unit_schema.clone());
        }
        let runtime_kind = if ev.runtime_kind == "wasm" {
            PortRuntimeKind::WasmComponent
        } else {
            PortRuntimeKind::NativeRust
        };
        push_action_entry(
            actions,
            blocked,
            ActionSpaceEntry {
                action_id: ev.mcp_tool_name.clone(),
                verb: "request_quote".into(),
                title: format!("Evaluate with {} ({})", ev.port_id, ev.version),
                description: format!(
                    "Auto-discovered {} valuation evaluator {}@{} (digest {}).",
                    ev.runtime_kind,
                    ev.port_id,
                    ev.version,
                    &ev.artifact_digest[..ev.artifact_digest.len().min(12)]
                ),
                obligation_node_key: None,
                model_lock_id: offers.first().map(|o| o.model_lock_id.clone()),
                port_id: Some(VersionedPortId {
                    port_id: ev.port_id.clone(),
                    version: ev.version.clone(),
                    runtime_kind,
                    digest: ev.artifact_digest.clone(),
                }),
                mcp_tool_name: ev.mcp_tool_name.clone(),
                input_schema: schema,
                risk_level: "low".into(),
                requires_confirmation: false,
                requires_mandate_approval: false,
                permitted,
                executable: permitted,
                denial_reason: denial,
                defaults: json!({
                    "offerId": offers.first().map(|o| o.id.clone()).unwrap_or_default(),
                    "offerVersion": offers.first().map(|o| o.offer_version).unwrap_or(1),
                    "valuationPortId": ev.id,
                    "valuationInput": default_valuation_input(offers.first(), model_locks, mandates),
                }),
                expected_receipt_fields: receipt_fields_vec(),
            },
        );
    }
}

fn push_commit_and_mandate_actions(
    descriptors: &[EisVerbDescriptor],
    mandates: &[Mandate],
    actions: &mut Vec<ActionSpaceEntry>,
    blocked: &mut Vec<ActionSpaceEntry>,
) {
    let (permitted, denial) = evaluate_mandate_permission(mandates, "commit_agreement", true);
    let needs_threshold = mandates
        .iter()
        .any(|m| m.active && m.approval_threshold_minor.is_some());
    push_action_entry(
        actions,
        blocked,
        ActionSpaceEntry {
            action_id: "commit_agreement".into(),
            verb: "commit_agreement".into(),
            title: "Commit binding Agreement".into(),
            description: "Freeze Quote into immutable Agreement, Obligation DAG, and balanced Ledger entries.".into(),
            obligation_node_key: None,
            model_lock_id: None,
            port_id: None,
            mcp_tool_name: "eis.commit_agreement".into(),
            input_schema: schema_of_descriptor(descriptors, "commit_agreement"),
            risk_level: "financial".into(),
            requires_confirmation: true,
            requires_mandate_approval: needs_threshold,
            permitted,
            executable: permitted,
            denial_reason: denial,
            defaults: json!({}),
            expected_receipt_fields: receipt_fields_vec(),
        },
    );
    let (permitted, denial) =
        evaluate_mandate_permission(mandates, "approve_mandate_action", false);
    push_action_entry(
        actions,
        blocked,
        ActionSpaceEntry {
            action_id: "approve_mandate_action".into(),
            verb: "approve_mandate_action".into(),
            title: "Approve mandate threshold action".into(),
            description: "Authorize a specific digest-bound commitment above mandate threshold."
                .into(),
            obligation_node_key: None,
            model_lock_id: None,
            port_id: None,
            mcp_tool_name: "eis.approve_mandate_action".into(),
            input_schema: schema_of_descriptor(descriptors, "approve_mandate_action"),
            risk_level: "irreversible".into(),
            requires_confirmation: true,
            requires_mandate_approval: true,
            permitted,
            executable: permitted,
            denial_reason: denial,
            defaults: json!({ "mandateId": mandates.first().map(|m| m.id.clone()).unwrap_or_default() }),
            expected_receipt_fields: receipt_fields_vec(),
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn push_agreement_actions(
    descriptors: &[EisVerbDescriptor],
    agr: &Agreement,
    obligations: &[(String, ObligationNode)],
    amendments: &[Amendment],
    meter_readings: &[MeterReading],
    outbox_effects: &[OutboxEffect],
    mandates: &[Mandate],
    actions: &mut Vec<ActionSpaceEntry>,
    blocked: &mut Vec<ActionSpaceEntry>,
) {
    for (ob_id, node) in obligations {
        if matches!(
            node.state,
            ObligationState::Satisfied | ObligationState::Cancelled
        ) {
            continue;
        }
        let (permitted, mandate_denial) =
            evaluate_mandate_permission(mandates, "submit_attestation", false);
        let mut schema = schema_of_descriptor(descriptors, "submit_attestation");
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.insert(
                "agreementId".into(),
                json!({ "type": "string", "const": agr.id }),
            );
            props.insert(
                "obligationId".into(),
                json!({ "type": "string", "const": ob_id }),
            );
            props.insert(
                "attestationType".into(),
                json!({ "type": "string", "default": node.node_key }),
            );
        }
        let ready = node.state == ObligationState::Ready;
        let denial = if !ready {
            Some(format!(
                "obligation '{}' is {:?}, preconditions unmet",
                node.node_key, node.state
            ))
        } else {
            mandate_denial
        };
        push_action_entry(
            actions,
            blocked,
            ActionSpaceEntry {
                action_id: format!("submit_attestation:{ob_id}"),
                verb: "submit_attestation".into(),
                title: format!("Attest obligation {}", node.node_key),
                description: format!(
                    "Fulfill DAG node '{}' ({} -> {}, {}).",
                    node.node_key, node.debtor_party, node.creditor_party, node.type_uri
                ),
                obligation_node_key: Some(node.node_key.clone()),
                model_lock_id: Some(agr.model_lock_id.clone()),
                port_id: None,
                mcp_tool_name: "eis.submit_attestation".into(),
                input_schema: schema,
                risk_level: "financial".into(),
                requires_confirmation: true,
                requires_mandate_approval: false,
                permitted: ready && permitted,
                executable: ready && permitted,
                denial_reason: denial,
                defaults: json!({
                    "agreementId": agr.id,
                    "obligationId": ob_id,
                    "attestationType": node.node_key,
                }),
                expected_receipt_fields: receipt_fields_vec(),
            },
        );
    }
    push_agreement_lifecycle_actions(
        descriptors,
        agr,
        amendments,
        meter_readings,
        outbox_effects,
        mandates,
        actions,
        blocked,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_agreement_lifecycle_actions(
    descriptors: &[EisVerbDescriptor],
    agr: &Agreement,
    amendments: &[Amendment],
    meter_readings: &[MeterReading],
    outbox_effects: &[OutboxEffect],
    mandates: &[Mandate],
    actions: &mut Vec<ActionSpaceEntry>,
    blocked: &mut Vec<ActionSpaceEntry>,
) {
    let (perm_meter, den_meter) =
        evaluate_mandate_permission(mandates, "record_meter_reading", false);
    push_action_entry(
        actions,
        blocked,
        ActionSpaceEntry {
            action_id: format!("record_meter_reading:{}", agr.id),
            verb: "record_meter_reading".into(),
            title: "Record metered usage reading".into(),
            description:
                "Append deduplicated metered consumption unit before closing billing period.".into(),
            obligation_node_key: None,
            model_lock_id: Some(agr.model_lock_id.clone()),
            port_id: None,
            mcp_tool_name: "eis.record_meter_reading".into(),
            input_schema: schema_of_descriptor(descriptors, "record_meter_reading"),
            risk_level: "low".into(),
            requires_confirmation: false,
            requires_mandate_approval: false,
            permitted: perm_meter,
            executable: perm_meter,
            denial_reason: den_meter,
            defaults: json!({ "agreementId": agr.id }),
            expected_receipt_fields: receipt_fields_vec(),
        },
    );

    let open_periods: BTreeSet<&str> = meter_readings
        .iter()
        .filter(|r| !r.period_closed)
        .map(|r| r.period_key.as_str())
        .collect();
    let (perm_close, den_close) =
        evaluate_mandate_permission(mandates, "close_billing_period", false);
    let default_period = open_periods.iter().next().copied().unwrap_or("2026-12");
    push_action_entry(
        actions,
        blocked,
        ActionSpaceEntry {
            action_id: format!("close_billing_period:{}", agr.id),
            verb: "close_billing_period".into(),
            title: "Close metered billing period".into(),
            description: "Close open metered period once via pinned ValuationPort and post conserved ledger receivable/revenue.".into(),
            obligation_node_key: None,
            model_lock_id: Some(agr.model_lock_id.clone()),
            port_id: None,
            mcp_tool_name: "eis.close_billing_period".into(),
            input_schema: schema_of_descriptor(descriptors, "close_billing_period"),
            risk_level: "financial".into(),
            requires_confirmation: true,
            requires_mandate_approval: false,
            permitted: perm_close,
            executable: perm_close,
            denial_reason: den_close,
            defaults: json!({
                "agreementId": agr.id,
                "periodKey": default_period,
                "valuationPortId": agr.pinned_provider_digests.keys().next().cloned().unwrap_or_default(),
            }),
            expected_receipt_fields: receipt_fields_vec(),
        },
    );

    let (perm_prop, den_prop) = evaluate_mandate_permission(mandates, "propose_amendment", false);
    push_action_entry(
        actions,
        blocked,
        ActionSpaceEntry {
            action_id: format!("propose_amendment:{}", agr.id),
            verb: "propose_amendment".into(),
            title: "Propose agreement amendment".into(),
            description: "Propose a versioned compensating DAG/ledger change against Agreement."
                .into(),
            obligation_node_key: None,
            model_lock_id: Some(agr.model_lock_id.clone()),
            port_id: None,
            mcp_tool_name: "eis.propose_amendment".into(),
            input_schema: schema_of_descriptor(descriptors, "propose_amendment"),
            risk_level: "low".into(),
            requires_confirmation: false,
            requires_mandate_approval: false,
            permitted: perm_prop,
            executable: perm_prop,
            denial_reason: den_prop,
            defaults: json!({ "agreementId": agr.id }),
            expected_receipt_fields: receipt_fields_vec(),
        },
    );

    for am in amendments.iter().filter(|a| a.state == "proposed") {
        let (perm_acc, den_acc) = evaluate_mandate_permission(mandates, "accept_amendment", false);
        push_action_entry(
            actions,
            blocked,
            ActionSpaceEntry {
                action_id: format!("accept_amendment:{}", am.id),
                verb: "accept_amendment".into(),
                title: format!("Accept amendment #{}", am.amendment_seq),
                description: "Verify acyclicity & conservation and append Amendment to Agreement."
                    .into(),
                obligation_node_key: None,
                model_lock_id: Some(agr.model_lock_id.clone()),
                port_id: None,
                mcp_tool_name: "eis.accept_amendment".into(),
                input_schema: schema_of_descriptor(descriptors, "accept_amendment"),
                risk_level: "financial".into(),
                requires_confirmation: true,
                requires_mandate_approval: false,
                permitted: perm_acc,
                executable: perm_acc,
                denial_reason: den_acc,
                defaults: json!({ "agreementId": agr.id, "amendmentId": am.id }),
                expected_receipt_fields: receipt_fields_vec(),
            },
        );
    }

    for eff in outbox_effects.iter().filter(|e| {
        matches!(
            e.state,
            EffectState::Unknown | EffectState::AwaitingReconciliation | EffectState::Dispatched
        )
    }) {
        let (perm_rec, den_rec) = evaluate_mandate_permission(mandates, "reconcile_effect", false);
        push_action_entry(
            actions,
            blocked,
            ActionSpaceEntry {
                action_id: format!("reconcile_effect:{}", eff.id),
                verb: "reconcile_effect".into(),
                title: format!("Reconcile uncertain effect {}", eff.action),
                description: "Query adapter reconcile path outside TX before retrying unknown external mutation.".into(),
                obligation_node_key: eff.obligation_id.clone(),
                model_lock_id: Some(agr.model_lock_id.clone()),
                port_id: None,
                mcp_tool_name: "eis.reconcile_effect".into(),
                input_schema: schema_of_descriptor(descriptors, "reconcile_effect"),
                risk_level: "financial".into(),
                requires_confirmation: true,
                requires_mandate_approval: false,
                permitted: perm_rec,
                executable: perm_rec,
                denial_reason: den_rec,
                defaults: json!({ "effectId": eff.id }),
                expected_receipt_fields: receipt_fields_vec(),
            },
        );
    }
}

pub fn build_mcp_tools(
    descriptors: &[EisVerbDescriptor],
    active_evals: &[&EvaluatorSummary],
) -> Vec<Value> {
    let mut mcp_tools: Vec<Value> = descriptors
        .iter()
        .map(|d| {
            json!({
                "name": format!("eis.{}", d.verb),
                "description": d.description,
                "inputSchema": d.input_schema,
                "annotations": {
                    "readOnlyHint": !d.mutating,
                    "destructiveHint": d.risk_level == "irreversible",
                    "idempotentHint": true
                }
            })
        })
        .collect();
    for ev in active_evals {
        let mut schema = schema_of_descriptor(descriptors, "request_quote");
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.insert(
                "valuationPortId".into(),
                json!({ "type": "string", "const": ev.id }),
            );
            props.insert("evaluatorUnitSchema".into(), ev.unit_schema.clone());
        }
        mcp_tools.push(json!({
            "name": ev.mcp_tool_name,
            "description": format!(
                "Dynamic {} evaluator {}@{} (digest {}). Computes quote via EIS request_quote.",
                ev.runtime_kind, ev.port_id, ev.version, ev.artifact_digest
            ),
            "inputSchema": schema,
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "portId": ev.id,
                "runtimeKind": ev.runtime_kind,
                "artifactDigest": ev.artifact_digest,
            }
        }));
    }
    mcp_tools
}

/// Pure deterministic computation of HATEOAS ActionSpace & MCP tool descriptors from live Ring-0 state + Registry.
#[allow(clippy::too_many_arguments)]
pub fn compute_action_space(
    tenant: &str,
    principal_id: &str,
    project_lock: &ProjectLock,
    model_locks: &[ModelLock],
    offers: &[OfferVersion],
    pools: &[crate::allocation::ResourcePool],
    evaluators: &[EvaluatorSummary],
    agreement: Option<&Agreement>,
    obligations: &[(String, ObligationNode)],
    _edges: &[ObligationEdge],
    amendments: &[Amendment],
    meter_readings: &[MeterReading],
    outbox_effects: &[OutboxEffect],
    mandates: &[Mandate],
) -> ActionSpaceReport {
    let mut actions = Vec::new();
    let mut blocked_actions = Vec::new();
    let agreement_id = agreement.map(|a| a.id.clone());
    let descriptors = all_eis_verbs();
    let active_evals: Vec<&EvaluatorSummary> =
        evaluators.iter().filter(|e| e.status == "active").collect();

    push_discovery_and_binding_actions(
        &descriptors,
        pools,
        agreement_id.as_deref(),
        mandates,
        &mut actions,
        &mut blocked_actions,
    );
    push_offer_and_eval_actions(
        &descriptors,
        model_locks,
        offers,
        &active_evals,
        mandates,
        &mut actions,
        &mut blocked_actions,
    );
    push_commit_and_mandate_actions(&descriptors, mandates, &mut actions, &mut blocked_actions);
    if let Some(agr) = agreement {
        push_agreement_actions(
            &descriptors,
            agr,
            obligations,
            amendments,
            meter_readings,
            outbox_effects,
            mandates,
            &mut actions,
            &mut blocked_actions,
        );
    }
    let mcp_tools = build_mcp_tools(&descriptors, &active_evals);

    ActionSpaceReport {
        tenant: tenant.into(),
        actor: principal_id.into(),
        project_lock_digest: project_lock.lock_digest.clone(),
        agreement_id,
        actions,
        blocked_actions,
        evaluators: evaluators.to_vec(),
        mcp_tools,
    }
}

// ---------- Typed strict per-verb input payloads ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmptyArgs {}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct DiscoverOffersArgs {
    #[serde(alias = "model_id")]
    model_id: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct InspectActionSpaceArgs {
    #[serde(alias = "agreement_id")]
    agreement_id: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ReadLedgerStatementArgs {
    #[serde(alias = "agreement_id")]
    agreement_id: Option<String>,
    #[serde(alias = "account_id")]
    account_id: Option<String>,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReserveAllocationArgs {
    #[serde(alias = "pool_id")]
    pool_id: String,
    quantity: i64,
    #[serde(alias = "ttl_seconds")]
    ttl_seconds: i64,
    #[serde(default, alias = "slot_start_secs", alias = "slot_start_ms")]
    slot_start_secs: Option<i64>,
    #[serde(default, alias = "slot_end_secs", alias = "slot_end_ms")]
    slot_end_secs: Option<i64>,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RequestQuoteArgs {
    #[serde(alias = "offer_id")]
    offer_id: String,
    #[serde(alias = "offer_version")]
    offer_version: i32,
    #[serde(default, alias = "valuation_port_id")]
    valuation_port_id: Option<String>,
    #[serde(default, alias = "ttl_seconds")]
    ttl_seconds: Option<i64>,
    #[serde(alias = "valuation_input")]
    valuation_input: ValuationInput,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CommitAgreementArgs {
    #[serde(alias = "quote_id")]
    quote_id: String,
    #[serde(default, alias = "allocation_ids")]
    allocation_ids: Vec<String>,
    #[serde(default, alias = "party_ids")]
    party_ids: Vec<String>,
    #[serde(default, alias = "approval_digest")]
    approval_digest: Option<String>,
    #[serde(default, alias = "buyer_account_id")]
    buyer_account_id: Option<String>,
    #[serde(default, alias = "seller_account_id")]
    seller_account_id: Option<String>,
    #[serde(default, alias = "skip_initial_ledger")]
    skip_initial_ledger: Option<bool>,
    #[serde(default, alias = "ledger_transaction")]
    ledger_transaction: Option<LedgerTransaction>,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProposeAmendmentArgs {
    #[serde(alias = "agreement_id")]
    agreement_id: String,
    reason: String,
    #[serde(default, alias = "amendment_id")]
    amendment_id: Option<String>,
    #[serde(default, alias = "delta_dag")]
    delta_dag: Option<Value>,
    #[serde(default, alias = "delta_ledger")]
    delta_ledger: Option<LedgerTransaction>,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AcceptAmendmentArgs {
    #[serde(alias = "agreement_id")]
    agreement_id: String,
    #[serde(alias = "amendment_id")]
    amendment_id: String,
    #[serde(default, alias = "approval_digest")]
    approval_digest: Option<String>,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OutboxRequestSpec {
    #[serde(alias = "adapter_id")]
    adapter_id: String,
    action: String,
    #[serde(default)]
    payload: Value,
    #[serde(default)]
    dispatch_outside_tx: bool,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SubmitAttestationArgs {
    #[serde(alias = "agreement_id")]
    agreement_id: String,
    #[serde(alias = "obligation_id")]
    obligation_id: String,
    #[serde(alias = "attestation_type")]
    attestation_type: String,
    #[serde(alias = "proof_digest")]
    proof_digest: String,
    #[serde(default)]
    evidence: Value,
    #[serde(default, alias = "approval_digest")]
    approval_digest: Option<String>,
    #[serde(default, alias = "outbox_effect")]
    outbox_effect: Option<OutboxRequestSpec>,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecordMeterReadingArgs {
    #[serde(alias = "agreement_id")]
    agreement_id: String,
    #[serde(alias = "period_key")]
    period_key: String,
    #[serde(alias = "meter_key")]
    meter_key: String,
    quantity: i64,
    unit: String,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CloseBillingPeriodArgs {
    #[serde(alias = "agreement_id")]
    agreement_id: String,
    #[serde(alias = "period_key")]
    period_key: String,
    #[serde(default, alias = "valuation_port_id")]
    valuation_port_id: Option<String>,
    #[serde(default, alias = "unit_minor_per_unit")]
    unit_minor_per_unit: Option<i64>,
    #[serde(default, alias = "tax_bps")]
    tax_bps: Option<u32>,
    #[serde(default)]
    currency: Option<String>,
    #[serde(default, alias = "buyer_account_id")]
    buyer_account_id: Option<String>,
    #[serde(default, alias = "seller_account_id")]
    seller_account_id: Option<String>,
    #[serde(default, alias = "approval_digest")]
    approval_digest: Option<String>,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ApproveMandateActionArgs {
    #[serde(alias = "mandate_id")]
    mandate_id: String,
    #[serde(alias = "approval_digest")]
    approval_digest: String,
}

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReconcileEffectArgs {
    #[serde(alias = "effect_id")]
    effect_id: String,
    #[serde(default, alias = "approval_digest")]
    approval_digest: Option<String>,
}

/// Validate any canonical EIS verb and payload schema purely without database state.
pub fn validate_eis_payload(raw_operation: &str, args: Value) -> Result<&'static str, KernelError> {
    let verb = normalize_eis_verb_name(raw_operation)
        .ok_or_else(|| KernelError::validation(format!("unknown EIS verb '{raw_operation}'")))?;
    match verb {
        "inspect_project_lock" => {
            let _: EmptyArgs = parse_typed_args(verb, args)?;
        }
        "discover_offers" => {
            let _: DiscoverOffersArgs = parse_typed_args(verb, args)?;
        }
        "inspect_action_space" => {
            let _: InspectActionSpaceArgs = parse_typed_args(verb, args)?;
        }
        "read_ledger_statement" => {
            let _: ReadLedgerStatementArgs = parse_typed_args(verb, args)?;
        }
        "reserve_allocation" => {
            let _: ReserveAllocationArgs = parse_typed_args(verb, args)?;
        }
        "request_quote" => {
            let _: RequestQuoteArgs = parse_typed_args(verb, args)?;
        }
        "commit_agreement" => {
            let _: CommitAgreementArgs = parse_typed_args(verb, args)?;
        }
        "propose_amendment" => {
            let _: ProposeAmendmentArgs = parse_typed_args(verb, args)?;
        }
        "accept_amendment" => {
            let _: AcceptAmendmentArgs = parse_typed_args(verb, args)?;
        }
        "submit_attestation" => {
            let _: SubmitAttestationArgs = parse_typed_args(verb, args)?;
        }
        "record_meter_reading" => {
            let _: RecordMeterReadingArgs = parse_typed_args(verb, args)?;
        }
        "close_billing_period" => {
            let _: CloseBillingPeriodArgs = parse_typed_args(verb, args)?;
        }
        "approve_mandate_action" => {
            let _: ApproveMandateActionArgs = parse_typed_args(verb, args)?;
        }
        "reconcile_effect" => {
            let _: ReconcileEffectArgs = parse_typed_args(verb, args)?;
        }
        other => {
            return Err(KernelError::validation(format!(
                "unknown EIS verb '{other}'"
            )));
        }
    }
    Ok(verb)
}

#[derive(Debug, Default, Deserialize)]
#[cfg(all(feature = "postgres", feature = "wasm"))]
#[serde(default, rename_all = "camelCase")]
struct PersistedWasmMetadata {
    source_wat: String,
}

/// Compile and persistently register an external Wasm/WAT ValuationPort into both PostgreSQL & active KernelRegistry.
#[cfg(all(feature = "postgres", feature = "wasm"))]
pub async fn register_wasm_evaluator_persistent(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    tenant: &str,
    port_id: &str,
    version: &str,
    source_wat: &str,
    unit_schema: Value,
) -> Result<EvaluatorSummary, KernelError> {
    let port = Arc::new(WasmValuationPort::from_wat(
        port_id,
        version,
        source_wat,
        WasmResourceBudget::default(),
    )?);
    let port_meta = port.port_id().clone();
    store
        .register_evaluator_with_metadata(
            tenant,
            &port_meta,
            unit_schema.clone(),
            json!({ "sourceWat": source_wat }),
        )
        .await?;
    {
        let mut guard = registry
            .write()
            .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?;
        if let Some(existing) = guard.valuation(&port_meta.port_id) {
            if existing.port_id().digest != port_meta.digest {
                return Err(KernelError::conflict(format!(
                    "valuation port '{}' already registered with different digest",
                    port_meta.port_id
                )));
            }
        } else {
            guard.register_valuation(port)?;
        }
    }
    Ok(EvaluatorSummary {
        id: format!("{}@{}", port_meta.port_id, port_meta.version),
        mcp_tool_name: port_mcp_tool_name(&port_meta.port_id, &port_meta.version),
        port_id: port_meta.port_id,
        version: port_meta.version,
        runtime_kind: "wasm".into(),
        artifact_digest: port_meta.digest,
        unit_schema,
        status: "active".into(),
    })
}

/// Collect active runtime + persisted evaluators for a tenant, hydrating persisted Wasm modules on cache miss.
#[cfg(feature = "postgres")]
pub async fn sync_and_collect_evaluators(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    tenant: &str,
) -> Result<Vec<EvaluatorSummary>, KernelError> {
    let persisted: Vec<StoredEvaluator> = store.list_evaluators(tenant).await?;

    #[cfg(feature = "wasm")]
    for row in &persisted {
        if row.runtime_kind == "wasm" {
            let already_loaded = registry
                .read()
                .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?
                .valuation(&row.port_id)
                .is_some();
            if !already_loaded
                && let Ok(meta) =
                    serde_json::from_value::<PersistedWasmMetadata>(row.metadata.clone())
                && !meta.source_wat.trim().is_empty()
            {
                let port = Arc::new(WasmValuationPort::from_wat(
                    &row.port_id,
                    &row.version,
                    &meta.source_wat,
                    WasmResourceBudget::default(),
                )?);
                if port.port_id().digest != row.artifact_digest {
                    return Err(KernelError::conflict(format!(
                        "persisted Wasm evaluator '{}' digest mismatch against verified binary",
                        row.id
                    )));
                }
                let mut guard = registry
                    .write()
                    .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?;
                if guard.valuation(&row.port_id).is_none() {
                    guard.register_valuation(port)?;
                }
            }
        }
    }

    let mut out: Vec<EvaluatorSummary> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for row in persisted {
        seen.insert(row.id.clone());
        out.push(EvaluatorSummary {
            mcp_tool_name: port_mcp_tool_name(&row.port_id, &row.version),
            id: row.id,
            port_id: row.port_id,
            version: row.version,
            runtime_kind: row.runtime_kind,
            artifact_digest: row.artifact_digest,
            unit_schema: row.unit_schema,
            status: row.status,
        });
    }

    let guard = registry
        .read()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?;
    for (_, port) in guard.valuation_entries() {
        let meta = port.port_id();
        let full_id = format!("{}@{}", meta.port_id, meta.version);
        if !seen.contains(&full_id) {
            out.push(EvaluatorSummary {
                mcp_tool_name: port_mcp_tool_name(&meta.port_id, &meta.version),
                id: full_id,
                port_id: meta.port_id.clone(),
                version: meta.version.clone(),
                runtime_kind: match meta.runtime_kind {
                    PortRuntimeKind::NativeRust => "rust".into(),
                    PortRuntimeKind::WasmComponent => "wasm".into(),
                },
                artifact_digest: meta.digest.clone(),
                unit_schema: json!({}),
                status: "active".into(),
            });
        }
    }
    Ok(out)
}

#[cfg(feature = "postgres")]
fn resolve_valuation_port(
    registry: &Arc<RwLock<KernelRegistry>>,
    requested: Option<&str>,
    evaluators: &[EvaluatorSummary],
) -> Result<Arc<dyn ValuationPort>, KernelError> {
    let guard = registry
        .read()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?;
    if let Some(req) = requested.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(p) = guard.valuation(req) {
            return Ok(p);
        }
        let bare = req.split('@').next().unwrap_or(req);
        if let Some(p) = guard.valuation(bare) {
            return Ok(p);
        }
        if let Some(matched) = evaluators.iter().find(|e| {
            e.status == "active" && (e.id == req || e.port_id == req || e.mcp_tool_name == req)
        }) && let Some(p) = guard.valuation(&matched.port_id)
        {
            return Ok(p);
        }
        return Err(KernelError::validation(format!(
            "missing binding: valuation port '{req}' is not registered"
        )));
    }
    if let Some(first) = evaluators.iter().find(|e| e.status == "active")
        && let Some(p) = guard.valuation(&first.port_id)
    {
        return Ok(p);
    }
    guard
        .valuation_entries()
        .into_iter()
        .next()
        .map(|(_, p)| p)
        .ok_or_else(|| KernelError::validation("no active ValuationPort registered"))
}

#[cfg(feature = "postgres")]
fn resolve_valuation_port_including_retired(
    registry: &Arc<RwLock<KernelRegistry>>,
    requested: &str,
) -> Result<Arc<dyn ValuationPort>, KernelError> {
    let guard = registry
        .read()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?;
    let bare = requested.split('@').next().unwrap_or(requested);
    if let Some(p) = guard.valuation(requested).or_else(|| guard.valuation(bare)) {
        return Ok(p);
    }
    Err(KernelError::validation(format!(
        "pinned valuation port '{requested}' missing from KernelRegistry"
    )))
}

/// Build an ActionSpaceReport against live PostgreSQL Ring-0 kernel tables and active KernelRegistry.
#[cfg(feature = "postgres")]
pub async fn build_action_space_report(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    project_lock: &ProjectLock,
    scope: &RequestScope,
    agreement_id: Option<&str>,
) -> Result<ActionSpaceReport, KernelError> {
    let evaluators = sync_and_collect_evaluators(store, registry, &scope.tenant).await?;
    let model_locks = store.list_model_locks(&scope.tenant).await?;
    let pools = store.list_resource_pools(&scope.tenant).await?;
    let mandates = store
        .list_mandates(&scope.tenant, Some(&scope.principal_id))
        .await?;
    let sale = buyer::Sale {
        registry,
        evaluators: &evaluators,
        locks: &model_locks,
        mandates: &mandates,
    };
    let offers = buyer::listed_offers(scope, &sale, store.list_offers(&scope.tenant, None).await?);

    let (agreement, obligations, edges, amendments, readings, effects) =
        if let Some(aid) = agreement_id.filter(|s| !s.trim().is_empty()) {
            buyer::own_agreement(store, scope, aid).await?;
            let agr = store.get_agreement(&scope.tenant, aid).await?;
            let obs = store.list_obligations(&scope.tenant, aid).await?;
            let edg = store.list_obligation_edges(&scope.tenant, aid).await?;
            let ams = store.list_amendments(&scope.tenant, aid).await?;
            let rd = store.list_meter_readings(&scope.tenant, aid).await?;
            let ef = store.list_outbox_effects(&scope.tenant, aid).await?;
            (Some(agr), obs, edg, ams, rd, ef)
        } else {
            (
                None,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )
        };

    let mut report = compute_action_space(
        &scope.tenant,
        &scope.principal_id,
        project_lock,
        &model_locks,
        &offers,
        &pools,
        &evaluators,
        agreement.as_ref(),
        &obligations,
        &edges,
        &amendments,
        &readings,
        &effects,
        &mandates,
    );
    let speaks_for_buyer = match &agreement {
        Some(agreement) if buyer::is_storefront(scope) => {
            buyer::is_buyer_of(store, scope, &agreement.id).await?
        }
        _ => false,
    };
    let offered = buyer::Offered {
        sale: &sale,
        offers: &offers,
        obligations: &obligations,
        buyer: speaks_for_buyer,
    };
    buyer::shape(&mut report, scope, &offered);
    Ok(report)
}

fn parse_typed_args<T: for<'de> Deserialize<'de>>(
    verb: &str,
    args: Value,
) -> Result<T, KernelError> {
    let normalized = if args.is_null() { json!({}) } else { args };
    serde_json::from_value(normalized)
        .map_err(|e| KernelError::validation(format!("invalid schema for EIS verb '{verb}': {e}")))
}

/// Real per-phase execution measurements captured during [`execute_eis_verb_traced`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EisExecutionTrace {
    pub acid_tx_duration_us: u64,
    pub outbox_recorded: bool,
    pub outbox_duration_us: u64,
    pub outbox_effect_id: Option<String>,
    pub effect_adapter_invoked: bool,
    pub effect_adapter_duration_us: u64,
    pub effect_adapter_id: Option<String>,
}

/// Fail-closed Ring-0 PostgreSQL EIS dispatcher shared identically by HTTP, SDK, CLI, and MCP.
#[cfg(feature = "postgres")]
#[allow(clippy::too_many_arguments)]
pub async fn execute_eis_verb(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    project_lock: &ProjectLock,
    scope: RequestScope,
    raw_operation: &str,
    args: Value,
    idempotency: IdempotencyKey,
) -> Result<OperationReceipt, KernelError> {
    execute_eis_verb_traced(
        store,
        registry,
        project_lock,
        scope,
        raw_operation,
        args,
        idempotency,
    )
    .await
    .map(|(receipt, _)| receipt)
}

/// Fail-closed Ring-0 PostgreSQL EIS dispatcher returning both the receipt and real phase durations.
#[cfg(feature = "postgres")]
struct EisExecState {
    revision: i64,
    affected_ids: Vec<String>,
    events: Vec<String>,
    external_status: Option<String>,
    agreement_hint: Option<String>,
    exec_trace: EisExecutionTrace,
}

#[cfg(feature = "postgres")]
#[allow(clippy::too_many_arguments)]
async fn eis_exec_discovery_verb(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    project_lock: &ProjectLock,
    scope: &RequestScope,
    evaluators: &[EvaluatorSummary],
    canonical_verb: &str,
    args: Value,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    match canonical_verb {
        "inspect_project_lock" => {
            let _: EmptyArgs = parse_typed_args(canonical_verb, args)?;
            let model_locks = store.list_model_locks(&scope.tenant).await?;
            st.affected_ids.push(project_lock.project_id.clone());
            Ok(json!({
                "projectLock": project_lock,
                "modelLocks": model_locks.iter().map(|m| json!({
                    "id": m.id,
                    "modelId": m.model_id,
                    "version": m.version,
                    "digest": m.digest,
                    "parameters": m.definition.parameters,
                })).collect::<Vec<_>>(),
                "evaluators": evaluators,
            }))
        }
        "discover_offers" => {
            let parsed: DiscoverOffersArgs = parse_typed_args(canonical_verb, args)?;
            let model_locks = store.list_model_locks(&scope.tenant).await?;
            let mandates = store
                .list_mandates(&scope.tenant, Some(&scope.principal_id))
                .await?;
            let sale = buyer::Sale {
                registry,
                evaluators,
                locks: &model_locks,
                mandates: &mandates,
            };
            let offers = buyer::listed_offers(
                scope,
                &sale,
                store
                    .list_offers(&scope.tenant, parsed.model_id.as_deref())
                    .await?,
            );
            let lock_map: BTreeMap<&str, &ModelLock> =
                model_locks.iter().map(|m| (m.id.as_str(), m)).collect();
            let enriched: Vec<Value> = offers
                .iter()
                .map(|o| {
                    st.affected_ids.push(o.id.clone());
                    let ml = lock_map.get(o.model_lock_id.as_str());
                    json!({
                        "offer": o,
                        "modelLockDigest": ml.map(|m| m.digest.as_str()),
                        "parameterSchemas": ml.map(|m| &m.definition.parameters),
                        "obligations": ml.map(|m| &m.definition.obligations),
                    })
                })
                .collect();
            Ok(json!({ "offers": enriched, "evaluators": evaluators }))
        }
        "inspect_action_space" => {
            let parsed: InspectActionSpaceArgs = parse_typed_args(canonical_verb, args)?;
            st.agreement_hint = parsed.agreement_id.clone();
            let report = build_action_space_report(
                store,
                registry,
                project_lock,
                scope,
                parsed.agreement_id.as_deref(),
            )
            .await?;
            if let Some(aid) = &parsed.agreement_id {
                st.affected_ids.push(aid.clone());
            } else {
                st.affected_ids.push(scope.tenant.clone());
            }
            serde_json::to_value(&report)
                .map_err(|e| KernelError::internal(format!("serialize action space failed: {e}")))
        }
        _ => {
            let parsed: ReadLedgerStatementArgs = parse_typed_args(canonical_verb, args)?;
            st.agreement_hint = parsed.agreement_id.clone();
            let mut accounts = store
                .read_ledger_accounts(&scope.tenant, parsed.agreement_id.as_deref())
                .await?;
            let mut txs = store
                .list_ledger_transactions(&scope.tenant, parsed.agreement_id.as_deref())
                .await?;
            let agreement_net = net_by_unit(&txs);
            buyer::own_statement(
                store,
                scope,
                parsed.agreement_id.as_deref(),
                &mut accounts,
                &mut txs,
            )
            .await?;
            if let Some(acc_filter) = parsed.account_id.as_deref() {
                accounts.retain(|a| a.id == acc_filter);
            }
            for a in &accounts {
                st.affected_ids.push(a.id.clone());
            }
            let net_by_unit: BTreeMap<String, i64> =
                if parsed.agreement_id.is_some() && parsed.account_id.is_none() {
                    agreement_net
                } else {
                    accounts.iter().fold(BTreeMap::new(), |mut acc, a| {
                        *acc.entry(a.unit.clone()).or_insert(0) += a.balance_minor;
                        acc
                    })
                };
            Ok(json!({
                "accounts": accounts,
                "transactions": txs,
                "conservedNetByUnit": net_by_unit,
            }))
        }
    }
}

/// The signed sum of all entries per unit; zero in every unit when the postings balance.
#[cfg(feature = "postgres")]
fn net_by_unit(transactions: &[LedgerTransaction]) -> BTreeMap<String, i64> {
    let mut net = BTreeMap::new();
    for entry in transactions.iter().flat_map(|tx| &tx.entries) {
        let signed = match entry.side {
            crate::ledger::EntrySide::Debit => entry.amount_minor,
            crate::ledger::EntrySide::Credit => -entry.amount_minor,
        };
        *net.entry(entry.unit.clone()).or_insert(0) += signed;
    }
    net
}

#[cfg(feature = "postgres")]
async fn eis_exec_commit_agreement(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    let parsed: CommitAgreementArgs = parse_typed_args("commit_agreement", args)?;
    let quote = store.get_quote(&scope.tenant, &parsed.quote_id).await?;
    store
        .authorize_mandate(
            &scope.tenant,
            &scope.principal_id,
            "commit_agreement",
            Some((quote.total_minor, &quote.currency)),
            parsed.approval_digest.as_deref(),
        )
        .await?;
    if let Some(existing_agr) = store
        .find_agreement_by_idempotency(&scope.tenant, idem_str)
        .await?
    {
        st.revision = existing_agr.revision;
        st.agreement_hint = Some(existing_agr.id.clone());
        st.affected_ids.push(existing_agr.id.clone());
        st.events.push("kernel.agreement.replayed".into());
        return Ok(json!({ "agreement": existing_agr }));
    }
    let offers = store.list_offers(&scope.tenant, None).await?;
    let offer = offers
        .iter()
        .find(|o| o.id == quote.offer_id && o.offer_version == quote.offer_version)
        .ok_or_else(|| KernelError::validation("quote references missing offer version"))?;
    let model_lock = store
        .get_model_lock(&scope.tenant, &offer.model_lock_id)
        .await?;
    let mut party_set: BTreeSet<String> = parsed.party_ids.into_iter().collect();
    party_set.insert(scope.principal_id.clone());
    for ob in &model_lock.definition.obligations {
        party_set.insert(ob.debtor_party.clone());
        party_set.insert(ob.creditor_party.clone());
    }
    let mut pinned = BTreeMap::new();
    let quote_port_digest = quote
        .valuation_output
        .get("portDigest")
        .and_then(Value::as_str);
    let quote_port_id = quote.valuation_output.get("portId").and_then(Value::as_str);
    for (eval_id, port) in registry
        .read()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?
        .valuation_entries()
    {
        let matches_digest = quote_port_digest.is_some_and(|d| port.port_id().digest == d);
        let matches_id =
            quote_port_id.is_some_and(|id| eval_id == id || port.port_id().port_id == id);
        if matches_digest || matches_id {
            pinned.insert(
                port.port_id().port_id.clone(),
                port.port_id().digest.clone(),
            );
        }
    }
    let initial_ledger = if let Some(explicit_tx) = parsed.ledger_transaction {
        Some(explicit_tx)
    } else if !parsed.skip_initial_ledger.unwrap_or(false) && quote.total_minor > 0 {
        let buyer_acct = parsed
            .buyer_account_id
            .unwrap_or_else(|| format!("acct:ar:{}:{}", quote.id, quote.currency));
        let seller_acct = parsed
            .seller_account_id
            .unwrap_or_else(|| format!("acct:rev:{}:{}", model_lock.model_id, quote.currency));
        store
            .ensure_ledger_account(&LedgerAccount {
                tenant: scope.tenant.clone(),
                id: buyer_acct.clone(),
                agreement_id: None,
                holder_ref: scope.principal_id.clone(),
                account_kind: "receivable".into(),
                unit: quote.currency.clone(),
                balance_minor: 0,
                revision: 1,
            })
            .await?;
        store
            .ensure_ledger_account(&LedgerAccount {
                tenant: scope.tenant.clone(),
                id: seller_acct.clone(),
                agreement_id: None,
                holder_ref: "counterparty".into(),
                account_kind: "revenue".into(),
                unit: quote.currency.clone(),
                balance_minor: 0,
                revision: 1,
            })
            .await?;
        Some(LedgerTransaction {
            tenant: scope.tenant.clone(),
            id: format!("ltx-commit-{}", &idem_str[..idem_str.len().min(32)]),
            agreement_id: None,
            idempotency_key: format!("ledger:commit:{idem_str}"),
            description: format!("EIS commit agreement ledger recognition ({})", quote.id),
            reversals_tx_id: None,
            entries: vec![
                LedgerEntry::debit(buyer_acct, &quote.currency, quote.total_minor),
                LedgerEntry::credit(seller_acct, &quote.currency, quote.total_minor),
            ],
        })
    } else {
        None
    };
    let agr = store
        .commit_agreement(
            &scope.tenant,
            &quote.id,
            &parsed.allocation_ids,
            party_set.into_iter().collect(),
            pinned,
            initial_ledger,
            Vec::new(),
            idem_str,
        )
        .await?;
    st.revision = agr.revision;
    st.agreement_hint = Some(agr.id.clone());
    st.affected_ids.push(agr.id.clone());
    st.affected_ids.push(quote.id.clone());
    st.events.push("kernel.agreement.committed".into());
    Ok(json!({ "agreement": agr }))
}

#[cfg(feature = "postgres")]
#[allow(clippy::too_many_arguments)]
async fn eis_exec_binding_verb(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    evaluators: &[EvaluatorSummary],
    canonical_verb: &str,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    match canonical_verb {
        "reserve_allocation" => {
            let parsed: ReserveAllocationArgs = parse_typed_args(canonical_verb, args)?;
            store
                .authorize_mandate(
                    &scope.tenant,
                    &scope.principal_id,
                    canonical_verb,
                    None,
                    None,
                )
                .await?;
            let window = match (parsed.slot_start_secs, parsed.slot_end_secs) {
                (Some(s), Some(e)) => Some(TimeWindow::new(s, e)?),
                (None, None) => None,
                _ => {
                    return Err(KernelError::validation(
                        "slotStartSecs and slotEndSecs must both be provided together",
                    ));
                }
            };
            let alloc = store
                .reserve_allocation(
                    &scope.tenant,
                    &parsed.pool_id,
                    &scope.principal_id,
                    parsed.quantity,
                    parsed.ttl_seconds,
                    window,
                    idem_str,
                )
                .await?;
            st.revision = alloc.revision;
            st.affected_ids.push(alloc.id.clone());
            st.affected_ids.push(alloc.pool_id.clone());
            st.events.push("kernel.allocation.reserved".into());
            Ok(json!({ "allocation": alloc }))
        }
        "request_quote" => {
            let parsed: RequestQuoteArgs = parse_typed_args(canonical_verb, args)?;
            let port =
                resolve_valuation_port(registry, parsed.valuation_port_id.as_deref(), evaluators)?;
            let _pre_val = port
                .evaluate(parsed.valuation_input.clone())
                .map_err(|e| KernelError::validation(format!("valuation rejected input: {e}")))?;
            store
                .authorize_mandate(
                    &scope.tenant,
                    &scope.principal_id,
                    canonical_verb,
                    None,
                    None,
                )
                .await?;
            let quote_id = format!(
                "q-{}",
                &crate::traits::canonical_sha256(&(
                    &scope.tenant,
                    &parsed.offer_id,
                    parsed.offer_version,
                    idem_str
                ))
                .map_err(KernelError::internal)?[..16]
            );
            let existing = store.get_quote(&scope.tenant, &quote_id).await.ok();
            let quote = if let Some(q) = existing {
                q
            } else {
                store
                    .create_quote(
                        &scope.tenant,
                        &quote_id,
                        &parsed.offer_id,
                        parsed.offer_version,
                        &scope.principal_id,
                        port.as_ref(),
                        parsed.valuation_input,
                        parsed.ttl_seconds.unwrap_or(validity::DEFAULT_QUOTE_SECS),
                    )
                    .await?
            };
            st.affected_ids.push(quote.id.clone());
            st.events.push("kernel.quote.created".into());
            Ok(json!({ "quote": quote, "valuationPort": port.port_id() }))
        }
        "commit_agreement" => {
            eis_exec_commit_agreement(store, registry, scope, args, idem_str, st).await
        }
        "propose_amendment" => eis_exec_propose_amendment(store, scope, args, idem_str, st).await,
        _ => eis_exec_accept_amendment(store, scope, args, st).await,
    }
}

#[cfg(feature = "postgres")]
async fn eis_exec_propose_amendment(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    let parsed: ProposeAmendmentArgs = parse_typed_args("propose_amendment", args)?;
    store
        .authorize_mandate(
            &scope.tenant,
            &scope.principal_id,
            "propose_amendment",
            None,
            None,
        )
        .await?;
    let existing_ams = store
        .list_amendments(&scope.tenant, &parsed.agreement_id)
        .await?;
    let next_seq = existing_ams
        .iter()
        .map(|a| a.amendment_seq)
        .max()
        .unwrap_or(0)
        + 1;
    let am_id = parsed.amendment_id.unwrap_or_else(|| {
        format!(
            "am-{}",
            &crate::traits::canonical_sha256(&(&parsed.agreement_id, idem_str))
                .unwrap_or_else(|_| uuid::Uuid::new_v4().to_string())[..16]
        )
    });
    let delta_dag_val = parsed.delta_dag.unwrap_or_else(|| {
        json!({
            "reason": parsed.reason,
            "add_nodes": [],
            "add_edges": []
        })
    });
    let delta_ledger_val = parsed
        .delta_ledger
        .as_ref()
        .map(|tx| serde_json::to_value(tx).unwrap_or_default())
        .unwrap_or_else(|| json!({}));
    let digest = crate::traits::canonical_sha256(&(
        &parsed.agreement_id,
        next_seq,
        &delta_dag_val,
        &delta_ledger_val,
    ))
    .map_err(KernelError::internal)?;
    let am = store
        .propose_amendment(&Amendment {
            tenant: scope.tenant.clone(),
            id: am_id,
            agreement_id: parsed.agreement_id.clone(),
            amendment_seq: next_seq,
            delta_dag: delta_dag_val,
            delta_ledger: delta_ledger_val,
            state: "proposed".into(),
            proposer_principal_id: scope.principal_id.clone(),
            approved_by_principal_id: None,
            digest,
            idempotency_key: idem_str.to_string(),
        })
        .await?;
    st.agreement_hint = Some(parsed.agreement_id.clone());
    st.affected_ids.push(am.id.clone());
    st.affected_ids.push(parsed.agreement_id);
    st.events.push("kernel.amendment.proposed".into());
    Ok(json!({ "amendment": am }))
}

#[cfg(feature = "postgres")]
async fn eis_exec_accept_amendment(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    let parsed: AcceptAmendmentArgs = parse_typed_args("accept_amendment", args)?;
    store
        .authorize_mandate(
            &scope.tenant,
            &scope.principal_id,
            "accept_amendment",
            None,
            parsed.approval_digest.as_deref(),
        )
        .await?;
    let am = store
        .get_amendment(&scope.tenant, &parsed.amendment_id)
        .await?;
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct DeltaDagWire {
        add_nodes: Vec<ObligationNode>,
        add_edges: Vec<ObligationEdge>,
    }
    let dag_wire: DeltaDagWire = serde_json::from_value(am.delta_dag.clone()).unwrap_or_default();
    let delta_ledger: Option<LedgerTransaction> = if am.delta_ledger.is_object()
        && am
            .delta_ledger
            .get("entries")
            .and_then(Value::as_array)
            .is_some()
    {
        Some(
            serde_json::from_value(am.delta_ledger.clone()).map_err(|e| {
                KernelError::validation(format!("invalid amendment deltaLedger: {e}"))
            })?,
        )
    } else {
        None
    };
    let updated = store
        .accept_amendment(
            &scope.tenant,
            &parsed.agreement_id,
            &parsed.amendment_id,
            &scope.principal_id,
            AmendmentDelta {
                added_obligations: dag_wire.add_nodes,
                added_edges: dag_wire.add_edges,
                cancel_node_keys: Vec::new(),
                ledger_tx: delta_ledger,
                effects: Vec::new(),
            },
        )
        .await?;
    st.revision = updated.revision;
    st.agreement_hint = Some(updated.id.clone());
    st.affected_ids.push(updated.id.clone());
    st.affected_ids.push(parsed.amendment_id);
    st.events.push("kernel.amendment.accepted".into());
    Ok(json!({ "agreement": updated }))
}

#[cfg(feature = "postgres")]
async fn eis_exec_submit_attestation(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    let parsed: SubmitAttestationArgs = parse_typed_args("submit_attestation", args)?;
    store
        .authorize_mandate(
            &scope.tenant,
            &scope.principal_id,
            "submit_attestation",
            None,
            parsed.approval_digest.as_deref(),
        )
        .await?;
    stated_proof("evidence", &parsed.evidence)?;
    if let Some(effect) = &parsed.outbox_effect {
        PgKernelStore::admit_effect(&effect.adapter_id, &effect.action, &effect.payload)?;
    }
    let att_id = format!(
        "att-{}",
        &crate::traits::canonical_sha256(&(&parsed.agreement_id, &parsed.obligation_id, idem_str))
            .unwrap_or_else(|_| uuid::Uuid::new_v4().to_string())[..16]
    );
    let attester = buyer::speaks_for(store, scope, &parsed.agreement_id).await?;
    let (stored_att, newly_satisfied) = store
        .submit_attestation(&Attestation {
            tenant: scope.tenant.clone(),
            id: att_id,
            agreement_id: parsed.agreement_id.clone(),
            obligation_id: parsed.obligation_id.clone(),
            attester_principal_id: attester,
            attestation_type: parsed.attestation_type,
            proof_digest: parsed.proof_digest,
            evidence: parsed.evidence,
            idempotency_key: idem_str.to_string(),
        })
        .await?;
    let mut dispatched_effect: Option<OutboxEffect> = None;
    if let Some(eff_spec) = parsed.outbox_effect {
        let outbox_started = std::time::Instant::now();
        let eff = store
            .enqueue_outbox_effect(&NewOutboxEffect {
                tenant: scope.tenant.clone(),
                id: format!(
                    "eff-{}",
                    &crate::traits::canonical_sha256(&(
                        &parsed.agreement_id,
                        &eff_spec.action,
                        idem_str
                    ))
                    .unwrap_or_else(|_| uuid::Uuid::new_v4().to_string())[..16]
                ),
                agreement_id: Some(parsed.agreement_id.clone()),
                obligation_id: Some(parsed.obligation_id.clone()),
                adapter_id: eff_spec.adapter_id.clone(),
                action: eff_spec.action,
                payload: eff_spec.payload,
                idempotency_key: format!("eff:{idem_str}"),
            })
            .await?;
        st.exec_trace.outbox_recorded = true;
        st.exec_trace.outbox_duration_us = outbox_started.elapsed().as_micros() as u64;
        st.exec_trace.outbox_effect_id = Some(eff.id.clone());
        st.exec_trace.effect_adapter_id = Some(eff_spec.adapter_id.clone());
        if eff_spec.dispatch_outside_tx {
            let adapter_opt = registry
                .read()
                .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?
                .effect_adapter(&eff_spec.adapter_id);
            if let Some(adapter) = adapter_opt {
                let adapter_started = std::time::Instant::now();
                let updated = store
                    .dispatch_effect_outside_tx(&scope.tenant, &eff.id, adapter.as_ref())
                    .await?;
                st.exec_trace.effect_adapter_invoked = true;
                st.exec_trace.effect_adapter_duration_us =
                    adapter_started.elapsed().as_micros() as u64;
                st.external_status = Some(format!("{:?}", updated.state).to_lowercase());
                dispatched_effect = Some(updated);
            } else {
                st.external_status = Some("pending".into());
                dispatched_effect = Some(eff);
            }
        } else {
            st.external_status = Some(format!("{:?}", eff.state).to_lowercase());
            dispatched_effect = Some(eff);
        }
    }
    st.agreement_hint = Some(parsed.agreement_id.clone());
    st.affected_ids.push(stored_att.id.clone());
    st.affected_ids.push(parsed.obligation_id);
    st.events.push("kernel.attestation.submitted".into());
    Ok(json!({
        "attestation": stored_att,
        "newlySatisfied": newly_satisfied,
        "outboxEffect": dispatched_effect,
    }))
}

#[cfg(feature = "postgres")]
async fn eis_exec_close_billing_period(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    let parsed: CloseBillingPeriodArgs = parse_typed_args("close_billing_period", args)?;
    let agr = store
        .get_agreement(&scope.tenant, &parsed.agreement_id)
        .await?;
    let requested_port = parsed
        .valuation_port_id
        .as_deref()
        .or_else(|| {
            agr.pinned_provider_digests
                .keys()
                .next()
                .map(String::as_str)
        })
        .ok_or_else(|| {
            KernelError::validation("valuationPortId required to close billing period")
        })?;
    let port = resolve_valuation_port_including_retired(registry, requested_port)?;
    if let Some(pinned_digest) = agr.pinned_provider_digests.get(&port.port_id().port_id)
        && pinned_digest != &port.port_id().digest
    {
        return Err(KernelError::conflict(format!(
            "valuation port '{}' digest does not match agreement pinned provider digest",
            port.port_id().port_id
        )));
    }
    let unit_minor = parsed.unit_minor_per_unit.unwrap_or(100);
    let currency = parsed.currency.unwrap_or_else(|| "EUR".into());
    let buyer_acct = parsed
        .buyer_account_id
        .unwrap_or_else(|| format!("acct:ar:{}:{}", agr.id, currency));
    let seller_acct = parsed
        .seller_account_id
        .unwrap_or_else(|| format!("acct:rev:{}:{}", agr.id, currency));
    store
        .authorize_mandate(
            &scope.tenant,
            &scope.principal_id,
            "close_billing_period",
            None,
            parsed.approval_digest.as_deref(),
        )
        .await?;
    store
        .ensure_ledger_account(&LedgerAccount {
            tenant: scope.tenant.clone(),
            id: buyer_acct.clone(),
            agreement_id: Some(agr.id.clone()),
            holder_ref: scope.principal_id.clone(),
            account_kind: "receivable".into(),
            unit: currency.clone(),
            balance_minor: 0,
            revision: 1,
        })
        .await?;
    store
        .ensure_ledger_account(&LedgerAccount {
            tenant: scope.tenant.clone(),
            id: seller_acct.clone(),
            agreement_id: Some(agr.id.clone()),
            holder_ref: "counterparty".into(),
            account_kind: "revenue".into(),
            unit: currency.clone(),
            balance_minor: 0,
            revision: 1,
        })
        .await?;
    let (ltx, total_qty) = store
        .close_billing_period(
            &scope.tenant,
            &parsed.agreement_id,
            &parsed.period_key,
            port.as_ref(),
            &buyer_acct,
            &seller_acct,
            unit_minor,
            parsed.tax_bps.unwrap_or(0),
            &currency,
            idem_str,
        )
        .await?;
    st.agreement_hint = Some(agr.id.clone());
    st.affected_ids.push(agr.id);
    if let Some(ref t) = ltx {
        st.affected_ids.push(t.id.clone());
    }
    st.events.push("kernel.billing_period.closed".into());
    Ok(json!({
        "periodKey": parsed.period_key,
        "totalQuantity": total_qty,
        "ledgerTransaction": ltx,
    }))
}

#[cfg(feature = "postgres")]
async fn eis_exec_execution_verb(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    canonical_verb: &str,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState,
) -> Result<Value, KernelError> {
    match canonical_verb {
        "submit_attestation" => {
            eis_exec_submit_attestation(store, registry, scope, args, idem_str, st).await
        }
        "record_meter_reading" => {
            let parsed: RecordMeterReadingArgs = parse_typed_args(canonical_verb, args)?;
            store
                .authorize_mandate(
                    &scope.tenant,
                    &scope.principal_id,
                    canonical_verb,
                    None,
                    None,
                )
                .await?;
            let mr_id = format!(
                "mr-{}",
                &crate::traits::canonical_sha256(&(
                    &parsed.agreement_id,
                    &parsed.period_key,
                    idem_str
                ))
                .unwrap_or_else(|_| uuid::Uuid::new_v4().to_string())[..16]
            );
            let inserted = store
                .record_meter_reading(&MeterReading {
                    tenant: scope.tenant.clone(),
                    id: mr_id.clone(),
                    agreement_id: parsed.agreement_id.clone(),
                    period_key: parsed.period_key,
                    meter_key: parsed.meter_key,
                    quantity: parsed.quantity,
                    unit: parsed.unit,
                    idempotency_key: idem_str.to_string(),
                    period_closed: false,
                })
                .await?;
            st.agreement_hint = Some(parsed.agreement_id);
            st.affected_ids.push(mr_id);
            st.events.push("kernel.meter_reading.recorded".into());
            Ok(json!({ "recorded": inserted }))
        }
        "close_billing_period" => {
            eis_exec_close_billing_period(store, registry, scope, args, idem_str, st).await
        }
        "approve_mandate_action" => {
            let parsed: ApproveMandateActionArgs = parse_typed_args(canonical_verb, args)?;
            let caller_mandates = store
                .list_mandates(&scope.tenant, Some(&scope.principal_id))
                .await?;
            let has_approver = caller_mandates.iter().any(|m| {
                m.active
                    && (m.allowed_actions.contains("approve_mandate_action")
                        || m.allowed_actions.contains("*")
                        || m.role == "approver"
                        || m.role == "admin")
            });
            if !has_approver {
                return Err(KernelError::unauthorized(
                    "principal lacks mandate approval authority",
                ));
            }
            store
                .approve_mandate_action(&scope.tenant, &parsed.mandate_id, &parsed.approval_digest)
                .await?;
            st.affected_ids.push(parsed.mandate_id);
            st.events.push("kernel.mandate.approved".into());
            Ok(json!({ "approvedDigest": parsed.approval_digest }))
        }
        "reconcile_effect" => {
            let parsed: ReconcileEffectArgs = parse_typed_args(canonical_verb, args)?;
            store
                .authorize_mandate(
                    &scope.tenant,
                    &scope.principal_id,
                    canonical_verb,
                    None,
                    parsed.approval_digest.as_deref(),
                )
                .await?;
            let effect = store
                .get_outbox_effect(&scope.tenant, &parsed.effect_id)
                .await?;
            let adapter = registry
                .read()
                .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?
                .effect_adapter(&effect.adapter_id)
                .ok_or_else(|| {
                    KernelError::validation(format!(
                        "missing EffectAdapterPort binding '{}'",
                        effect.adapter_id
                    ))
                })?;
            let adapter_started = std::time::Instant::now();
            let updated = store
                .reconcile_effect_outside_tx(&scope.tenant, &effect.id, adapter.as_ref())
                .await?;
            st.exec_trace.outbox_recorded = true;
            st.exec_trace.outbox_effect_id = Some(updated.id.clone());
            st.exec_trace.effect_adapter_invoked = true;
            st.exec_trace.effect_adapter_duration_us = adapter_started.elapsed().as_micros() as u64;
            st.exec_trace.effect_adapter_id = Some(updated.adapter_id.clone());
            st.agreement_hint = updated.agreement_id.clone();
            st.affected_ids.push(updated.id.clone());
            st.external_status = Some(format!("{:?}", updated.state).to_lowercase());
            st.events.push("kernel.effect.reconciled".into());
            Ok(json!({ "outboxEffect": updated }))
        }
        other => Err(KernelError::validation(format!(
            "unknown EIS verb '{other}'"
        ))),
    }
}

#[cfg(feature = "postgres")]
#[allow(clippy::too_many_arguments)]
pub async fn execute_eis_verb_traced(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    project_lock: &ProjectLock,
    mut scope: RequestScope,
    raw_operation: &str,
    mut args: Value,
    idempotency: IdempotencyKey,
) -> Result<(OperationReceipt, EisExecutionTrace), KernelError> {
    if scope.tenant.trim().is_empty() || scope.principal_id.trim().is_empty() {
        return Err(KernelError::unauthorized("tenant and principalId required"));
    }
    let evaluators = sync_and_collect_evaluators(store, registry, &scope.tenant).await?;
    let canonical_verb = if let Some(v) = normalize_eis_verb_name(raw_operation) {
        v
    } else if let Some((port_id, version)) = match_port_tool_name(raw_operation, &evaluators) {
        if let Some(obj) = args.as_object_mut() {
            obj.entry("valuationPortId".to_string())
                .or_insert_with(|| Value::String(format!("{port_id}@{version}")));
        }
        "request_quote"
    } else {
        return Err(KernelError::validation(format!(
            "unknown EIS verb '{raw_operation}'"
        )));
    };
    let verb_desc = all_eis_verbs()
        .into_iter()
        .find(|d| d.verb == canonical_verb)
        .ok_or_else(|| KernelError::internal("missing canonical verb descriptor"))?;
    if verb_desc.mutating && idempotency.0.trim().is_empty() {
        return Err(KernelError::validation(format!(
            "non-empty Idempotency-Key required for mutating verb '{canonical_verb}'"
        )));
    }
    let idem_str = if idempotency.0.trim().is_empty() {
        format!("read-{}", uuid::Uuid::new_v4())
    } else {
        buyer::own_key(&scope, &idempotency.0)?
    };
    let args = buyer::admit(store, registry, &scope, &evaluators, canonical_verb, args).await?;

    let mut st = EisExecState {
        revision: 1,
        affected_ids: Vec::new(),
        events: vec![format!("kernel.{canonical_verb}")],
        external_status: None,
        agreement_hint: None,
        exec_trace: EisExecutionTrace::default(),
    };
    let verb_started = std::time::Instant::now();
    let result_json = match canonical_verb {
        "inspect_project_lock"
        | "discover_offers"
        | "inspect_action_space"
        | "read_ledger_statement" => {
            eis_exec_discovery_verb(
                store,
                registry,
                project_lock,
                &scope,
                &evaluators,
                canonical_verb,
                args,
                &mut st,
            )
            .await?
        }
        "reserve_allocation" | "request_quote" | "commit_agreement" | "propose_amendment"
        | "accept_amendment" => {
            eis_exec_binding_verb(
                store,
                registry,
                &scope,
                &evaluators,
                canonical_verb,
                args,
                &idem_str,
                &mut st,
            )
            .await?
        }
        _ => {
            eis_exec_execution_verb(
                store,
                registry,
                &scope,
                canonical_verb,
                args,
                &idem_str,
                &mut st,
            )
            .await?
        }
    };

    let total_verb_us = verb_started.elapsed().as_micros() as u64;
    st.exec_trace.acid_tx_duration_us = total_verb_us
        .saturating_sub(st.exec_trace.outbox_duration_us)
        .saturating_sub(st.exec_trace.effect_adapter_duration_us);

    if canonical_verb == "commit_agreement" && buyer::is_storefront(&scope) {
        // What a caller has just bound is theirs to see.
        scope.agreement = st.agreement_hint.clone();
    }
    let post_space = build_action_space_report(
        store,
        registry,
        project_lock,
        &scope,
        st.agreement_hint.as_deref(),
    )
    .await?;
    let next_actions: Vec<String> = post_space
        .actions
        .iter()
        .map(|a| a.action_id.clone())
        .collect();

    Ok((
        OperationReceipt {
            operation: canonical_verb.into(),
            revision: st.revision,
            tenant: scope.tenant,
            actor: scope.principal_id,
            idempotency_key: if idempotency.0.trim().is_empty() {
                idem_str
            } else {
                idempotency.0
            },
            affected_ids: st.affected_ids,
            events: st.events,
            external_status: st.external_status,
            next_actions,
            result: result_json,
        },
        st.exec_trace,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binding::{Agreement, ModelDefinition, OfferVersion};
    use crate::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
    use crate::principal::Mandate;

    struct ActionSpaceFixture {
        project_lock: ProjectLock,
        model_lock: ModelLock,
        offer: OfferVersion,
        wasm_eval: EvaluatorSummary,
        agr: Agreement,
        obs: Vec<(String, ObligationNode)>,
        edges: Vec<ObligationEdge>,
        mandate: Mandate,
    }

    fn action_space_test_fixture() -> ActionSpaceFixture {
        let project_lock = ProjectLock {
            project_id: "test-proj".into(),
            modules: BTreeMap::new(),
            capabilities: vec!["cap.meter".into()],
            lock_digest: "a".repeat(64),
        };
        let model_lock = ModelLock {
            id: "fleet@1.0.0".into(),
            model_id: "fleet".into(),
            version: "1.0.0".into(),
            digest: "b".repeat(64),
            project_lock_digest: "a".repeat(64),
            definition: ModelDefinition {
                model_id: "fleet".into(),
                version: "1.0.0".into(),
                obligations: vec![],
                edges: vec![],
                parameters: BTreeMap::from([(
                    "deposit".into(),
                    json!({"unit": "Money", "currency": "EUR"}),
                )]),
                required_capabilities: vec!["cap.meter".into()],
            },
        };
        let offer = OfferVersion {
            tenant: "t".into(),
            id: "offer-1".into(),
            model_lock_id: "fleet@1.0.0".into(),
            offer_version: 1,
            digest: "c".repeat(64),
            parameters: BTreeMap::new(),
            active: true,
        };
        let wasm_eval = EvaluatorSummary {
            id: "thirdparty.surcharge@1.0.0".into(),
            port_id: "thirdparty.surcharge".into(),
            version: "1.0.0".into(),
            runtime_kind: "wasm".into(),
            artifact_digest: "d".repeat(64),
            unit_schema: json!({"type": "object", "properties": {"surchargeMinor": {"type": "integer"}}}),
            status: "active".into(),
            mcp_tool_name: port_mcp_tool_name("thirdparty.surcharge", "1.0.0"),
        };
        let agr = Agreement {
            tenant: "t".into(),
            id: "agr-1".into(),
            quote_id: "q-1".into(),
            offer_id: "offer-1".into(),
            offer_version: 1,
            offer_digest: "c".repeat(64),
            model_lock_id: "fleet@1.0.0".into(),
            model_lock_digest: "b".repeat(64),
            quote_digest: "e".repeat(64),
            pinned_provider_digests: BTreeMap::new(),
            agreement_digest: "f".repeat(64),
            parties: vec!["buyer".into()],
            state: "active".into(),
            idempotency_key: "k-1".into(),
            revision: 1,
        };
        let obs = vec![
            (
                "ob-0".into(),
                ObligationNode {
                    node_key: "deposit".into(),
                    debtor_party: "buyer".into(),
                    creditor_party: "merchant".into(),
                    type_uri: "veyndo:deposit".into(),
                    payload: json!({}),
                    state: ObligationState::Satisfied,
                    trigger_kind: "manual".into(),
                },
            ),
            (
                "ob-1".into(),
                ObligationNode {
                    node_key: "handover".into(),
                    debtor_party: "merchant".into(),
                    creditor_party: "buyer".into(),
                    type_uri: "veyndo:handover".into(),
                    payload: json!({}),
                    state: ObligationState::Ready,
                    trigger_kind: "manual".into(),
                },
            ),
            (
                "ob-2".into(),
                ObligationNode {
                    node_key: "return".into(),
                    debtor_party: "buyer".into(),
                    creditor_party: "merchant".into(),
                    type_uri: "veyndo:return".into(),
                    payload: json!({}),
                    state: ObligationState::Pending,
                    trigger_kind: "manual".into(),
                },
            ),
        ];
        let edges = vec![ObligationEdge {
            from_node: "handover".into(),
            to_node: "return".into(),
            edge_kind: "precondition".into(),
        }];
        let mandate = Mandate {
            tenant: "t".into(),
            id: "m-1".into(),
            principal_id: "buyer".into(),
            role: "operator".into(),
            allowed_actions: BTreeSet::from(["*".into()]),
            delegated_from: None,
            approval_threshold_minor: None,
            budget_ceiling_minor: None,
            budget_unit: None,
            spent_minor: 0,
            expires_at_epoch_secs: None,
            active: true,
            revision: 1,
        };
        ActionSpaceFixture {
            project_lock,
            model_lock,
            offer,
            wasm_eval,
            agr,
            obs,
            edges,
            mandate,
        }
    }

    #[test]
    fn action_space_filters_blocked_obligations_and_surfaces_dynamic_wasm() {
        let f = action_space_test_fixture();

        let space = compute_action_space(
            "t",
            "buyer",
            &f.project_lock,
            &[f.model_lock],
            &[f.offer],
            &[],
            &[f.wasm_eval],
            Some(&f.agr),
            &f.obs,
            &f.edges,
            &[],
            &[],
            &[],
            &[f.mandate],
        );

        assert!(
            !space
                .actions
                .iter()
                .any(|a| a.action_id == "submit_attestation:ob-0")
        );
        assert!(
            !space
                .blocked_actions
                .iter()
                .any(|a| a.action_id == "submit_attestation:ob-0")
        );
        assert!(
            space
                .actions
                .iter()
                .any(|a| a.action_id == "submit_attestation:ob-1")
        );
        assert!(
            !space
                .actions
                .iter()
                .any(|a| a.action_id == "submit_attestation:ob-2")
        );
        assert!(
            space
                .blocked_actions
                .iter()
                .any(|a| a.action_id == "submit_attestation:ob-2")
        );
        assert!(
            space
                .actions
                .iter()
                .any(|a| a.mcp_tool_name == "eis.port.thirdparty_surcharge_1_0_0")
        );
        assert!(
            space
                .mcp_tools
                .iter()
                .any(|t| t["name"] == "eis.port.thirdparty_surcharge_1_0_0")
        );
    }
}
