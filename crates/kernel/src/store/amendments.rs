//! Agreement amendments: a proposed delta of obligations, edges and postings, accepted once inside the caller's transaction.
use super::history::record;
use super::{AmendmentDelta, PgKernelStore, parse_obligation_state};
use crate::binding::{Agreement, Amendment};
use crate::ledger::LedgerAccount;
use crate::obligation_dag::{ObligationDag, ObligationEdge, ObligationNode, ObligationState};
use crate::references::{impersonal_document, reference};
use crate::replay::EntityKind as Kind;
use crate::traits::KernelError;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};

impl PgKernelStore {
    /// Atom 4: Propose a versioned Agreement amendment idempotently inside an active tenant connection.
    pub async fn propose_amendment_in_conn(
        conn: &mut PgConnection,
        amendment: &Amendment,
    ) -> Result<Amendment, KernelError> {
        if amendment.idempotency_key.trim().is_empty() {
            return Err(KernelError::validation(
                "amendment idempotency_key required",
            ));
        }
        // The agreement lock keeps the next sequence number unique across concurrent proposals.
        Self::lock_agreement_in_conn(&mut *conn, &amendment.tenant, &amendment.agreement_id)
            .await?;
        if let Some(existing) = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id AS "agreement_id!", amendment_seq AS "amendment_seq!",
                   delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!",
                   approved_by_principal_id, digest AS "digest!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            amendment.tenant,
            amendment.idempotency_key
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("check amendment idempotency failed: {e}")))?
        {
            return Ok(Amendment {
                tenant: amendment.tenant.clone(),
                id: existing.id,
                agreement_id: existing.agreement_id,
                amendment_seq: existing.amendment_seq,
                delta_dag: existing.delta_dag,
                delta_ledger: existing.delta_ledger,
                state: existing.state,
                proposer_principal_id: existing.proposer_principal_id,
                approved_by_principal_id: existing.approved_by_principal_id,
                digest: existing.digest,
                idempotency_key: amendment.idempotency_key.clone(),
            });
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
            amendment.tenant,
            amendment.agreement_id
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("query amendment seq failed: {e}")))?;
        let seq = if amendment.amendment_seq > max_seq {
            amendment.amendment_seq
        } else {
            max_seq + 1
        };

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_amendments (
                tenant, id, agreement_id, amendment_seq, delta_dag, delta_ledger,
                state, proposer_principal_id, approved_by_principal_id, digest, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'proposed', $7, NULL, $8, $9)
            "#,
            amendment.tenant,
            amendment.id,
            amendment.agreement_id,
            seq,
            amendment.delta_dag,
            amendment.delta_ledger,
            amendment.proposer_principal_id,
            amendment.digest,
            amendment.idempotency_key
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert amendment failed: {e}")))?;
        record(
            conn,
            &amendment.tenant,
            Kind::Amendment,
            std::slice::from_ref(&amendment.id),
            "amendment.proposed",
        )
        .await?;

        let mut out = amendment.clone();
        out.amendment_seq = seq;
        out.state = "proposed".into();
        out.approved_by_principal_id = None;
        Ok(out)
    }

    /// Atom 4: Propose a versioned Agreement amendment idempotently without mutating active terms.
    pub async fn propose_amendment(&self, amendment: &Amendment) -> Result<Amendment, KernelError> {
        let mut tx = self.begin_tenant_tx(&amendment.tenant).await?;
        let out = Self::propose_amendment_in_conn(&mut tx, amendment).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit propose amendment failed: {e}")))?;
        Ok(out)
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
        for add in &delta.added_obligations {
            add.validate()?;
            all_nodes.push(add.clone());
        }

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
                    type_uri, payload, state, trigger_kind, revision
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 1)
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
                node.trigger_kind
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

    /// Atom 4+5+6: Accept an Amendment inside an active tenant connection, enforcing merged DAG acyclicity and append-only ledger reversals.
    pub async fn accept_amendment_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        amendment_id: &str,
        approver_principal_id: &str,
        delta: AmendmentDelta,
    ) -> Result<Agreement, KernelError> {
        Self::lock_agreement_in_conn(&mut *conn, tenant, agreement_id).await?;
        let am_state = sqlx::query_scalar!(
            r#"
            SELECT state AS "state!"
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

        if am_state == "accepted" {
            return Self::get_agreement_in_conn(conn, tenant, agreement_id).await;
        }
        if am_state != "proposed" {
            return Err(KernelError::conflict(format!(
                "amendment '{amendment_id}' is in state '{am_state}'"
            )));
        }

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

        if let Some(mut ledger_tx) = delta.ledger_tx {
            ledger_tx.tenant = tenant.to_string();
            ledger_tx.agreement_id = Some(agreement_id.to_string());
            let mut seen_accts = BTreeSet::new();
            for entry in &ledger_tx.entries {
                if seen_accts.insert(entry.account_id.clone()) {
                    Self::ensure_ledger_account_in_conn(
                        &mut *conn,
                        &LedgerAccount {
                            tenant: tenant.to_string(),
                            id: entry.account_id.clone(),
                            agreement_id: Some(agreement_id.to_string()),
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
            Self::post_ledger_in_conn(&mut *conn, &ledger_tx).await?;
        }

        Self::enqueue_effects(&mut *conn, tenant, Some(agreement_id), delta.effects).await?;
        sqlx::query!(
            r#"
            UPDATE public.kernel_amendments
            SET state = 'accepted', approved_by_principal_id = $4
            WHERE tenant = $1 AND id = $2 AND agreement_id = $3
            "#,
            tenant,
            amendment_id,
            agreement_id,
            approver_principal_id
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("mark amendment accepted failed: {e}")))?;
        record(
            &mut *conn,
            tenant,
            Kind::Amendment,
            &[amendment_id.to_string()],
            "amendment.accepted",
        )
        .await?;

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
        // An added obligation whose preconditions were satisfied before is open right away.
        Self::advance_obligations(&mut *conn, tenant, agreement_id).await?;
        Self::get_agreement_in_conn(conn, tenant, agreement_id).await
    }

    /// Atom 4+5+6: Accept an Amendment atomically, enforcing merged DAG acyclicity and append-only ledger reversals.
    pub async fn accept_amendment(
        &self,
        tenant: &str,
        agreement_id: &str,
        amendment_id: &str,
        approver_principal_id: &str,
        delta: AmendmentDelta,
    ) -> Result<Agreement, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let agreement = Self::accept_amendment_in_conn(
            &mut tx,
            tenant,
            agreement_id,
            amendment_id,
            approver_principal_id,
            delta,
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit accept amendment failed: {e}")))?;
        Ok(agreement)
    }
}
