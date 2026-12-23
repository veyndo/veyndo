//! Agreement amendments: one side proposes a change of obligations, edges, postings and terms, the other accepts exactly the stored one.
use super::history::record;
use super::{PgKernelStore, parse_obligation_state};
use crate::binding::{Agreement, Amendment, SELLER_PARTY};
use crate::bound_amount::BoundAmount;
use crate::ledger::{LedgerAccount, LedgerTransaction};
use crate::obligation_dag::{ObligationDag, ObligationEdge, ObligationNode, ObligationState};
use crate::references::{impersonal_document, reference};
use crate::replay::EntityKind as Kind;
use crate::terms::{TermsChange, published_due};
use crate::traits::KernelError;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};

/// The change of an agreement, read from a stored proposal.
#[derive(Clone, Debug, Default)]
pub struct AmendmentDelta {
    pub added_obligations: Vec<ObligationNode>,
    pub added_edges: Vec<ObligationEdge>,
    pub cancel_node_keys: Vec<String>,
    pub ledger_tx: Option<LedgerTransaction>,
    /// New terms for periods that begin after the acceptance.
    pub terms: Option<TermsChange>,
}

/// The change of obligations as clients and the shop write it. A field without a meaning here makes the proposal
/// unreadable; a new kind of change therefore needs its own field, or nobody could accept it.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct DeltaDag {
    #[serde(rename = "reason")]
    _reason: IgnoredAny,
    #[serde(alias = "addNodes", alias = "addedObligations")]
    add_nodes: Vec<Value>,
    #[serde(alias = "addEdges", alias = "addedEdges")]
    add_edges: Vec<Value>,
    #[serde(alias = "cancelNodeKeys")]
    cancel_node_keys: Vec<String>,
    terms: Option<Value>,
}

const NODE_FIELDS: [&str; 7] = [
    "nodeKey",
    "debtorParty",
    "creditorParty",
    "typeUri",
    "payload",
    "state",
    "triggerKind",
];
const EDGE_FIELDS: [&str; 3] = ["fromNode", "toNode", "edgeKind"];

fn unreadable(what: &str, reason: impl std::fmt::Display) -> KernelError {
    KernelError::validation(format!("unreadable amendment {what}: {reason}"))
}

/// Reads list entries that have only the known fields, so nothing the proposer wrote is dropped.
fn entries<T: for<'de> Deserialize<'de>>(
    raw: Vec<Value>,
    known: &[&str],
) -> Result<Vec<T>, KernelError> {
    raw.into_iter()
        .map(|entry| {
            let unknown = entry
                .as_object()
                .and_then(|fields| fields.keys().find(|key| !known.contains(&key.as_str())));
            if let Some(key) = unknown {
                return Err(unreadable("deltaDag", format!("unknown field '{key}'")));
            }
            serde_json::from_value(entry).map_err(|e| unreadable("deltaDag", e))
        })
        .collect()
}

fn is_empty(value: &Value) -> bool {
    value.is_null() || value.as_object().is_some_and(serde_json::Map::is_empty)
}

impl AmendmentDelta {
    /// Reads the change of a proposal. What cannot be read completely is an error, never an empty change.
    pub fn stored(amendment: &Amendment) -> Result<Self, KernelError> {
        let dag: DeltaDag = if is_empty(&amendment.delta_dag) {
            DeltaDag::default()
        } else {
            serde_json::from_value(amendment.delta_dag.clone())
                .map_err(|e| unreadable("deltaDag", e))?
        };
        let ledger_tx = if is_empty(&amendment.delta_ledger) {
            None
        } else {
            let mut posting: LedgerTransaction =
                serde_json::from_value(amendment.delta_ledger.clone())
                    .map_err(|e| unreadable("deltaLedger", e))?;
            posting.verify_conservation()?;
            // Shop, agreement and key follow from the amendment, so one amendment posts once.
            posting.tenant.clone_from(&amendment.tenant);
            posting.agreement_id = Some(amendment.agreement_id.clone());
            posting.idempotency_key = format!("amendment:{}", amendment.id);
            Some(posting)
        };
        let added_obligations: Vec<ObligationNode> = entries(dag.add_nodes, &NODE_FIELDS)?;
        for node in &added_obligations {
            node.validate()?;
            published_due(node)?;
        }
        Ok(Self {
            added_obligations,
            added_edges: entries(dag.add_edges, &EDGE_FIELDS)?,
            cancel_node_keys: dag.cancel_node_keys,
            ledger_tx,
            terms: dag.terms.as_ref().map(TermsChange::parse).transpose()?,
        })
    }

