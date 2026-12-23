//! Attestations: immutable evidence that settles an obligation, or documents an event on it, inside the caller's transaction.
use super::history::record;
use super::{PgKernelStore, parse_obligation_state};
use crate::effects::{Attestation, AttestationMode, RecordedAttestation};
use crate::obligation_dag::ObligationState;
use crate::references::{proof, reference};
use crate::replay::EntityKind as Kind;
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

/// A stored attestation, whether this call wrote it, and the obligation's state afterwards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttestationReceipt {
    pub attestation: Attestation,
    pub created: bool,
    pub state: ObligationState,
}

impl PgKernelStore {
    /// The attestation recorded under an idempotency key.
    pub async fn find_attestation_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        idempotency_key: &str,
    ) -> Result<Option<RecordedAttestation>, KernelError> {
        let row = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id AS "agreement_id!", obligation_id AS "obligation_id!",
                   attester_principal_id AS "attester_principal_id!",
                   attestation_type AS "attestation_type!",
                   proof_digest AS "proof_digest!", evidence AS "evidence!", satisfies AS "satisfies!",
                   to_jsonb(created_at) #>> '{}' AS "recorded_at!"
            FROM public.kernel_attestations
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            tenant,
            idempotency_key
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("check attestation idempotency failed: {e}")))?;
        Ok(row.map(|r| RecordedAttestation {
            attestation: Attestation {
                tenant: tenant.to_string(),
                id: r.id,
                agreement_id: r.agreement_id,
                obligation_id: r.obligation_id,
                attester_principal_id: r.attester_principal_id,
                attestation_type: r.attestation_type,
                proof_digest: r.proof_digest,
                evidence: r.evidence,
                idempotency_key: idempotency_key.to_string(),
            },
            satisfies: r.satisfies,
            recorded_at: r.recorded_at,
        }))
    }

    /// Every attestation of an agreement, by the time of the transaction that recorded it.
    pub async fn list_attestations_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<RecordedAttestation>, KernelError> {
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", obligation_id AS "obligation_id!",
                   attester_principal_id AS "attester_principal_id!",
                   attestation_type AS "attestation_type!",
                   proof_digest AS "proof_digest!", evidence AS "evidence!",
                   idempotency_key AS "idempotency_key!", satisfies AS "satisfies!",
                   to_jsonb(created_at) #>> '{}' AS "recorded_at!"
            FROM public.kernel_attestations
            WHERE tenant = $1 AND agreement_id = $2
            ORDER BY created_at, id
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list attestations failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| RecordedAttestation {
                attestation: Attestation {
                    tenant: tenant.to_string(),
                    id: r.id,
                    agreement_id: agreement_id.to_string(),
                    obligation_id: r.obligation_id,
                    attester_principal_id: r.attester_principal_id,
                    attestation_type: r.attestation_type,
                    proof_digest: r.proof_digest,
                    evidence: r.evidence,
                    idempotency_key: r.idempotency_key,
                },
                satisfies: r.satisfies,
                recorded_at: r.recorded_at,
            })
            .collect())
    }

    /// Lock the agreement row. Two attestations of one agreement would otherwise each miss the other's
    /// uncommitted settlement and leave a shared successor pending for good.
    pub async fn lock_agreement_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<(), KernelError> {
        sqlx::query_scalar!(
            r#"SELECT revision AS "revision!" FROM public.kernel_agreements WHERE tenant = $1 AND id = $2 FOR UPDATE"#,
            tenant,
            agreement_id
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock agreement failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("agreement '{agreement_id}' not found")))?;
        Ok(())
    }

    /// Atom 5+7: Record an attestation inside an active tenant transaction and move the obligation graph on.
    ///
    /// A repeated idempotency key returns the stored attestation; the same key for another obligation is a conflict.
    pub async fn attest_in_conn(
        conn: &mut PgConnection,
        attestation: &Attestation,
        mode: AttestationMode,
    ) -> Result<AttestationReceipt, KernelError> {
        let tenant = attestation.tenant.as_str();
        reference("attestationType", &attestation.attestation_type)?;
        reference("proofDigest", &attestation.proof_digest)?;
        proof("evidence", &attestation.evidence)?;
        Self::lock_agreement_in_conn(&mut *conn, tenant, &attestation.agreement_id).await?;
        let state = Self::obligation_state(
            &mut *conn,
            tenant,
            &attestation.agreement_id,
            &attestation.obligation_id,
        )
        .await?;
        if let Some(existing) =
            Self::find_attestation_in_conn(&mut *conn, tenant, &attestation.idempotency_key).await?
        {
            if existing.attestation.agreement_id != attestation.agreement_id
                || existing.attestation.obligation_id != attestation.obligation_id
            {
                return Err(KernelError::conflict(format!(
                    "attestation key '{}' already belongs to another obligation",
                    attestation.idempotency_key
                )));
            }
            return Ok(AttestationReceipt {
                attestation: existing.attestation,
                created: false,
                state,
            });
        }
        let admitted = match mode {
            AttestationMode::Settle => state == ObligationState::Ready,
            AttestationMode::SettleWhenReady => {
                matches!(state, ObligationState::Ready | ObligationState::Pending)
            }
            AttestationMode::Evidence => true,
        };
        if !admitted {
            return Err(KernelError::conflict(format!(
                "obligation '{}' is in state '{}'; preconditions not satisfied or already settled",
                attestation.obligation_id,
                state.as_str()
            )));
        }
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_attestations (
                tenant, id, agreement_id, obligation_id, attester_principal_id,
                attestation_type, proof_digest, evidence, idempotency_key, satisfies
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
            tenant,
            attestation.id,
            attestation.agreement_id,
            attestation.obligation_id,
            attestation.attester_principal_id,
            attestation.attestation_type,
            attestation.proof_digest,
            attestation.evidence,
            attestation.idempotency_key,
            mode != AttestationMode::Evidence
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert attestation failed: {e}")))?;
        let state = if mode == AttestationMode::Evidence {
            state
        } else {
            Self::advance_obligations(&mut *conn, tenant, &attestation.agreement_id).await?;
            Self::obligation_state(
                conn,
                tenant,
                &attestation.agreement_id,
                &attestation.obligation_id,
            )
            .await?
        };
        Ok(AttestationReceipt {
            attestation: attestation.clone(),
            created: true,
            state,
        })
    }

    async fn obligation_state(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        obligation_id: &str,
    ) -> Result<ObligationState, KernelError> {
        let raw = sqlx::query_scalar!(
            r#"
            SELECT state AS "state!"
            FROM public.kernel_obligations
            WHERE tenant = $1 AND id = $2 AND agreement_id = $3
            FOR UPDATE
            "#,
            tenant,
            obligation_id,
            agreement_id
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock obligation failed: {e}")))?
        .ok_or_else(|| KernelError::validation("obligation not found on agreement"))?;
        parse_obligation_state(&raw)
    }

    /// Settle every ready obligation that has a settling attestation and open every pending one whose
    /// preconditions are all satisfied or left out, until nothing moves. Needs the agreement lock.
    pub(super) async fn advance_obligations(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<(), KernelError> {
        loop {
            let settled = sqlx::query_scalar!(
                r#"
                UPDATE public.kernel_obligations o
                SET state = 'satisfied', revision = o.revision + 1
                WHERE o.tenant = $1 AND o.agreement_id = $2 AND o.state = 'ready'
                  AND EXISTS (
                      SELECT 1 FROM public.kernel_attestations a
                      WHERE a.tenant = o.tenant AND a.agreement_id = o.agreement_id
                        AND a.obligation_id = o.id AND a.satisfies
                  )
                RETURNING o.id AS "id!"
                "#,
                tenant,
                agreement_id
            )
            .fetch_all(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("satisfy obligation failed: {e}")))?;
            record(
                &mut *conn,
                tenant,
                Kind::Obligation,
                &settled,
                "obligation.satisfied",
            )
            .await?;
            let opened = sqlx::query_scalar!(
                r#"
                UPDATE public.kernel_obligations o
                SET state = 'ready', revision = o.revision + 1
                WHERE o.tenant = $1
                  AND o.agreement_id = $2
                  AND o.state = 'pending'
                  AND NOT EXISTS (
                      SELECT 1
                      FROM public.kernel_obligation_edges e
                      JOIN public.kernel_obligations upstream
                        ON upstream.tenant = e.tenant AND upstream.id = e.from_node_id
                      WHERE e.tenant = o.tenant
                        AND e.agreement_id = o.agreement_id
                        AND e.to_node_id = o.id
                        AND upstream.state NOT IN ('satisfied', 'cancelled')
                  )
                RETURNING o.id AS "id!"
                "#,
                tenant,
                agreement_id
            )
            .fetch_all(&mut *conn)
            .await
            .map_err(|e| {
                KernelError::internal(format!("unlock downstream obligations failed: {e}"))
            })?;
            record(
                &mut *conn,
                tenant,
                Kind::Obligation,
                &opened,
                "obligation.ready",
            )
            .await?;
            if opened.is_empty() {
                return Ok(());
            }
        }
    }

    /// Atom 5+7: Submit an immutable Attestation inside an active tenant transaction, satisfy its Obligation, and unlock downstream DAG nodes.
    pub async fn submit_attestation_in_conn(
        conn: &mut PgConnection,
        attestation: &Attestation,
    ) -> Result<(Attestation, bool), KernelError> {
        let receipt = Self::attest_in_conn(conn, attestation, AttestationMode::Settle).await?;
        Ok((receipt.attestation, receipt.created))
    }

    /// Atom 5+7: Submit an immutable Attestation, mark its Obligation satisfied, and unlock downstream DAG nodes.
    pub async fn submit_attestation(
        &self,
        attestation: &Attestation,
    ) -> Result<(Attestation, bool), KernelError> {
        let mut tx = self.begin_tenant_tx(&attestation.tenant).await?;
        let res = Self::submit_attestation_in_conn(&mut tx, attestation).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit attestation tx failed: {e}")))?;
        Ok(res)
    }
}
