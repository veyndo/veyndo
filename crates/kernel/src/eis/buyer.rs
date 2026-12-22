//! What a storefront caller may do with the EIS verbs, whichever transport carries the call: which verbs, on whose quotes, holds and agreements, and at which price.
use super::{
    AcceptAmendmentArgs, ActionSpaceEntry, ActionSpaceReport, CommitAgreementArgs,
    EvaluatorSummary, PRICE_KEYS, ProposeAmendmentArgs, ReadLedgerStatementArgs, RequestQuoteArgs,
    SubmitAttestationArgs, default_valuation_input, normalize_eis_verb_name, parse_typed_args,
    published_unit_minor, rules, stated_amounts,
};
use crate::binding::{Agreement, ModelLock, OfferVersion};
use crate::ledger::{LedgerAccount, LedgerTransaction};
use crate::obligation_dag::ObligationNode;
use crate::principal::Mandate;
use crate::store::PgKernelStore;
use crate::traits::{KernelError, KernelRegistry, RequestScope};
use crate::valuation::{SettledTaxValuation, ValuationInput};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// Role of a signed-in customer, or of a merchant server acting for one.
pub const BUYER: &str = "buyer";
/// Role of a visitor without an account.
pub const GUEST: &str = "guest";
/// The kernel principal all visitors without an account share; it acts only with a mandate the shop gave it.
pub const GUEST_PRINCIPAL: &str = "buyer";

/// The verbs a customer may use.
pub const BUYER_VERBS: [&str; 9] = [
    "discover_offers",
    "inspect_action_space",
    "read_ledger_statement",
    "reserve_allocation",
    "request_quote",
    "commit_agreement",
    "propose_amendment",
    "accept_amendment",
    "submit_attestation",
];
/// The verbs open to a visitor without an account, none of them on an agreement.
pub const GUEST_VERBS: [&str; 4] = [
    "discover_offers",
    "inspect_action_space",
    "reserve_allocation",
    "request_quote",
];

/// Side names every model uses; they describe an obligation, never a person.
const SIDES: [&str; 2] = ["buyer", "merchant"];
/// Triggers with which a model leaves an obligation to a person's word; any other trigger names a step of the shop's own systems.
const SPOKEN_TRIGGERS: [&str; 2] = ["manual", "attestation"];
/// Obligation families, the second part of a type URI, that only a posting, an external effect or an allocation settles.
const RECORDED_FAMILIES: [&str; 3] = ["ledger", "effect", "allocation"];
/// Largest quantity or usage of one storefront quote; keeps every evaluator inside its integer range.
const MAX_UNITS: u64 = 1_000_000_000;

/// The verbs of a storefront role; `None` for merchant roles, which these rules do not restrict.
pub(super) fn verbs(role: &str) -> Option<&'static [&'static str]> {
    match role {
        BUYER => Some(&BUYER_VERBS),
        GUEST => Some(&GUEST_VERBS),
        _ => None,
    }
}

/// The one answer for an unknown ID and for an ID that belongs to someone else.
fn not_found(what: &str) -> KernelError {
    KernelError::not_found(format!("{what} not found"))
}

fn sign_in() -> KernelError {
    KernelError::unauthenticated(
        "Sign in first: without an account a visitor may only discover offers, request quotes and hold capacity",
    )
}

/// A missing row of the store as the uniform answer; any other failure stays what it is.
fn known<T>(found: Result<T, KernelError>, what: &str) -> Result<T, KernelError> {
    found.map_err(|error| {
        if error.code == "validation_error" {
            not_found(what)
        } else {
            error
        }
    })
}

/// The idempotency key as stored: two storefront callers with the same key never meet each other's rows.
pub(super) fn own_key(scope: &RequestScope, key: &str) -> Result<String, KernelError> {
    if verbs(&scope.role).is_none() {
        return Ok(key.to_owned());
    }
    let digest = crate::traits::canonical_sha256(&(&scope.principal_id, key))
        .map_err(KernelError::internal)?;
    Ok(format!("buyer-{digest}"))
}