    /// The money the change binds: its posting or the amounts its new obligations state, whichever is larger. New terms
    /// bind nothing yet; each period counts its own bill when it closes.
    pub fn bound(&self) -> Result<BoundAmount, KernelError> {
        let promised = BoundAmount::promised(&self.added_obligations)?;
        match &self.ledger_tx {
            Some(posting) => BoundAmount::posted(posting)?.or_larger(promised),
            None => Ok(promised),
        }
    }
}

/// Who accepts a proposal, for which side, and which stored change they saw.
#[derive(Clone, Copy, Debug)]
pub struct Acceptance<'a> {
    pub principal_id: &'a str,
    /// [`SELLER_PARTY`] or a principal of the agreement.
    pub party: &'a str,
    /// The digest of the proposal the acceptance is about.
    pub proposal_digest: &'a str,
}

/// An amendment after a call: the agreement, the amendment and whether this call wrote it.
#[derive(Clone, Debug)]
pub struct AmendmentReceipt {
    pub agreement: Agreement,
    pub amendment: Amendment,
    pub created: bool,
}

/// The seller side belongs to every agreement of the shop; any other side is a principal the agreement names.
fn check_party(agreement: &Agreement, party: &str) -> Result<(), KernelError> {
    if party == SELLER_PARTY || agreement.parties.iter().any(|p| p == party) {
        return Ok(());
    }
    Err(KernelError::unauthorized(
        "only a party of the agreement proposes or accepts a change",
    ))
}

impl PgKernelStore {
    /// Atom 4: Propose a change of an agreement for the side `proposer_party`, once per idempotency key.
    ///
    /// The stored change gets its sequence number and digest here. A change that cannot be read is refused.
    pub async fn propose_amendment_in_conn(
        conn: &mut PgConnection,
        amendment: &Amendment,
    ) -> Result<AmendmentReceipt, KernelError> {
        if amendment.idempotency_key.trim().is_empty() {
            return Err(KernelError::validation(
                "amendment idempotency_key required",
            ));
        }
        let party = amendment.proposer_party.as_deref().ok_or_else(|| {
            KernelError::validation("an amendment names the party that proposes it")
        })?;
        let tenant = amendment.tenant.as_str();
        // The agreement lock keeps the next sequence number unique across concurrent proposals.
        Self::lock_agreement_in_conn(&mut *conn, tenant, &amendment.agreement_id).await?;
        let agreement =
            Self::get_agreement_in_conn(&mut *conn, tenant, &amendment.agreement_id).await?;
        check_party(&agreement, party)?;
        // JSONB may write a number or key order differently, so the digest covers what the database returns.
        let stored = sqlx::query!(
            r#"SELECT $1::jsonb AS "dag!", $2::jsonb AS "ledger!""#,
            amendment.delta_dag,
            amendment.delta_ledger
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("normalize amendment failed: {e}")))?;
        let mut proposal = Amendment {
            delta_dag: stored.dag,
            delta_ledger: stored.ledger,
            state: "proposed".into(),
            approved_by_principal_id: None,
            ..amendment.clone()
        };
        if let Some(existing) =
            Self::amendment_by_key_in_conn(&mut *conn, tenant, &amendment.idempotency_key).await?
        {
            if existing.agreement_id != proposal.agreement_id
                || existing.proposer_party != proposal.proposer_party
                || existing.delta_dag != proposal.delta_dag
                || existing.delta_ledger != proposal.delta_ledger
            {
                return Err(KernelError::conflict(
                    "this idempotency key already proposed another change",
                ));
            }
            return Ok(AmendmentReceipt {
                agreement,
                amendment: existing,
                created: false,
            });
        }
        if let Some(change) = AmendmentDelta::stored(&proposal)?.terms {
            Self::check_terms_change_in_conn(&mut *conn, tenant, &proposal.agreement_id, &change)
                .await?;
        }

