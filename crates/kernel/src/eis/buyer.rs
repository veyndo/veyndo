//! What a storefront caller may do with the EIS verbs, whichever transport carries the call: which verbs, on whose quotes, holds and agreements, and at which price.
use super::{
    AcceptAmendmentArgs, ActionSpaceEntry, ActionSpaceReport, CommitAgreementArgs,
    EvaluatorSummary, InspectActionSpaceArgs, PRICE_KEYS, ProposeAmendmentArgs,
    ReadLedgerStatementArgs, RequestQuoteArgs, SubmitAttestationArgs, default_valuation_input,
    normalize_eis_verb_name, parse_typed_args, published_unit_minor, rules, stated_amounts,
};
use crate::binding::{ModelLock, OfferVersion};
use crate::ledger::{LedgerAccount, LedgerTransaction};
use crate::obligation_dag::ObligationNode;
use crate::principal::Mandate;
use crate::references::impersonal;
use crate::store::PgKernelStore;
use crate::traits::{KernelError, KernelRegistry, RequestScope};
use crate::validity::{HoldLimit, PER_HOLDER, PER_VISITOR};
use crate::valuation::{SettledTaxValuation, ValuationInput};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// Role of a signed-in customer, or of a merchant server acting for one.
pub const BUYER: &str = "buyer";
/// Role of a signed-in employee who acts as the principal of their company. The company decides which of its agreements an employee may open, so the host proves each one.
pub const EMPLOYEE: &str = "employee";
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

/// The verbs of a visitor who has proven one agreement as their own: the visitor's, and on that agreement what a customer may do.
pub const GUEST_ORDER_VERBS: [&str; 6] = [
    "discover_offers",
    "inspect_action_space",
    "reserve_allocation",
    "request_quote",
    "read_ledger_statement",
    "submit_attestation",
];

/// Side names every model uses; they describe an obligation, never a person.
const SIDES: [&str; 2] = ["buyer", "merchant"];
/// Triggers with which a model leaves an obligation to a person's word; any other trigger names a step of the shop's own systems.
const SPOKEN_TRIGGERS: [&str; 2] = ["manual", "attestation"];
/// Obligation families, the second part of a type URI, that only a posting, an external effect or an allocation settles.
const RECORDED_FAMILIES: [&str; 3] = ["ledger", "effect", "allocation"];
/// Largest quantity or usage of one storefront quote; keeps every evaluator inside its integer range.
const MAX_UNITS: u64 = 1_000_000_000;