/// Admits a storefront call before anything is written and completes a quote request with the published price; merchant calls pass unchanged.
pub(super) async fn admit(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    evaluators: &[EvaluatorSummary],
    verb: &str,
    args: Value,
) -> Result<Value, KernelError> {
    let Some(allowed) = verbs(&scope.role) else {
        return Ok(args);
    };
    if !allowed.contains(&verb) {
        return Err(if BUYER_VERBS.contains(&verb) {
            sign_in()
        } else {
            KernelError::unauthorized(format!(
                "Storefront callers may not execute merchant verb '{verb}'"
            ))
        });
    }
    match verb {
        "read_ledger_statement" => {
            let parsed: ReadLedgerStatementArgs = parse_typed_args(verb, args.clone())?;
            let agreement = parsed
                .agreement_id
                .filter(|id| !id.trim().is_empty())
                .ok_or_else(|| KernelError::validation("agreementId required"))?;
            own_agreement(store, scope, &agreement).await?;
        }
        "commit_agreement" => own_commitment(store, scope, args.clone()).await?,
        "propose_amendment" => own_proposal(store, scope, args.clone()).await?,
        "accept_amendment" => {
            let parsed: AcceptAmendmentArgs = parse_typed_args(verb, args.clone())?;
            own_agreement(store, scope, &parsed.agreement_id).await?;
        }
        "submit_attestation" => own_obligation(store, scope, args.clone()).await?,
        "request_quote" => {
            return published_quote(store, registry, scope, evaluators, args).await;
        }
        _ => {}
    }
    Ok(args)
}

/// The caller's own principal is a party of the agreement; side names do not count.
pub(super) async fn own_agreement(
    store: &PgKernelStore,
    scope: &RequestScope,
    agreement_id: &str,
) -> Result<(), KernelError> {
    match scope.role.as_str() {
        BUYER => {}
        GUEST => return Err(sign_in()),
        _ => return Ok(()),
    }
    let agreement = known(
        store.get_agreement(&scope.tenant, agreement_id).await,
        "Agreement",
    )?;
    if SIDES.contains(&scope.principal_id.as_str())
        || !agreement.parties.contains(&scope.principal_id)
    {
        return Err(not_found("Agreement"));
    }
    Ok(())
}

/// Whether the caller is the principal the agreement was quoted for; it alone is the agreement's `buyer`, whoever else is a party.
pub(super) async fn is_buyer_of(
    store: &PgKernelStore,
    scope: &RequestScope,
    agreement: &Agreement,
) -> Result<bool, KernelError> {
    let quote = known(
        store.get_quote(&scope.tenant, &agreement.quote_id).await,
        "Quote",
    )?;
    Ok(quote.principal_id == scope.principal_id)
}

/// A buyer turns their own quote and their own holds into an agreement; parties, accounts and postings follow from the model.
async fn own_commitment(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
) -> Result<(), KernelError> {
    let parsed: CommitAgreementArgs = parse_typed_args("commit_agreement", args)?;
    if !parsed.party_ids.is_empty()
        || parsed.buyer_account_id.is_some()
        || parsed.seller_account_id.is_some()
        || parsed.skip_initial_ledger.is_some()
        || parsed.ledger_transaction.is_some()
    {
        return Err(KernelError::unauthorized(
            "Storefront callers commit with quoteId, allocationIds and approvalDigest only",
        ));
    }
    let quote = known(
        store.get_quote(&scope.tenant, &parsed.quote_id).await,
        "Quote",
    )?;
    if quote.principal_id != scope.principal_id {
        return Err(not_found("Quote"));
    }
    let wanted: BTreeSet<String> = parsed.allocation_ids.into_iter().collect();
    if !store
        .holds_allocations(&scope.tenant, &scope.principal_id, &wanted)
        .await?
    {
        return Err(not_found("Allocation"));
    }
    Ok(())
}