        reference("amendmentId", &amendment.id)?;
        impersonal_document("deltaDag", &amendment.delta_dag)?;
        impersonal_document("deltaLedger", &amendment.delta_ledger)?;
        let max_seq: i32 = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(MAX(amendment_seq), 0)::integer AS "max_seq!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND agreement_id = $2
            "#,
            tenant,
            amendment.agreement_id
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("query amendment seq failed: {e}")))?;
        proposal.amendment_seq = amendment.amendment_seq.max(max_seq + 1);
        proposal.digest = proposal.proposal_digest()?;

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_amendments (
                tenant, id, agreement_id, amendment_seq, delta_dag, delta_ledger,
                state, proposer_principal_id, proposer_party, approved_by_principal_id, digest, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'proposed', $7, $8, NULL, $9, $10)
            "#,
            tenant,
            proposal.id,
            proposal.agreement_id,
            proposal.amendment_seq,
            proposal.delta_dag,
            proposal.delta_ledger,
            proposal.proposer_principal_id,
            proposal.proposer_party,
            proposal.digest,
            proposal.idempotency_key
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| {
            if e.as_database_error().is_some_and(|db| db.is_unique_violation()) {
                KernelError::conflict(format!("amendment '{}' already exists", proposal.id))
            } else {
                KernelError::internal(format!("insert amendment failed: {e}"))
            }
        })?;
        record(
            conn,
            tenant,
            Kind::Amendment,
            std::slice::from_ref(&proposal.id),
            "amendment.proposed",
        )
        .await?;
        Ok(AmendmentReceipt {
            agreement,
            amendment: proposal,
            created: true,
        })
    }

    /// Atom 4: Propose a change of an agreement without changing its terms.
    pub async fn propose_amendment(&self, amendment: &Amendment) -> Result<Amendment, KernelError> {
        let mut tx = self.begin_tenant_tx(&amendment.tenant).await?;
        let out = Self::propose_amendment_in_conn(&mut tx, amendment).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit propose amendment failed: {e}")))?;
        Ok(out.amendment)
    }

    async fn amendment_by_key_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        idempotency_key: &str,
    ) -> Result<Option<Amendment>, KernelError> {
        sqlx::query_as!(
            Amendment,
            r#"
            SELECT tenant AS "tenant!", id AS "id!", agreement_id AS "agreement_id!",
                   amendment_seq AS "amendment_seq!", delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!", proposer_party,
                   approved_by_principal_id, digest AS "digest!", idempotency_key AS "idempotency_key!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            tenant,
            idempotency_key
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("check amendment idempotency failed: {e}")))
    }

    async fn load_and_validate_amended_dag(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        delta: &AmendmentDelta,
    ) -> Result<(BTreeMap<String, String>, Vec<ObligationEdge>), KernelError> {
        let existing_nodes = sqlx::query!(
            r#"
            SELECT id AS "id!", node_key AS "node_key!", debtor_party AS "debtor_party!",
                   creditor_party AS "creditor_party!", type_uri AS "type_uri!",
                   payload AS "payload!", state AS "state!", trigger_kind AS "trigger_kind!"
            FROM public.kernel_obligations
            WHERE tenant = $1 AND agreement_id = $2
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| {
            KernelError::internal(format!("load obligations for amendment failed: {e}"))
        })?;

        let existing_edges = sqlx::query!(
            r#"
            SELECT f.node_key AS "from_node!", t.node_key AS "to_node!", e.edge_kind AS "edge_kind!"
            FROM public.kernel_obligation_edges e
            JOIN public.kernel_obligations f ON f.tenant = e.tenant AND f.id = e.from_node_id
            JOIN public.kernel_obligations t ON t.tenant = e.tenant AND t.id = e.to_node_id
            WHERE e.tenant = $1 AND e.agreement_id = $2
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("load edges for amendment failed: {e}")))?;

        let mut key_to_id: BTreeMap<String, String> = BTreeMap::new();
        let mut node_states: BTreeMap<String, ObligationState> = BTreeMap::new();
        let mut all_nodes =
            Vec::with_capacity(existing_nodes.len() + delta.added_obligations.len());
        for r in existing_nodes {
            let st = parse_obligation_state(&r.state)?;
            key_to_id.insert(r.node_key.clone(), r.id);
            node_states.insert(r.node_key.clone(), st);
            all_nodes.push(ObligationNode {
                node_key: r.node_key,
                debtor_party: r.debtor_party,
                creditor_party: r.creditor_party,
                type_uri: r.type_uri,
                payload: r.payload,
                state: st,
                trigger_kind: r.trigger_kind,
            });
        }
        for cancel_key in &delta.cancel_node_keys {
            let Some(st) = node_states.get(cancel_key) else {
                return Err(KernelError::validation(format!(
                    "cannot cancel missing obligation '{cancel_key}'"
                )));
            };
            if *st == ObligationState::Satisfied {
                return Err(KernelError::conflict(format!(
                    "cannot cancel already satisfied obligation '{cancel_key}'; use compensating obligation"
                )));
            }
        }
        all_nodes.extend(delta.added_obligations.iter().cloned());

        let mut all_edges = Vec::with_capacity(existing_edges.len() + delta.added_edges.len());
        for e in existing_edges {
            all_edges.push(ObligationEdge {
                from_node: e.from_node,
                to_node: e.to_node,
                edge_kind: e.edge_kind,
            });
        }
        for e in &delta.added_edges {
            all_edges.push(e.clone());
        }
        ObligationDag::new(all_nodes, all_edges.clone()).validate_acyclic()?;
        Ok((key_to_id, all_edges))
    }

    async fn apply_amendment_dag_changes(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        delta: &AmendmentDelta,
        key_to_id: &mut BTreeMap<String, String>,
        all_edges: &[ObligationEdge],
    ) -> Result<(), KernelError> {
        let incoming_new: BTreeSet<String> = all_edges.iter().map(|e| e.to_node.clone()).collect();
        let mut opened = Vec::new();
        for node in &delta.added_obligations {
            let ob_id = uuid::Uuid::new_v4().to_string();
            let init_state = if incoming_new.contains(&node.node_key) {
                ObligationState::Pending.as_str()
            } else {
                ObligationState::Ready.as_str()
            };
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_obligations (
                    tenant, id, agreement_id, node_key, debtor_party, creditor_party,
                    type_uri, payload, state, trigger_kind, due_at, revision
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, public.economic_now() + make_interval(secs => $11::bigint), 1)
                "#,
                tenant,
                ob_id,
                agreement_id,
                node.node_key,
                node.debtor_party,
                node.creditor_party,
                node.type_uri,
                node.payload,
                init_state,
                node.trigger_kind,
                // The time the obligation states counts from the acceptance.
                published_due(node)?.map(|rule| rule.due_at(0))
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert amended obligation failed: {e}")))?;
            opened.push(ob_id.clone());
            key_to_id.insert(node.node_key.clone(), ob_id);
        }
        record(
            &mut *conn,
            tenant,
            Kind::Obligation,
            &opened,
            "obligation.opened",
        )
        .await?;
        for edge in &delta.added_edges {
            let from_id = key_to_id.get(&edge.from_node).ok_or_else(|| {
                KernelError::validation(format!("missing edge from '{}'", edge.from_node))
            })?;
            let to_id = key_to_id.get(&edge.to_node).ok_or_else(|| {
                KernelError::validation(format!("missing edge to '{}'", edge.to_node))
            })?;
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_obligation_edges (tenant, agreement_id, from_node_id, to_node_id, edge_kind)
                VALUES ($1, $2, $3, $4, $5)
                ON CONFLICT DO NOTHING
                "#,
                tenant,
                agreement_id,
                from_id,
                to_id,
                edge.edge_kind
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert amended edge failed: {e}")))?;
        }
        let cancelled = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_obligations
            SET state = 'cancelled', revision = revision + 1
            WHERE tenant = $1 AND agreement_id = $2 AND node_key = ANY($3) AND state <> 'cancelled'
            RETURNING id AS "id!"
            "#,
            tenant,
            agreement_id,
            &delta.cancel_node_keys
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("cancel obligation failed: {e}")))?;
        record(
            conn,
            tenant,
            Kind::Obligation,
            &cancelled,
            "obligation.cancelled",
        )
        .await
    }

    /// Atom 4+5+6: Accept a proposal of the other side and apply exactly the stored change, once.
    ///
    /// The acceptance names the digest of the proposal. Repeating it returns the agreement without a second change.
    pub async fn accept_amendment_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        amendment_id: &str,
        acceptance: Acceptance<'_>,
    ) -> Result<AmendmentReceipt, KernelError> {
        Self::lock_agreement_in_conn(&mut *conn, tenant, agreement_id).await?;
        let agreement = Self::get_agreement_in_conn(&mut *conn, tenant, agreement_id).await?;
        check_party(&agreement, acceptance.party)?;
        let amendment = sqlx::query_as!(
            Amendment,
            r#"
            SELECT tenant AS "tenant!", id AS "id!", agreement_id AS "agreement_id!",
                   amendment_seq AS "amendment_seq!", delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!", proposer_party,
                   approved_by_principal_id, digest AS "digest!", idempotency_key AS "idempotency_key!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND id = $2 AND agreement_id = $3
            FOR UPDATE
            "#,
            tenant,
            amendment_id,
            agreement_id
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock amendment failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("amendment '{amendment_id}' not found")))?;

        let proposer = amendment.proposer_party.as_deref().ok_or_else(|| {
            KernelError::conflict(format!(
                "amendment '{amendment_id}' does not say which side proposed it; propose the change again"
            ))
        })?;
        if proposer == acceptance.party
            || amendment.proposer_principal_id == acceptance.principal_id
        {
            return Err(KernelError::unauthorized(
                "only the other party accepts a proposed change",
            ));
        }
        if amendment.digest != acceptance.proposal_digest
            || amendment.proposal_digest()? != amendment.digest
        {
            return Err(KernelError::conflict(format!(
                "proposalDigest is not the digest of amendment '{amendment_id}'; read the proposal again"
            )));
        }
        match amendment.state.as_str() {
            "proposed" => {}
            "accepted"
                if amendment.approved_by_principal_id.as_deref()
                    == Some(acceptance.principal_id) =>
            {
                return Ok(AmendmentReceipt {
                    agreement,
                    amendment,
                    created: false,
                });
            }
            state => {
                return Err(KernelError::conflict(format!(
                    "amendment '{amendment_id}' is in state '{state}'"
                )));
            }
        }
        let delta = AmendmentDelta::stored(&amendment)?;
        Self::apply_amendment_in_conn(conn, amendment, delta, acceptance.principal_id).await
    }

    /// Records a change the shop's own order already made: obligations that came, went or were cancelled with it.
    ///
    /// The order is the record both sides hold, so nobody accepts it again. It carries no money: a change with a
    /// posting is a proposal to the other side. No EIS verb leads here.
    pub async fn record_order_change_in_conn(
        conn: &mut PgConnection,
        change: &Amendment,
    ) -> Result<Agreement, KernelError> {
        let delta = AmendmentDelta::stored(change)?;
        if delta.ledger_tx.is_some() || delta.terms.is_some() {
            return Err(KernelError::validation(
                "a change with a posting or new terms needs the other party's acceptance",
            ));
        }
        let change = Amendment {
            proposer_party: Some(SELLER_PARTY.into()),
            ..change.clone()
        };
        Self::lock_agreement_in_conn(&mut *conn, &change.tenant, &change.agreement_id).await?;
        let known =
            Self::amendment_by_key_in_conn(&mut *conn, &change.tenant, &change.idempotency_key)
                .await?;
        if known.is_some_and(|known| known.state == "accepted") {
            return Self::get_agreement_in_conn(conn, &change.tenant, &change.agreement_id).await;
        }
        let proposed = Self::propose_amendment_in_conn(&mut *conn, &change).await?;
        Self::apply_amendment_in_conn(
            conn,
            proposed.amendment,
            delta,
            &change.proposer_principal_id,
        )
        .await
        .map(|receipt| receipt.agreement)
    }

    async fn apply_amendment_in_conn(
        conn: &mut PgConnection,
        mut amendment: Amendment,
        delta: AmendmentDelta,
        accepted_by: &str,
    ) -> Result<AmendmentReceipt, KernelError> {
        let (tenant, agreement_id) = (amendment.tenant.as_str(), amendment.agreement_id.as_str());
        let (mut key_to_id, all_edges) =
            Self::load_and_validate_amended_dag(&mut *conn, tenant, agreement_id, &delta).await?;
        Self::apply_amendment_dag_changes(
            &mut *conn,
            tenant,
            agreement_id,
            &delta,
            &mut key_to_id,
            &all_edges,
        )
        .await?;
        if let Some(posting) = &delta.ledger_tx {
            Self::post_amendment(&mut *conn, posting).await?;
        }
        sqlx::query!(
            r#"
            UPDATE public.kernel_amendments
            SET state = 'accepted', approved_by_principal_id = $3
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            amendment.id,
            accepted_by
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("mark amendment accepted failed: {e}")))?;
        record(
            &mut *conn,
            tenant,
            Kind::Amendment,
            std::slice::from_ref(&amendment.id),
            "amendment.accepted",
        )
        .await?;
        if let Some(change) = &delta.terms {
            Self::amend_terms_in_conn(&mut *conn, tenant, agreement_id, &amendment.id, change)
                .await?;
        }

        sqlx::query!(
            r#"
            UPDATE public.kernel_agreements
            SET revision = revision + 1
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            agreement_id
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("bump agreement revision failed: {e}")))?;
        record(
            &mut *conn,
            tenant,
            Kind::Agreement,
            &[agreement_id.to_string()],
            "agreement.amended",
        )
        .await?;
        // An added obligation whose preconditions were satisfied before is open right away, and one left out holds nothing back.
        Self::advance_obligations(&mut *conn, tenant, agreement_id).await?;
        let agreement = Self::get_agreement_in_conn(conn, tenant, agreement_id).await?;
        amendment.state = "accepted".into();
        amendment.approved_by_principal_id = Some(accepted_by.to_string());
        Ok(AmendmentReceipt {
            agreement,
            amendment,
            created: true,
        })
    }

    /// Posts the change of an amendment, opening the accounts it names.
    async fn post_amendment(
        conn: &mut PgConnection,
        posting: &LedgerTransaction,
    ) -> Result<(), KernelError> {
        let mut seen = BTreeSet::new();
        for entry in &posting.entries {
            if seen.insert(entry.account_id.as_str()) {
                Self::ensure_ledger_account_in_conn(
                    &mut *conn,
                    &LedgerAccount {
                        tenant: posting.tenant.clone(),
                        id: entry.account_id.clone(),
                        agreement_id: posting.agreement_id.clone(),
                        holder_ref: entry.account_id.clone(),
                        account_kind: "amendment".into(),
                        unit: entry.unit.clone(),
                        balance_minor: 0,
                        revision: 1,
                    },
                )
                .await?;
            }
        }
        if !Self::post_ledger_in_conn(conn, posting).await?.created {
            return Err(KernelError::conflict(
                "the key of this amendment already names another posting",
            ));
        }
        Ok(())
    }

    /// Atom 4+5+6: Accept a proposal of the other side atomically.
    pub async fn accept_amendment(
        &self,
        tenant: &str,
        agreement_id: &str,
        amendment_id: &str,
        acceptance: Acceptance<'_>,
    ) -> Result<Agreement, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let receipt =
            Self::accept_amendment_in_conn(&mut tx, tenant, agreement_id, amendment_id, acceptance)
                .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit accept amendment failed: {e}")))?;
        Ok(receipt.agreement)
    }

    /// Atom 4: One amendment by id.
    pub async fn get_amendment(
        &self,
        tenant: &str,
        amendment_id: &str,
    ) -> Result<Amendment, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let amendment = sqlx::query_as!(
            Amendment,
            r#"
            SELECT tenant AS "tenant!", id AS "id!", agreement_id AS "agreement_id!",
                   amendment_seq AS "amendment_seq!", delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!", proposer_party,
                   approved_by_principal_id, digest AS "digest!", idempotency_key AS "idempotency_key!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            amendment_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("get amendment failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("amendment '{amendment_id}' not found")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get amendment failed: {e}")))?;
        Ok(amendment)
    }

    /// Atom 4: The amendments of an agreement in the order they were proposed.
    pub async fn list_amendments(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<Amendment>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let amendments = sqlx::query_as!(
            Amendment,
            r#"
            SELECT tenant AS "tenant!", id AS "id!", agreement_id AS "agreement_id!",
                   amendment_seq AS "amendment_seq!", delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!", proposer_party,
                   approved_by_principal_id, digest AS "digest!", idempotency_key AS "idempotency_key!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND agreement_id = $2
            ORDER BY amendment_seq
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list amendments failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list amendments failed: {e}")))?;
        Ok(amendments)
    }
}