/// The verbs of a storefront caller; `None` for merchant roles, which these rules do not restrict.
fn verbs(scope: &RequestScope) -> Option<&'static [&'static str]> {
    match scope.role.as_str() {
        BUYER | EMPLOYEE => Some(&BUYER_VERBS),
        GUEST if scope.agreement.is_some() => Some(&GUEST_ORDER_VERBS),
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
        "Sign in first: without an account a visitor discovers offers, requests quotes, holds capacity and sees the agreement of an order whose cart token they send",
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

/// The idempotency key as stored: two storefront callers with the same key never meet each other's rows, and neither do
/// two people who act for one company.
pub(super) fn own_key(
    scope: &RequestScope,
    person: Option<&str>,
    key: &str,
) -> Result<String, KernelError> {
    if !is_storefront(scope) {
        impersonal("idempotencyKey", key)?;
        return Ok(key.to_owned());
    }
    // Visitors share one principal; what tells them apart is the agreement they have proven.
    let own = person.or_else(|| {
        let proven = scope.agreement.as_deref();
        proven.filter(|_| scope.role == GUEST)
    });
    let digest = match own {
        Some(own) => crate::traits::canonical_sha256(&(&scope.principal_id, own, key)),
        None => crate::traits::canonical_sha256(&(&scope.principal_id, key)),
    }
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
    let Some(allowed) = verbs(scope) else {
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

/// How much of the shop's capacity a storefront caller may hold at a time; a merchant has no limit. Visitors without an
/// account share one principal, so the wider limit is that of all of them together.
pub(super) fn hold_limit(scope: &RequestScope) -> Option<HoldLimit> {
    is_storefront(scope).then(|| {
        if scope.role == GUEST {
            PER_VISITOR
        } else {
            PER_HOLDER
        }
    })
}

/// The agreement a verb's arguments concern, read as the verb itself reads them; arguments it refuses name none.
pub fn agreement_of(verb: &str, args: &Value) -> Option<String> {
    let args = args.clone();
    let agreement = match normalize_eis_verb_name(verb)? {
        "inspect_action_space" => {
            parse_typed_args::<InspectActionSpaceArgs>(verb, args).map(|a| a.agreement_id)
        }
        "read_ledger_statement" => {
            parse_typed_args::<ReadLedgerStatementArgs>(verb, args).map(|a| a.agreement_id)
        }
        "submit_attestation" => {
            parse_typed_args::<SubmitAttestationArgs>(verb, args).map(|a| Some(a.agreement_id))
        }
        "propose_amendment" => {
            parse_typed_args::<ProposeAmendmentArgs>(verb, args).map(|a| Some(a.agreement_id))
        }
        "accept_amendment" => {
            parse_typed_args::<AcceptAmendmentArgs>(verb, args).map(|a| Some(a.agreement_id))
        }
        _ => return None,
    };
    agreement
        .ok()
        .flatten()
        .filter(|agreement| !agreement.trim().is_empty())
}

/// Whether the caller comes from the storefront and these rules restrict them.
pub fn is_storefront(scope: &RequestScope) -> bool {
    verbs(scope).is_some()
}

/// The host has proven this agreement as the caller's own.
fn proven(scope: &RequestScope, agreement_id: &str) -> bool {
    scope.agreement.as_deref() == Some(agreement_id)
}

/// The caller's own principal is a party of the agreement, or the host has proven the agreement as theirs; side names do not count.
pub(super) async fn own_agreement(
    store: &PgKernelStore,
    scope: &RequestScope,
    agreement_id: &str,
) -> Result<(), KernelError> {
    match scope.role.as_str() {
        BUYER | EMPLOYEE | GUEST if proven(scope, agreement_id) => return Ok(()),
        BUYER => {}
        EMPLOYEE => return Err(not_found("Agreement")),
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

/// The principal the agreement was quoted for; it alone is the agreement's `buyer`, whoever else is a party.
async fn buyer_of(
    store: &PgKernelStore,
    tenant: &str,
    agreement_id: &str,
) -> Result<String, KernelError> {
    let agreement = known(store.get_agreement(tenant, agreement_id).await, "Agreement")?;
    let quote = known(store.get_quote(tenant, &agreement.quote_id).await, "Quote")?;
    Ok(quote.principal_id)
}

/// The party the caller speaks for on an agreement: its buyer where the host has proven the agreement, else their own principal.
pub(super) async fn speaks_for(
    store: &PgKernelStore,
    scope: &RequestScope,
    agreement_id: &str,
) -> Result<String, KernelError> {
    if proven(scope, agreement_id) {
        buyer_of(store, &scope.tenant, agreement_id).await
    } else {
        Ok(scope.principal_id.clone())
    }
}

/// Whether the caller speaks for the buyer of the agreement.
pub(super) async fn is_buyer_of(
    store: &PgKernelStore,
    scope: &RequestScope,
    agreement_id: &str,
) -> Result<bool, KernelError> {
    Ok(proven(scope, agreement_id)
        || buyer_of(store, &scope.tenant, agreement_id).await? == scope.principal_id)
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
    let buyer = is_buyer_of(store, scope, &parsed.agreement_id).await?;
    attestable(node, scope, buyer)
}

/// Admits an obligation the caller owes, as the agreement's buyer or by name, and the model leaves to a person's word; what the shop's records settle stays with the shop, whichever trigger it names.
fn attestable(node: &ObligationNode, scope: &RequestScope, buyer: bool) -> Result<(), KernelError> {
    let named =
        node.debtor_party == scope.principal_id && !SIDES.contains(&scope.principal_id.as_str());
    if !named && !(buyer && node.debtor_party == BUYER) {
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

/// The offers a caller sees: a storefront caller those that can be bought, active, of the version on sale and with a published price an available evaluator applies; a merchant also drafts, withdrawn, replaced and unpriced ones.
pub(super) fn listed_offers(
    scope: &RequestScope,
    sale: &Sale<'_>,
    mut offers: Vec<OfferVersion>,
) -> Vec<OfferVersion> {
    if is_storefront(scope) {
        offers.retain(|offer| offer.active && sale.sells(offer));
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
    if !is_storefront(scope) {
        return Ok(());
    }
    let agreement_id =
        agreement_id.ok_or_else(|| KernelError::validation("agreementId required"))?;
    let own = speaks_for(store, scope, agreement_id).await?;
    let party = store.principal_party(&scope.tenant, &own).await?;
    accounts.retain(|account| {
        account.holder_ref == own
            || party.as_deref() == Some(account.holder_ref.as_str())
            || (account.agreement_id.as_deref() == Some(agreement_id)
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
    if lock.is_some_and(|lock| offer.records_only(lock)) {
        return Err(KernelError::validation(format!(
            "offer '{}@{}' is not for sale",
            offer.id, offer.offer_version
        )));
    }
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
    if !is_on_sale(store.on_sale(), &locks[0]) {
        return Err(KernelError::conflict(format!(
            "offer '{}@{}' belongs to a version of {} that is not on sale",
            offer.id, offer.offer_version, locks[0].model_id
        )));
    }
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
    pub sale: &'a Sale<'a>,
    pub offers: &'a [OfferVersion],
    pub obligations: &'a [(String, ObligationNode)],
    /// Whether the caller speaks for the buyer of the inspected agreement.
    pub buyer: bool,
}

/// What decides whether an offer finds its price on the storefront.
pub(super) struct Sale<'a> {
    pub registry: &'a Arc<RwLock<KernelRegistry>>,
    pub evaluators: &'a [EvaluatorSummary],
    pub locks: &'a [ModelLock],
    pub mandates: &'a [Mandate],
    /// The version the shop sells, by model.
    pub on_sale: &'a BTreeMap<String, String>,
}

/// Whether buyers can be offered this version of the model. A shop that names no version of it sells every one.
fn is_on_sale(versions: &BTreeMap<String, String>, lock: &ModelLock) -> bool {
    versions
        .get(&lock.model_id)
        .is_none_or(|version| *version == lock.version)
}

impl Sale<'_> {
    /// Whether a storefront quote on this offer finds its price and an evaluator that applies it. A model that pins
    /// several rules sells once one of them prices the offer; a pinned rule need not be among the listed ones.
    fn sells(&self, offer: &OfferVersion) -> bool {
        let lock = self
            .locks
            .iter()
            .find(|lock| lock.id == offer.model_lock_id);
        if lock.is_some_and(|lock| !is_on_sale(self.on_sale, lock)) {
            return false;
        }
        let Ok(pinned) = rules::pinned_rules(self.registry, lock) else {
            return false;
        };
        let named = pinned
            .iter()
            .map(|rule| Some(format!("{}@{}", rule.port_id, rule.version)));
        std::iter::once(None).chain(named).any(|rule| {
            published_price(
                self.registry,
                self.evaluators,
                offer,
                self.locks,
                self.mandates,
                rule.as_deref(),
            )
            .is_ok()
        })
    }
}

/// Reduces an action space to what a storefront caller can execute, with the defaults [`admit`] accepts.
pub(super) fn shape(report: &mut ActionSpaceReport, scope: &RequestScope, offered: &Offered<'_>) {
    let Some(allowed) = verbs(scope) else {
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
        offered.sale.registry,
        offered.sale.evaluators,
        offer,
        offered.sale.locks,
        offered.sale.mandates,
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
            agreement: None,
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
        let one = own_key(&scope(BUYER, "principal:one"), None, "key").unwrap();
        assert_eq!(
            one,
            own_key(&scope(BUYER, "principal:one"), None, "key").unwrap()
        );
        assert_ne!(
            one,
            own_key(&scope(BUYER, "principal:two"), None, "key").unwrap()
        );
        assert_eq!(
            own_key(&scope("merchant", "operator"), None, "key").unwrap(),
            "key"
        );
        let visitor = |agreement: Option<&str>| RequestScope {
            agreement: agreement.map(str::to_owned),
            ..scope(GUEST, GUEST_PRINCIPAL)
        };
        let keys: BTreeSet<String> = [None, Some("one"), Some("two")]
            .into_iter()
            .map(|agreement| own_key(&visitor(agreement), None, "key").unwrap())
            .collect();
        assert_eq!(
            keys.len(),
            3,
            "visitors with different orders share no result"
        );
    }

    #[test]
    fn the_agreement_of_a_call_is_what_its_verb_reads() {
        let agreement = |verb: &str, args: Value| agreement_of(verb, &args);
        assert_eq!(
            agreement("read_ledger_statement", json!({"agreement_id": "a"})),
            Some("a".into())
        );
        assert_eq!(
            agreement("eis.inspect_action_space", json!({"agreementId": "a"})),
            Some("a".into())
        );
        assert_eq!(agreement("inspect_action_space", Value::Null), None);
        assert_eq!(
            agreement("read_ledger_statement", json!({"agreementId": " "})),
            None
        );
        let answer = json!({"agreementId": "a", "amendmentId": "m", "proposalDigest": "d"});
        assert_eq!(agreement("accept_amendment", answer), Some("a".into()));
        assert_eq!(
            agreement("commit_agreement", json!({"quote_id": "q"})),
            None
        );
    }

    #[test]
    fn a_visitor_with_a_proven_order_gets_its_agreement_and_no_purchase() {
        let without = scope(GUEST, GUEST_PRINCIPAL);
        let with = RequestScope {
            agreement: Some("agreement".into()),
            ..without.clone()
        };
        assert_eq!(verbs(&without), Some(&GUEST_VERBS[..]));
        let opened: Vec<&str> = verbs(&with)
            .unwrap()
            .iter()
            .copied()
            .filter(|verb| !GUEST_VERBS.contains(verb))
            .collect();
        assert_eq!(opened, ["read_ledger_statement", "submit_attestation"]);
        assert!(proven(&with, "agreement") && !proven(&with, "another"));
        let merchant = RequestScope {
            role: "merchant".into(),
            ..with
        };
        assert_eq!(verbs(&merchant), None);
    }

    #[test]
    fn the_storefront_lists_offers_it_can_sell_and_a_merchant_all() {
        let (registry, evaluators) = native();
        let locks = [model(json!({}))];
        let sale = Sale {
            registry: &registry,
            evaluators: &evaluators,
            locks: &locks,
            mandates: &[],
            on_sale: &BTreeMap::new(),
        };
        let named = |id: &str, active: bool, parameters: Value| OfferVersion {
            id: id.into(),
            active,
            ..offer(parameters)
        };
        let offers = vec![
            named("sold", true, json!({"priceMinor": 1500, "currency": "USD"})),
            named(
                "withdrawn",
                false,
                json!({"priceMinor": 1500, "currency": "USD"}),
            ),
            named("unpriced", true, json!({})),
        ];
        let seen = |role: &str| {
            listed_offers(&scope(role, "principal:one"), &sale, offers.clone())
                .into_iter()
                .map(|offer| offer.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(seen(BUYER), ["sold"]);
        assert_eq!(seen(GUEST), ["sold"]);
        assert_eq!(seen("merchant"), ["sold", "withdrawn", "unpriced"]);
    }

    #[test]
    fn a_buyer_is_offered_the_version_on_sale_and_a_merchant_every_one() {
        let (registry, evaluators) = native();
        let locks = [model(json!({}))];
        let priced = offer(json!({"priceMinor": 1500, "currency": "USD"}));
        let seen = |role: &str, sold: &[(&str, &str)]| {
            let on_sale: BTreeMap<String, String> = sold
                .iter()
                .map(|(model, version)| ((*model).into(), (*version).into()))
                .collect();
            let sale = Sale {
                registry: &registry,
                evaluators: &evaluators,
                locks: &locks,
                mandates: &[],
                on_sale: &on_sale,
            };
            listed_offers(&scope(role, "principal:one"), &sale, vec![priced.clone()]).len()
        };
        let (id, version) = (locks[0].model_id.as_str(), locks[0].version.as_str());
        assert_eq!(seen(GUEST, &[]), 1);
        assert_eq!(seen(GUEST, &[(id, version)]), 1);
        assert_eq!(seen(GUEST, &[("another", "9.0.0")]), 1);
        assert_eq!(seen(GUEST, &[(id, "9.0.0")]), 0);
        assert_eq!(seen(BUYER, &[(id, "9.0.0")]), 0);
        assert_eq!(seen("merchant", &[(id, "9.0.0")]), 1);
    }

    #[test]
    fn an_offer_whose_model_pins_a_bundled_rule_is_listed_and_priced_by_it() {
        let (registry, evaluators) = native();
        let bundled = ReferenceLinearValuation::new("veyndo.linear.valuation", "1.0.0");
        let digest = &crate::traits::ValuationPort::port_id(&bundled).digest;
        assert!(
            evaluators
                .iter()
                .all(|known| known.artifact_digest != *digest)
        );
        let pin = |digest: &str| {
            model(json!({"_pinnedPorts": {"valuation": {
                "portId": "veyndo.linear.valuation", "version": "1.0.0",
                "runtimeKind": "nativeRust", "digest": digest
            }}}))
        };
        let sold = offer(json!({"priceMinor": 1500, "currency": "EUR"}));
        for (digest, listed) in [(digest.as_str(), 1), ("changed", 0)] {
            let locks = [pin(digest)];
            let sale = Sale {
                registry: &registry,
                evaluators: &evaluators,
                locks: &locks,
                mandates: &[],
                on_sale: &BTreeMap::new(),
            };
            let offers = listed_offers(&scope(GUEST, GUEST_PRINCIPAL), &sale, vec![sold.clone()]);
            assert_eq!(offers.len(), listed, "digest {digest}");
        }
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
    fn a_quote_request_with_a_price_field_nobody_reads_is_refused() {
        let input = json!({"selectionKey": "plan", "unitMinor": 1500, "quantity": 1, "taxBps": 0,
            "currency": "EUR"});
        let read = |input: Value| serde_json::from_value::<crate::valuation::ValuationInput>(input);
        assert!(read(input.clone()).is_ok());
        for name in ["unit_minor", "price_minor", "tax_bps", "discount_bps"] {
            let mut stated = input.clone();
            stated[name] = json!(1);
            let refused = read(stated).unwrap_err().to_string();
            assert!(refused.contains(name), "{refused}");
        }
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
    fn only_the_buyer_of_an_agreement_owes_what_the_buyer_owes() {
        let owes = |debtor: &str, principal: &str, buyer: bool| {
            let node = spoken(debtor, "veyndo:fleet:return", "manual");
            attestable(&node, &scope(BUYER, principal), buyer).is_ok()
        };
        assert!(owes("buyer", "principal:one", true));
        assert!(owes("principal:one", "principal:one", false));
        assert!(!owes("buyer", "principal:one", false));
        assert!(!owes("merchant", "principal:one", true));
        assert!(!owes("principal:two", "principal:one", true));
        assert!(!owes("merchant", "merchant", false) && !owes("buyer", GUEST_PRINCIPAL, false));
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