/// A buyer proposes a change of the obligations on their own agreement; postings and prices come from the shop.
async fn own_proposal(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
) -> Result<(), KernelError> {
    let parsed: ProposeAmendmentArgs = parse_typed_args("propose_amendment", args)?;
    let states_terms = parsed.terms.is_some()
        || (parsed.delta_dag.as_ref()).is_some_and(|change| change.get("terms").is_some());
    if parsed.amendment_id.is_some() || parsed.delta_ledger.is_some() || states_terms {
        return Err(KernelError::unauthorized(
            "Storefront callers propose with agreementId, reason, deltaDag and approvalDigest only",
        ));
    }
    own_agreement(store, scope, &parsed.agreement_id).await
}

/// A buyer attests what [`attestable`] admits on their own agreement, without triggering an external effect.
async fn own_obligation(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
) -> Result<(), KernelError> {
    let parsed: SubmitAttestationArgs = parse_typed_args("submit_attestation", args)?;
    if parsed.outbox_effect.is_some() {
        return Err(KernelError::unauthorized(
            "Storefront callers may not request an external effect",
        ));
    }
    own_agreement(store, scope, &parsed.agreement_id).await?;
    let obligations = store
        .list_obligations(&scope.tenant, &parsed.agreement_id)
        .await?;
    let (_, node) = obligations
        .iter()
        .find(|(id, _)| *id == parsed.obligation_id)
        .ok_or_else(|| not_found("Obligation"))?;
    let agreement = store
        .get_agreement(&scope.tenant, &parsed.agreement_id)
        .await?;
    attestable(node, scope, is_buyer_of(store, scope, &agreement).await?)
}

/// Admits an obligation the caller owes, as the agreement's buyer or by name, and the model leaves to a person's word; what the shop's records settle stays with the shop, whichever trigger it names.
fn attestable(node: &ObligationNode, scope: &RequestScope, buyer: bool) -> Result<(), KernelError> {
    if node.debtor_party != scope.principal_id && !(buyer && node.debtor_party == BUYER) {
        return Err(KernelError::unauthorized(format!(
            "Obligation '{}' is owed by '{}'",
            node.node_key, node.debtor_party
        )));
    }
    let family = node.type_uri.split(':').nth(1).unwrap_or_default().trim();
    if !SPOKEN_TRIGGERS.contains(&node.trigger_kind.as_str())
        || RECORDED_FAMILIES
            .iter()
            .any(|recorded| recorded.eq_ignore_ascii_case(family))
    {
        return Err(KernelError::unauthorized(format!(
            "Obligation '{}' is settled by the shop's records, not by an attestation",
            node.node_key
        )));
    }
    Ok(())
}

/// The offers a storefront caller sees: published ones. A merchant sees drafts and withdrawn offers too.
pub(super) fn listed_offers(
    scope: &RequestScope,
    mut offers: Vec<OfferVersion>,
) -> Vec<OfferVersion> {
    if verbs(&scope.role).is_some() {
        offers.retain(|offer| offer.active);
    }
    offers
}

/// Reduces a ledger statement to the caller's side of one agreement: their own accounts and the agreement's receivables, each with the balance this agreement gave it, and the entries on them. Accounts collect postings of many agreements, so a stored balance says more than the caller may know.
pub(super) async fn own_statement(
    store: &PgKernelStore,
    scope: &RequestScope,
    agreement_id: Option<&str>,
    accounts: &mut Vec<LedgerAccount>,
    transactions: &mut Vec<LedgerTransaction>,
) -> Result<(), KernelError> {
    if verbs(&scope.role).is_none() {
        return Ok(());
    }
    let party = store
        .principal_party(&scope.tenant, &scope.principal_id)
        .await?;
    accounts.retain(|account| {
        account.holder_ref == scope.principal_id
            || party.as_deref() == Some(account.holder_ref.as_str())
            || (agreement_id.is_some()
                && account.agreement_id.as_deref() == agreement_id
                && account.account_kind == "receivable")
    });
    reduce_to_accounts(accounts, transactions)
}

