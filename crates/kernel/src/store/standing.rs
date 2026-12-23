//! Where the promises behind some records stand: what each still waits for, and when and with what it ended. One statement answers for the records of many agreements.
use super::PgKernelStore;
use crate::traits::KernelError;
use sqlx::PgConnection;

/// The promise a claim names, seen from its record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimStanding {
    pub claim: String,
    /// The steps that come first and are still open.
    pub waits_for: Vec<String>,
    /// When the first of the asked facts was recorded.
    pub ended_at: Option<i64>,
    /// The part of the agreement that brought the end, when a fact names one.
    pub because: Option<String>,
}

impl PgKernelStore {
    /// The standing of the promises these claims were recorded for. `ends` are the facts that mean the end of one.
    pub async fn standing_of_claims_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        claims: &[String],
        ends: &[String],
    ) -> Result<Vec<ClaimStanding>, KernelError> {
        if claims.is_empty() {
            return Ok(Vec::new());
        }
        sqlx::query_as!(
            ClaimStanding,
            r#"
            SELECT c.idempotency_key AS "claim!",
                   ARRAY(SELECT f.node_key FROM public.kernel_obligation_edges e
                         JOIN public.kernel_obligations f ON f.tenant = e.tenant AND f.id = e.from_node_id
                         WHERE e.tenant = c.tenant AND e.agreement_id = c.agreement_id AND e.to_node_id = c.obligation_id
                           AND f.state IN ('pending', 'ready') ORDER BY f.node_key) AS "waits_for!",
                   p.ended_at AS "ended_at?", p.because AS "because?"
            FROM public.kernel_attestations c
            LEFT JOIN LATERAL (
                SELECT extract(epoch FROM min(a.created_at))::bigint AS ended_at, max(a.evidence->>'because') AS because
                FROM public.kernel_attestations a
                WHERE a.tenant = c.tenant AND a.agreement_id = c.agreement_id AND a.obligation_id = c.obligation_id
                  AND a.attestation_type = ANY($3)) p ON true
            WHERE c.tenant = $1 AND c.idempotency_key = ANY($2)
            "#,
            tenant,
            claims,
            ends
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read the standing of claims failed: {e}")))
    }
}
