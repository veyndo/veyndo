//! Versions of an offer: a changed price is a new version, one version is on sale at a time, and a withdrawn offer has none.
use super::{Kind, PgKernelStore, record};
use crate::binding::OfferVersion;
use crate::references::{impersonal, impersonal_document};
use crate::traits::{KernelError, canonical_sha256};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// What a new version of an offer sells: the model it is bound to and the prices and terms it states.
#[derive(Clone, Debug)]
pub struct OfferTerms<'a> {
    pub model_lock_id: &'a str,
    pub parameters: BTreeMap<String, Value>,
}

/// The name of an offer version in the history. The first version keeps the name of its offer.
pub(super) fn history_id(offer_id: &str, version: i32) -> String {
    if version == 1 {
        offer_id.to_string()
    } else {
        format!("{offer_id}|v{version}")
    }
}

fn failed(what: &str, error: sqlx::Error) -> KernelError {
    KernelError::internal(format!("{what} failed: {error}"))
}

impl PgKernelStore {
    /// Hold an offer for the rest of the transaction, so that two changes of it follow each other. A change that takes over
    /// something from the version on sale holds the offer before it reads that version, and the settings before the offer.
    pub async fn lock_offer_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        offer_id: &str,
    ) -> Result<(), KernelError> {
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 7737))",
            serde_json::json!([tenant, offer_id]).to_string()
        )
        .execute(conn)
        .await
        .map_err(|e| failed("lock offer", e))?;
        Ok(())
    }

    /// Every version of an offer, the first one first. None when the shop never published it.
    pub async fn offer_versions_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        offer_id: &str,
    ) -> Result<Vec<OfferVersion>, KernelError> {
        Self::versions_of_offers_in_conn(conn, tenant, &[offer_id.to_string()]).await
    }

    /// Every version of these offers, by offer and then the first one first.
    pub async fn versions_of_offers_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        offer_ids: &[String],
    ) -> Result<Vec<OfferVersion>, KernelError> {
        Ok(sqlx::query!(
            r#"
            SELECT id AS "id!", model_lock_id AS "model_lock_id!", offer_version AS "offer_version!", digest AS "digest!",
                   parameters AS "parameters!", active AS "active!"
            FROM public.kernel_offers
            WHERE tenant = $1 AND id = ANY($2)
            ORDER BY id, offer_version
            "#,
            tenant,
            offer_ids
        )
        .fetch_all(conn)
        .await
        .map_err(|e| failed("read offer versions", e))?
        .into_iter()
        .map(|row| OfferVersion {
            tenant: tenant.to_string(),
            id: row.id,
            model_lock_id: row.model_lock_id,
            offer_version: row.offer_version,
            digest: row.digest,
            parameters: serde_json::from_value(row.parameters).unwrap_or_default(),
            active: row.active,
        })
        .collect())
    }

    /// What the offer versions state that these agreements were made on, by the idempotency key of the agreement.
    pub async fn offers_of_agreements_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_keys: &[String],
    ) -> Result<Vec<(String, BTreeMap<String, Value>)>, KernelError> {
        if agreement_keys.is_empty() {
            return Ok(Vec::new());
        }
        Ok(sqlx::query!(
            r#"
            SELECT a.idempotency_key AS "key!", o.parameters AS "parameters!"
            FROM public.kernel_agreements a
            JOIN public.kernel_offers o ON o.tenant = a.tenant AND o.id = a.offer_id AND o.offer_version = a.offer_version
            WHERE a.tenant = $1 AND a.idempotency_key = ANY($2)
            "#,
            tenant,
            agreement_keys
        )
        .fetch_all(conn)
        .await
        .map_err(|e| failed("read the offers of agreements", e))?
        .into_iter()
        .map(|row| (row.key, serde_json::from_value(row.parameters).unwrap_or_default()))
        .collect())
    }

    /// Take the version that is on sale off it. Quotes and agreements on it keep it.
    async fn end_sale_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        offer_id: &str,
        event: &str,
    ) -> Result<Option<i32>, KernelError> {
        let ended = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_offers SET active = false
            WHERE tenant = $1 AND id = $2 AND active
            RETURNING offer_version AS "offer_version!"
            "#,
            tenant,
            offer_id
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| failed("end offer sale", e))?;
        if let Some(version) = ended {
            record(
                conn,
                tenant,
                Kind::Offer,
                &[history_id(offer_id, version)],
                event,
            )
            .await?;
        }
        Ok(ended)
    }

    /// Whether this version is published with exactly this content; refuses other content under the same version.
    async fn is_published(
        conn: &mut PgConnection,
        offer: &OfferVersion,
    ) -> Result<bool, KernelError> {
        let Some(stored) = sqlx::query!(
            r#"
            SELECT model_lock_id AS "model_lock_id!", parameters AS "parameters!"
            FROM public.kernel_offers
            WHERE tenant = $1 AND id = $2 AND offer_version = $3
            "#,
            offer.tenant,
            offer.id,
            offer.offer_version
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| failed("read offer version", e))?
        else {
            return Ok(false);
        };
        let parameters: BTreeMap<String, Value> =
            serde_json::from_value(stored.parameters).unwrap_or_default();
        if stored.model_lock_id == offer.model_lock_id && parameters == offer.parameters {
            return Ok(true);
        }
        Err(KernelError::conflict(format!(
            "offer '{}@{}' is published with other terms; publish them as a new version",
            offer.id, offer.offer_version
        )))
    }

    /// Atom 4: Publish a stated version of an offer inside an active tenant connection. A version is published once: the same
    /// content again changes nothing and other content is refused. The newest active version is the one on sale.
    pub async fn publish_offer_in_conn(
        conn: &mut PgConnection,
        offer: &OfferVersion,
    ) -> Result<(), KernelError> {
        let params = serde_json::to_value(&offer.parameters).map_err(|e| {
            KernelError::internal(format!("serialize offer parameters failed: {e}"))
        })?;
        impersonal("offerId", &offer.id)?;
        impersonal_document("offer parameters", &params)?;
        if offer.id.contains('|') || offer.offer_version < 1 {
            return Err(KernelError::validation(
                "an offer has an ID without '|' and versions from 1 on",
            ));
        }
        if Self::is_published(conn, offer).await? {
            // Every purchase passes here with the offer of its own lines, so what exists is never locked.
            return Ok(());
        }
        Self::lock_offer_in_conn(&mut *conn, &offer.tenant, &offer.id).await?;
        if Self::is_published(conn, offer).await? {
            return Ok(());
        }
        let versions = Self::offer_versions_in_conn(&mut *conn, &offer.tenant, &offer.id).await?;
        if let Some(newest) = versions
            .last()
            .filter(|newest| newest.offer_version > offer.offer_version)
        {
            return Err(KernelError::conflict(format!(
                "offer '{}' already has version {}; a new version is a higher one",
                offer.id, newest.offer_version
            )));
        }
        if offer.active {
            Self::end_sale_in_conn(&mut *conn, &offer.tenant, &offer.id, "offer.superseded")
                .await?;
        }
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_offers (
                tenant, id, model_lock_id, offer_version, digest, parameters, active
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
            offer.tenant,
            offer.id,
            offer.model_lock_id,
            offer.offer_version,
            offer.digest,
            params,
            offer.active
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| failed("insert offer", e))?;
        record(
            conn,
            &offer.tenant,
            Kind::Offer,
            &[history_id(&offer.id, offer.offer_version)],
            "offer.published",
        )
        .await
    }

    /// Put the next version of an offer on sale in place of the one before. `expected` is the version the caller saw on
    /// sale; when another one is by now, nothing is published.
    pub async fn publish_next_offer_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        offer_id: &str,
        expected: Option<i32>,
        terms: OfferTerms<'_>,
    ) -> Result<OfferVersion, KernelError> {
        Self::lock_offer_in_conn(&mut *conn, tenant, offer_id).await?;
        let versions = Self::offer_versions_in_conn(&mut *conn, tenant, offer_id).await?;
        let on_sale = versions.iter().find(|offer| offer.active);
        if expected.is_some() && expected != on_sale.map(|offer| offer.offer_version) {
            return Err(KernelError::conflict(format!(
                "offer '{offer_id}' has changed; reload it first"
            )));
        }
        let version = versions.last().map_or(0, |last| last.offer_version) + 1;
        let offer = OfferVersion {
            tenant: tenant.to_string(),
            id: offer_id.to_string(),
            model_lock_id: terms.model_lock_id.to_string(),
            offer_version: version,
            digest: canonical_sha256(&(offer_id, terms.model_lock_id, version, &terms.parameters))
                .map_err(KernelError::internal)?,
            parameters: terms.parameters,
            active: true,
        };
        Self::publish_offer_in_conn(conn, &offer).await?;
        Ok(offer)
    }

    /// End the sale of an offer: no new quote starts from it. What was quoted or agreed before stays as it is until its own
    /// validity ends. The version that was on sale, or none when the offer was withdrawn before.
    pub async fn withdraw_offer_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        offer_id: &str,
        expected: Option<i32>,
    ) -> Result<Option<i32>, KernelError> {
        Self::lock_offer_in_conn(&mut *conn, tenant, offer_id).await?;
        let versions = Self::offer_versions_in_conn(&mut *conn, tenant, offer_id).await?;
        if versions.is_empty() {
            return Err(KernelError::not_found("Offer not found"));
        }
        let on_sale = versions.iter().find(|offer| offer.active);
        if let (Some(expected), Some(offer)) = (expected, on_sale)
            && offer.offer_version != expected
        {
            return Err(KernelError::conflict(format!(
                "offer '{offer_id}' has changed; reload it first"
            )));
        }
        Self::end_sale_in_conn(conn, tenant, offer_id, "offer.withdrawn").await
    }
}