/// Keeps the entries on these accounts and restates each balance as their sum.
fn reduce_to_accounts(
    accounts: &mut [LedgerAccount],
    transactions: &mut Vec<LedgerTransaction>,
) -> Result<(), KernelError> {
    for transaction in transactions.iter_mut() {
        transaction
            .entries
            .retain(|entry| accounts.iter().any(|a| a.id == entry.account_id));
    }
    transactions.retain(|transaction| !transaction.entries.is_empty());
    for account in accounts {
        let balance: i128 = transactions
            .iter()
            .flat_map(|transaction| &transaction.entries)
            .filter(|entry| entry.account_id == account.id)
            .map(|entry| entry.signed_delta())
            .sum();
        account.balance_minor = i64::try_from(balance)
            .map_err(|_| KernelError::internal("agreement balance exceeds the integer range"))?;
    }
    Ok(())
}

/// What a published offer fixes for a storefront quote.
struct PublishedPrice {
    unit_minor: i64,
    tax_bps: u32,
    currency: String,
    evaluator: String,
}

/// Several amounts of which none is named as the price leave the price open.
fn states_one_price(parameters: &BTreeMap<String, Value>) -> bool {
    stated_amounts(parameters).any(|(name, _)| PRICE_KEYS.contains(&name))
        || stated_amounts(parameters).count() == 1
}

fn published_price(
    registry: &Arc<RwLock<KernelRegistry>>,
    evaluators: &[EvaluatorSummary],
    offer: &OfferVersion,
    locks: &[ModelLock],
    mandates: &[Mandate],
    requested: Option<&str>,
) -> Result<PublishedPrice, KernelError> {
    let lock = locks.iter().find(|lock| lock.id == offer.model_lock_id);
    let priced = [
        Some(&offer.parameters),
        lock.map(|lock| &lock.definition.parameters),
    ]
    .into_iter()
    .flatten()
    .find(|parameters| published_unit_minor(parameters).is_some());
    if !priced.is_some_and(states_one_price) {
        return Err(KernelError::validation(format!(
            "offer '{}@{}' has no single published price",
            offer.id, offer.offer_version
        )));
    }
    let input: ValuationInput =
        serde_json::from_value(default_valuation_input(Some(offer), locks, mandates))
            .map_err(|e| KernelError::validation(format!("offer price is invalid: {e}")))?;
    Ok(PublishedPrice {
        unit_minor: input.unit_minor,
        tax_bps: input.tax_bps,
        currency: input.currency,
        evaluator: offered_evaluator(registry, evaluators, offer, lock, requested)?,
    })
}

/// The evaluator that prices an offer: the rule its model pins by digest, else the host's default for the model. A buyer may name it but not replace it.
fn offered_evaluator(
    registry: &Arc<RwLock<KernelRegistry>>,
    evaluators: &[EvaluatorSummary],
    offer: &OfferVersion,
    lock: Option<&ModelLock>,
    requested: Option<&str>,
) -> Result<String, KernelError> {
    let pinned = rules::pinned_rules(registry, lock)?;
    let port = rules::quote_rule(registry, &offer.tenant, lock, requested, evaluators)?;
    let rule = port.port_id();
    let id = format!("{}@{}", rule.port_id, rule.version);
    let prices_offer = if pinned.is_empty() {
        // Native rules read the same amount differently, for example with tax included.
        rules::quote_rule(registry, &offer.tenant, lock, None, evaluators)?.port_id() == rule
    } else {
        pinned.contains(rule)
    };
    if prices_offer {
        Ok(id)
    } else {
        Err(KernelError::validation(format!(
            "evaluator '{id}' does not price this offer"
        )))
    }
}

/// Offer and evaluator of a quote request; the remaining fields are checked by the verb itself.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuoteTarget {
    #[serde(alias = "offer_id")]
    offer_id: String,
    #[serde(alias = "offer_version")]
    offer_version: i32,
    #[serde(default, alias = "valuation_port_id")]
    valuation_port_id: Option<String>,
}

