//! What a release of a business reads from the kernel: the locks and offers a shop sells by, and how many agreements are open on each version of a model.
use super::PgKernelStore;
use crate::binding::OfferVersion;
use crate::traits::KernelError;
use serde_json::Value;
use sqlx::PgConnection;

/// Open agreements on one version of a model: at least one of their obligations still waits or is due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenAgreements {
    pub model_id: String,
    pub version: String,
    pub open: i64,
}

impl PgKernelStore {
    /// The stored locks a business is described by: the ones named `<model>@<version>` in `published`, compositions, and every lock an offer
    /// other than its own record sells. Orders pin locks of their own under `offer:<lock id>`; those are records.
    pub async fn sold_model_locks_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        published: &[String],
    ) -> Result<Vec<Value>, KernelError> {
        sqlx::query_scalar!(
            r#"
            SELECT l.canonical_json AS "canonical_json!"
            FROM public.kernel_model_locks l
            WHERE l.tenant = $1
              AND (l.model_id || '@' || l.version = ANY($2)
                OR l.canonical_json #> '{definition,parameters,composedOf}' IS NOT NULL
                OR EXISTS (
                  SELECT 1 FROM public.kernel_offers o
                  WHERE o.tenant = l.tenant AND o.model_lock_id = l.id AND o.id <> 'offer:' || l.id))
            ORDER BY l.id
            "#,
            tenant,
            published
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list sold model locks failed: {e}")))
    }

    /// The newest version of every offer the shop makes, without the ones an order recorded for itself.
    pub async fn latest_offers_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
    ) -> Result<Vec<OfferVersion>, KernelError> {
        let rows = sqlx::query!(
            r#"
            SELECT DISTINCT ON (o.id)
                   o.id AS "id!", o.model_lock_id AS "model_lock_id!", o.offer_version AS "offer_version!",
                   o.digest AS "digest!", o.parameters AS "parameters!", o.active AS "active!"
            FROM public.kernel_offers o
            JOIN public.kernel_model_locks l ON l.tenant = o.tenant AND l.id = o.model_lock_id
            WHERE o.tenant = $1
              AND (o.id <> 'offer:' || l.id
                OR l.canonical_json #> '{definition,parameters,composedOf}' IS NOT NULL)
            ORDER BY o.id, o.offer_version DESC
            "#,
            tenant
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list latest offers failed: {e}")))?;
        rows.into_iter()
            .map(|r| {
                Ok(OfferVersion {
                    tenant: tenant.to_owned(),
                    id: r.id,
                    model_lock_id: r.model_lock_id,
                    offer_version: r.offer_version,
                    digest: r.digest,
                    parameters: serde_json::from_value(r.parameters).map_err(|e| {
                        KernelError::internal(format!("decode offer parameters failed: {e}"))
                    })?,
                    active: r.active,
                })
            })
            .collect()
    }

    /// How many agreements are open on each version of the named models. An order that adds lines to a model pins the
    /// lock `<version>+<shape>`; it counts for the version it was sold in.
    pub async fn open_agreements_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        models: &[String],
    ) -> Result<Vec<OpenAgreements>, KernelError> {
        sqlx::query_as!(
            OpenAgreements,
            r#"
            SELECT l.model_id AS "model_id!", split_part(l.version, '+', 1) AS "version!", count(*) AS "open!"
            FROM public.kernel_agreements a
            JOIN public.kernel_model_locks l ON l.tenant = a.tenant AND l.id = a.model_lock_id
            WHERE a.tenant = $1 AND l.model_id = ANY($2)
              AND EXISTS (
                SELECT 1 FROM public.kernel_obligations o
                WHERE o.tenant = a.tenant AND o.agreement_id = a.id AND o.state IN ('pending', 'ready'))
            GROUP BY 1, 2
            ORDER BY 1, 2
            "#,
            tenant,
            models
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("count open agreements failed: {e}")))
    }
}