/// Completes a quote request with the published price, tax rate, currency and evaluator, and refuses a request that states another one.
async fn published_quote(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    evaluators: &[EvaluatorSummary],
    mut args: Value,
) -> Result<Value, KernelError> {
    let target: QuoteTarget = parse_typed_args("request_quote", args.clone())?;
    let offers = store.list_offers(&scope.tenant, None).await?;
    let offer = offers
        .iter()
        .find(|o| o.active && o.id == target.offer_id && o.offer_version == target.offer_version)
        .ok_or_else(|| {
            KernelError::validation(format!(
                "offer '{}@{}' not found",
                target.offer_id, target.offer_version
            ))
        })?;
    let locks = [store
        .get_model_lock(&scope.tenant, &offer.model_lock_id)
        .await?];
    let mandates = store
        .list_mandates(&scope.tenant, Some(&scope.principal_id))
        .await?;
    let price = published_price(
        registry,
        evaluators,
        offer,
        &locks,
        &mandates,
        target.valuation_port_id.as_deref(),
    )?;
    if let Some(fields) = args.as_object_mut() {
        fields.remove("valuation_port_id");
        fields.insert("valuationPortId".into(), price.evaluator.clone().into());
        if let Some(input) = ["valuationInput", "valuation_input"]
            .into_iter()
            .find(|key| fields.contains_key(*key))
            .and_then(|key| fields.get_mut(key))
            .and_then(Value::as_object_mut)
        {
            for (key, value) in [
                ("unitMinor", json!(price.unit_minor)),
                ("taxBps", json!(price.tax_bps)),
                ("currency", json!(price.currency)),
            ] {
                input.entry(key).or_insert(value);
            }
        }
    }
    let input =
        parse_typed_args::<RequestQuoteArgs>("request_quote", args.clone())?.valuation_input;
    for (field, same) in [
        ("unitMinor", input.unit_minor == price.unit_minor),
        ("taxBps", input.tax_bps == price.tax_bps),
        ("currency", input.currency == price.currency),
    ] {
        if !same {
            return Err(KernelError::validation(format!(
                "{field} is fixed by the published offer"
            )));
        }
    }
    // The price rule reads these two from the context; they say how much of the price is tax.
    if let Some(key) = [SettledTaxValuation::BASIS, SettledTaxValuation::TAXES]
        .into_iter()
        .find(|key| input.context.contains_key(*key))
    {
        return Err(KernelError::validation(format!(
            "context.{key} is fixed by the published offer"
        )));
    }
    if !(1..=MAX_UNITS).contains(&input.quantity) || input.usage_units > MAX_UNITS {
        return Err(KernelError::validation(format!(
            "quantity must be between 1 and {MAX_UNITS}, usageUnits at most {MAX_UNITS}"
        )));
    }
    Ok(args)
}

/// Live state an action space is computed from, as far as the storefront view needs it.
pub(super) struct Offered<'a> {
    pub registry: &'a Arc<RwLock<KernelRegistry>>,
    pub evaluators: &'a [EvaluatorSummary],
    pub offers: &'a [OfferVersion],
    pub locks: &'a [ModelLock],
    pub mandates: &'a [Mandate],
    pub obligations: &'a [(String, ObligationNode)],
    /// Whether the caller is the buyer of the inspected agreement.
    pub buyer: bool,
}

/// Reduces an action space to what a storefront caller can execute, with the defaults [`admit`] accepts.
pub(super) fn shape(report: &mut ActionSpaceReport, scope: &RequestScope, offered: &Offered<'_>) {
    let Some(allowed) = verbs(&scope.role) else {
        return;
    };
    let on_agreement = report.agreement_id.is_some();
    let keep = |entry: &ActionSpaceEntry| {
        allowed.contains(&entry.verb.as_str())
            && match entry.verb.as_str() {
                "read_ledger_statement" => on_agreement,
                // An offer entry already names its evaluator; choosing one freely is a merchant's.
                "request_quote" => entry.port_id.is_none(),
                "submit_attestation" => offered.obligations.iter().any(|(_, node)| {
                    entry.obligation_node_key.as_ref() == Some(&node.node_key)
                        && attestable(node, scope, offered.buyer).is_ok()
                }),
                _ => true,
            }
    };
    report.blocked_actions.retain(keep);
    for mut entry in std::mem::take(&mut report.actions) {
        if !keep(&entry) {
            continue;
        }
        if entry.verb == "request_quote"
            && let Err(denial) = price_entry(&mut entry, offered)
        {
            entry.executable = false;
            entry.denial_reason = Some(denial.message);
            report.blocked_actions.push(entry);
        } else {
            report.actions.push(entry);
        }
    }
    report.mcp_tools.retain(|tool| {
        tool.get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| normalize_eis_verb_name(name).is_none_or(|v| allowed.contains(&v)))
    });
}

/// Writes the evaluator that prices the offer into its entry.
fn price_entry(entry: &mut ActionSpaceEntry, offered: &Offered<'_>) -> Result<(), KernelError> {
    let id = entry.defaults.get("offerId").and_then(Value::as_str);
    let version = entry.defaults.get("offerVersion").and_then(Value::as_i64);
    let offer = offered
        .offers
        .iter()
        .find(|o| Some(o.id.as_str()) == id && Some(i64::from(o.offer_version)) == version)
        .ok_or_else(|| not_found("Offer"))?;
    let price = published_price(
        offered.registry,
        offered.evaluators,
        offer,
        offered.locks,
        offered.mandates,
        None,
    )?;
    if let Some(defaults) = entry.defaults.as_object_mut() {
        defaults.insert("valuationPortId".into(), json!(price.evaluator));
    }
    if let Some(properties) = entry
        .input_schema
        .get_mut("properties")
        .and_then(Value::as_object_mut)
    {
        properties.insert(
            "valuationPortId".into(),
            json!({ "type": "string", "const": price.evaluator }),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binding::ModelDefinition;
    use crate::ledger::LedgerEntry;
    use crate::valuation::ReferenceLinearValuation;

    fn scope(role: &str, principal: &str) -> RequestScope {
        RequestScope {
            tenant: "shop".into(),
            principal_id: principal.into(),
            role: role.into(),
        }
    }

    fn params(raw: Value) -> BTreeMap<String, Value> {
        serde_json::from_value(raw).unwrap()
    }

    fn evaluator(port: &str, runtime: &str, digest: &str) -> EvaluatorSummary {
        EvaluatorSummary {
            id: format!("{port}@1.0.0"),
            port_id: port.into(),
            version: "1.0.0".into(),
            runtime_kind: runtime.into(),
            artifact_digest: digest.into(),
            unit_schema: json!({}),
            status: "active".into(),
            mcp_tool_name: format!("eis.port.{port}"),
        }
    }

    fn model(parameters: Value) -> ModelLock {
        ModelLock {
            id: "plan@1.0.0".into(),
            model_id: "plan".into(),
            version: "1.0.0".into(),
            digest: "d".repeat(64),
            project_lock_digest: "p".repeat(64),
            definition: ModelDefinition {
                model_id: "plan".into(),
                version: "1.0.0".into(),
                obligations: vec![],
                edges: vec![],
                parameters: params(parameters),
                required_capabilities: vec![],
            },
        }
    }

    fn offer(parameters: Value) -> OfferVersion {
        OfferVersion {
            tenant: "shop".into(),
            id: "offer".into(),
            model_lock_id: "plan@1.0.0".into(),
            offer_version: 1,
            digest: "o".repeat(64),
            parameters: params(parameters),
            active: true,
        }
    }

    fn spoken(debtor: &str, type_uri: &str, trigger: &str) -> ObligationNode {
        ObligationNode {
            node_key: "node".into(),
            debtor_party: debtor.into(),
            creditor_party: "merchant".into(),
            type_uri: type_uri.into(),
            payload: json!({}),
            state: crate::obligation_dag::ObligationState::Ready,
            trigger_kind: trigger.into(),
        }
    }

    fn native() -> (Arc<RwLock<KernelRegistry>>, Vec<EvaluatorSummary>) {
        let ports: [Arc<dyn crate::traits::ValuationPort>; 2] = [
            Arc::new(ReferenceLinearValuation::new("eval.linear", "1.0.0")),
            Arc::new(SettledTaxValuation::new()),
        ];
        let mut registry = KernelRegistry::default();
        let mut listed = vec![evaluator("a.flat", "wasm", "other")];
        for port in ports {
            let rule = port.port_id();
            listed.push(evaluator(&rule.port_id, "rust", &rule.digest));
            registry.register_valuation(port).unwrap();
        }
        (Arc::new(RwLock::new(registry)), listed)
    }

    #[test]
    fn storefront_keys_are_separate_per_principal_and_merchant_keys_stay() {
        let one = own_key(&scope(BUYER, "principal:one"), "key").unwrap();
        assert_eq!(one, own_key(&scope(BUYER, "principal:one"), "key").unwrap());
        assert_ne!(one, own_key(&scope(BUYER, "principal:two"), "key").unwrap());
        assert_eq!(
            own_key(&scope("merchant", "operator"), "key").unwrap(),
            "key"
        );
    }

    #[test]
    fn a_quote_takes_price_tax_and_currency_from_the_offer() {
        let (registry, evaluators) = native();
        let locks = [model(json!({}))];
        let priced = offer(json!({"priceMinor": 1500, "taxBps": 700, "currency": "USD"}));
        let price = published_price(&registry, &evaluators, &priced, &locks, &[], None).unwrap();
        assert_eq!((price.unit_minor, price.tax_bps), (1500, 700));
        assert_eq!(price.currency, "USD");
        assert_eq!(price.evaluator, "eval.linear@1.0.0");
        let named = offer(json!({"priceMinor": 1500, "taxRateBps": 1900}));
        let price = published_price(&registry, &evaluators, &named, &locks, &[], None).unwrap();
        assert_eq!(price.tax_bps, 1900);
        for open in [
            json!({}),
            json!({"priceMinor": 0}),
            json!({"depositMinor": 100, "monthlyMinor": 200}),
        ] {
            assert!(
                published_price(&registry, &evaluators, &offer(open), &locks, &[], None).is_err()
            );
        }
        let from_model = [model(json!({"monthlyMinor": {"amountMinor": 900}}))];
        let price = published_price(
            &registry,
            &evaluators,
            &offer(json!({})),
            &from_model,
            &[],
            None,
        );
        assert_eq!(price.unwrap().unit_minor, 900);
    }

    #[test]
    fn only_the_evaluator_of_the_offer_prices_it() {
        let (registry, evaluators) = native();
        let on_sale = offer(json!({}));
        let named = |lock: &ModelLock, name| {
            offered_evaluator(&registry, &evaluators, &on_sale, Some(lock), name)
        };
        let free = model(json!({}));
        assert_eq!(named(&free, None).unwrap(), "eval.linear@1.0.0");
        assert!(named(&free, Some("a.flat@1.0.0")).is_err());
        // Another rule of the host would read the published amount as one that includes tax.
        assert!(named(&free, Some(SettledTaxValuation::NAME)).is_err());
        let mut gross = model(json!({}));
        gross.definition.obligations.push(ObligationNode {
            node_key: "usage".into(),
            debtor_party: "buyer".into(),
            creditor_party: "merchant".into(),
            type_uri: "veyndo:usage:meter".into(),
            payload: json!({"tariff": {"unit": "call", "minorPerUnit": 7, "taxBasis": "gross"}}),
            state: crate::obligation_dag::ObligationState::Ready,
            trigger_kind: "manual".into(),
        });
        let settled = format!(
            "{}@{}",
            SettledTaxValuation::NAME,
            SettledTaxValuation::VERSION
        );
        for name in [None, Some(SettledTaxValuation::NAME)] {
            assert_eq!(named(&gross, name).unwrap(), settled);
        }
        assert!(named(&gross, Some("eval.linear")).is_err());
        let pin = |port: &str, runtime: &str, digest: &str| {
            model(json!({"_pinnedPorts": {"valuation": {
                "portId": port, "version": "1.0.0", "runtimeKind": runtime, "digest": digest
            }}}))
        };
        let bundled = ReferenceLinearValuation::new("veyndo.linear.valuation", "1.0.0");
        let bundled = &crate::traits::ValuationPort::port_id(&bundled).digest;
        let built_in = pin("veyndo.linear.valuation", "nativeRust", bundled);
        assert_eq!(
            named(&built_in, None).unwrap(),
            "veyndo.linear.valuation@1.0.0"
        );
        assert!(named(&built_in, Some("eval.linear")).is_err());
        let elsewhere = pin("shop.linear", "nativeRust", "of another host");
        assert!(named(&elsewhere, None).is_err());
        let changed = pin("a.flat", "wasmComponent", "changed");
        assert!(named(&changed, None).is_err() && named(&changed, Some("eval.linear")).is_err());
    }

    #[test]
    fn a_party_owes_by_name_and_only_the_buyer_as_buyer() {
        let owes = |debtor: &str, buyer: bool| {
            let node = spoken(debtor, "veyndo:fleet:return", "manual");
            attestable(&node, &scope(BUYER, "principal:one"), buyer).is_ok()
        };
        assert!(owes("buyer", true) && !owes("buyer", false));
        assert!(owes("principal:one", true) && owes("principal:one", false));
        assert!(!owes("merchant", true) && !owes("principal:two", true));
    }

    #[test]
    fn a_statement_shows_the_kept_accounts_with_this_agreements_share() {
        let account = LedgerAccount {
            tenant: "shop".into(),
            id: "mine".into(),
            agreement_id: None,
            holder_ref: "principal:one".into(),
            account_kind: "receivable".into(),
            unit: "USD".into(),
            balance_minor: 99_999,
            revision: 7,
        };
        let posting = |id: &str, entries| LedgerTransaction {
            tenant: "shop".into(),
            id: id.into(),
            agreement_id: Some("agreement".into()),
            idempotency_key: id.into(),
            description: String::new(),
            reversals_tx_id: None,
            entries,
        };
        let (debit, credit) = (LedgerEntry::debit, LedgerEntry::credit);
        let mut transactions = vec![
            posting(
                "sale",
                vec![debit("mine", "USD", 1650), credit("revenue", "USD", 1650)],
            ),
            posting(
                "refund",
                vec![debit("revenue", "USD", 150), credit("mine", "USD", 150)],
            ),
            posting(
                "split",
                vec![
                    debit("escrow", "USD", 1000),
                    credit("supplier", "USD", 1000),
                ],
            ),
        ];
        let mut accounts = [account];
        reduce_to_accounts(&mut accounts, &mut transactions).unwrap();
        assert_eq!(accounts[0].balance_minor, 1500);
        let shown: Vec<&str> = transactions.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(shown, ["sale", "refund"]);
        assert!(
            transactions
                .iter()
                .flat_map(|t| &t.entries)
                .all(|entry| entry.account_id == "mine")
        );
    }

    #[test]
    fn a_buyer_attests_only_what_the_model_leaves_to_a_person() {
        let allowed = |debtor: &str, type_uri: &str, trigger: &str| {
            let node = spoken(debtor, type_uri, trigger);
            attestable(&node, &scope(BUYER, "principal:one"), true).is_ok()
        };
        for trigger in ["manual", "attestation"] {
            assert!(allowed("buyer", "veyndo:fleet:return", trigger));
            assert!(!allowed("merchant", "veyndo:fleet:return", trigger));
            for recorded in [
                "veyndo:ledger:receivable",
                "veyndo:effect:psp.capture",
                "veyndo:allocation:reserve",
                "shop:Ledger:deposit",
                "veyndo:ledger",
            ] {
                assert!(!allowed("buyer", recorded, trigger), "{recorded}");
            }
        }
        for trigger in ["auto", "on_commit", "effect", "outbox", "Manual", ""] {
            assert!(
                !allowed("buyer", "veyndo:fleet:return", trigger),
                "{trigger}"
            );
        }
    }
}
