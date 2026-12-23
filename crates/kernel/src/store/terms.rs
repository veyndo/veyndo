//! Agreed terms in PostgreSQL: the terms and due dates written with an agreement, the terms an accepted amendment put in force, and which of them a period uses.
use super::PgKernelStore;
use super::history::record;
use super::metering::lock_meter;
use crate::binding::ModelLock;
use crate::replay::EntityKind as Kind;
use crate::terms::{
    AgreedTerms, AgreementTerms, StatedTerms, TermsChange, TermsInForce, TermsModel, period_begin,
};
use crate::traits::{KernelError, PortRuntimeKind, VersionedPortId};
use crate::valuation::bundled_rules;
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::BTreeMap;

fn decode(terms: Value) -> Result<AgreementTerms, KernelError> {
    serde_json::from_value(terms)
        .map_err(|e| KernelError::internal(format!("decode agreed terms failed: {e}")))
}

impl PgKernelStore {
    /// The terms and due moments of an agreement that is being committed from `quote_id`.
    pub(super) async fn terms_at_commit(
        conn: &mut PgConnection,
        tenant: &str,
        quote_id: &str,
        lock: &ModelLock,
        stated: StatedTerms,
    ) -> Result<(AgreementTerms, BTreeMap<String, i64>), KernelError> {
        let quoted = sqlx::query!(
            r#"
            SELECT q.valuation_output AS "valuation_output!", o.parameters AS "parameters!",
                   EXTRACT(EPOCH FROM public.economic_now())::bigint AS "now!"
            FROM public.kernel_quotes q
            JOIN public.kernel_offers o
              ON o.tenant = q.tenant AND o.id = q.offer_id AND o.offer_version = q.offer_version
            WHERE q.tenant = $1 AND q.id = $2
            "#,
            tenant,
            quote_id
        )
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("load quoted price failed: {e}")))?;
        let offer: BTreeMap<String, Value> =
            serde_json::from_value(quoted.parameters).unwrap_or_default();
        let terms = AgreementTerms::at_commit(lock, &offer, &quoted.valuation_output, stated)?;
        for key in terms.due.keys() {
            if !lock
                .definition
                .obligations
                .iter()
                .any(|node| node.node_key == *key)
            {
                return Err(KernelError::validation(format!(
                    "a due rule names the unknown obligation '{key}'"
                )));
            }
        }
        let due = terms
            .due
            .iter()
            .map(|(key, rule)| (key.clone(), rule.due_at(quoted.now)))
            .collect();
        Ok((terms, due))
    }

    /// Every version of an agreement's terms, the committed ones first. An agreement from before terms existed starts with its first amendment.
    pub async fn agreement_terms_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<TermsInForce>, KernelError> {
        let agreed = sqlx::query_scalar!(
            r#"
            SELECT terms AS "terms!" FROM public.kernel_agreements WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            agreement_id
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("read agreed terms failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("agreement '{agreement_id}' not found")))?;
        let mut versions = Vec::new();
        if agreed.as_object().is_some_and(|fields| !fields.is_empty()) {
            versions.push(TermsInForce {
                seq: 0,
                amendment_id: None,
                effective_from: None,
                terms: decode(agreed)?,
                from_micros: None,
            });
        }
        let amended = sqlx::query!(
            r#"
            SELECT t.terms_seq AS "seq!", t.amendment_id AS "amendment_id!", t.terms AS "terms!",
                   (EXTRACT(EPOCH FROM t.effective_from) * 1000000)::bigint AS "from_micros!"
            FROM public.kernel_agreement_terms t
            WHERE t.tenant = $1 AND t.agreement_id = $2
            ORDER BY t.terms_seq
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read amended terms failed: {e}")))?;
        for row in amended {
            let mut terms = decode(row.terms)?;
            // An agreed interval stays as long as there is a tariff. A release that did not know it left it out.
            if terms.billing.is_none() && terms.has_tariff() {
                terms.billing = versions.last().and_then(|before| before.terms.billing);
            }
            versions.push(TermsInForce::amended(
                row.seq,
                row.amendment_id,
                row.from_micros,
                terms,
            ));
        }
        Ok(versions)
    }

    /// Terms and due dates of an agreement for its readers.
    pub async fn agreed_terms_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<AgreedTerms, KernelError> {
        let terms = Self::agreement_terms_in_conn(&mut *conn, tenant, agreement_id).await?;
        let due_dates = sqlx::query!(
            r#"
            SELECT node_key AS "node_key!", EXTRACT(EPOCH FROM due_at)::bigint AS "due_at!"
            FROM public.kernel_obligations
            WHERE tenant = $1 AND agreement_id = $2 AND due_at IS NOT NULL
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read due dates failed: {e}")))?
        .into_iter()
        .map(|row| (row.node_key, row.due_at))
        .collect();
        Ok(AgreedTerms { terms, due_dates })
    }

    /// Terms and due dates of an agreement for its readers.
    pub async fn agreed_terms(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<AgreedTerms, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let agreed = Self::agreed_terms_in_conn(&mut tx, tenant, agreement_id).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit read terms failed: {e}")))?;
        Ok(agreed)
    }

    /// The terms a period is billed with: the latest that were in force when it began.
    ///
    /// A key that names no calendar period begins with its first reading. An agreement without terms of its own uses
    /// those of its first amendment for every period that is still open.
    pub(super) async fn period_terms(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
    ) -> Result<TermsInForce, KernelError> {
        let versions = Self::agreement_terms_in_conn(&mut *conn, tenant, agreement_id).await?;
        let begin = match period_begin(period_key) {
            Some(begin) => begin.saturating_mul(1_000_000),
            None => sqlx::query_scalar!(
                r#"
                SELECT (EXTRACT(EPOCH FROM COALESCE(MIN(recorded_at), GREATEST(public.economic_now(), (
                    SELECT MAX(effective_from) FROM public.kernel_agreement_terms WHERE tenant = $1 AND agreement_id = $2
                )))) * 1000000)::bigint AS "begin!"
                FROM public.kernel_meter_readings
                WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
                "#,
                tenant,
                agreement_id,
                period_key
            )
            .fetch_one(conn)
            .await
            .map_err(|e| KernelError::internal(format!("read period begin failed: {e}")))?,
        };
        let mut chosen: Option<TermsInForce> = None;
        for version in versions {
            let in_force = version.from_micros.is_none_or(|from| from <= begin);
            if chosen.is_none() || in_force {
                chosen = Some(version);
            }
        }
        chosen.ok_or_else(|| crate::terms::without_terms(agreement_id))
    }

    /// The rule new terms name: the one agreed before, one the host ships, or an active one of this shop.
    async fn agreed_rule(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        current: Option<&AgreementTerms>,
        stated: Option<&VersionedPortId>,
    ) -> Result<Option<VersionedPortId>, KernelError> {
        let Some(rule) = stated else {
            if let Some(terms) = current {
                return Ok(Some(terms.price_rule.clone()));
            }
            return Self::pinned_rule(conn, tenant, agreement_id).await;
        };
        let known = current.is_some_and(|terms| terms.price_rule == *rule)
            || bundled_rules().iter().any(|own| own.port_id() == rule)
            || Self::shop_rules(conn, tenant, &rule.digest)
                .await?
                .contains(rule);
        if known {
            Ok(Some(rule.clone()))
        } else {
            Err(KernelError::validation(format!(
                "price rule '{}@{}' with this digest is not available to the shop",
                rule.port_id, rule.version
            )))
        }
    }

    /// Active rules of the shop with a digest.
    async fn shop_rules(
        conn: &mut PgConnection,
        tenant: &str,
        digest: &str,
    ) -> Result<Vec<VersionedPortId>, KernelError> {
        Ok(sqlx::query!(
            r#"
            SELECT port_id AS "port_id!", version AS "version!", artifact_digest AS "digest!"
            FROM public.kernel_evaluator_registry
            WHERE tenant = $1 AND artifact_digest = $2 AND status = 'active' AND runtime_kind = 'wasm'
            "#,
            tenant,
            digest
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("lookup price rule failed: {e}")))?
        .into_iter()
        .map(|row| VersionedPortId {
            port_id: row.port_id,
            version: row.version,
            runtime_kind: PortRuntimeKind::WasmComponent,
            digest: row.digest,
        })
        .collect())
    }

    /// The rule an agreement without terms was quoted with, if its pinned digest still names one.
    async fn pinned_rule(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Option<VersionedPortId>, KernelError> {
        let pinned = Self::get_agreement_in_conn(&mut *conn, tenant, agreement_id)
            .await?
            .pinned_provider_digests;
        for (port_id, digest) in pinned {
            let native = bundled_rules()
                .iter()
                .map(|rule| rule.port_id().clone())
                .find(|rule| rule.port_id == port_id && rule.digest == digest);
            let own = Self::shop_rules(&mut *conn, tenant, &digest)
                .await?
                .into_iter()
                .find(|rule| rule.port_id == port_id);
            if let Some(rule) = native.or(own) {
                return Ok(Some(rule));
            }
        }
        Ok(None)
    }

    /// Check new terms for an agreement without storing them, so a proposal is refused before anyone accepts it.
    pub async fn check_terms_change_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        change: &TermsChange,
    ) -> Result<AgreementTerms, KernelError> {
        let agreement = Self::get_agreement_in_conn(&mut *conn, tenant, agreement_id).await?;
        let lock =
            Self::get_model_lock_in_conn(&mut *conn, tenant, &agreement.model_lock_id).await?;
        let versions = Self::agreement_terms_in_conn(&mut *conn, tenant, agreement_id).await?;
        let current = versions.last().map(|version| &version.terms);
        let rule = Self::agreed_rule(
            conn,
            tenant,
            agreement_id,
            current,
            change.price_rule.as_ref(),
        )
        .await?;
        let model = TermsModel {
            id: lock.model_id,
            version: lock.version,
            digest: agreement.model_lock_digest,
        };
        AgreementTerms::changed(current, model, rule, change)
    }

    /// Put the new terms of an accepted amendment in force. Call it after the acceptance, in the same transaction.
    ///
    /// They count for periods that begin from now on. Calling it again for the same amendment with the same terms
    /// changes nothing. The caller decides who may accept.
    pub async fn amend_terms_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        amendment_id: &str,
        change: &TermsChange,
    ) -> Result<TermsInForce, KernelError> {
        // A period closes under the same lock, so it sees the terms before or after this change.
        lock_meter(&mut *conn, tenant, agreement_id).await?;
        let amendment = sqlx::query!(
            r#"
            SELECT agreement_id AS "agreement_id!", state AS "state!"
            FROM public.kernel_amendments WHERE tenant = $1 AND id = $2
            FOR UPDATE
            "#,
            tenant,
            amendment_id
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock amendment failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("amendment '{amendment_id}' not found")))?;
        if amendment.agreement_id != agreement_id {
            return Err(KernelError::validation(format!(
                "amendment '{amendment_id}' belongs to another agreement"
            )));
        }
        if amendment.state != "accepted" {
            return Err(KernelError::conflict(format!(
                "amendment '{amendment_id}' is not accepted; its terms are not agreed"
            )));
        }
        let stored = sqlx::query!(
            r#"
            SELECT terms_seq AS "seq!", terms AS "terms!",
                   (EXTRACT(EPOCH FROM effective_from) * 1000000)::bigint AS "from_micros!"
            FROM public.kernel_agreement_terms WHERE tenant = $1 AND amendment_id = $2
            "#,
            tenant,
            amendment_id
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("read amended terms failed: {e}")))?;
        if let Some(stored) = stored {
            // Applying the same change to the terms it produced gives them again.
            let before = decode(stored.terms)?;
            let rule = change
                .price_rule
                .clone()
                .unwrap_or_else(|| before.price_rule.clone());
            let again =
                AgreementTerms::changed(Some(&before), before.model.clone(), Some(rule), change);
            if again.as_ref() != Ok(&before) {
                return Err(KernelError::conflict(format!(
                    "amendment '{amendment_id}' already fixed other terms"
                )));
            }
            return Ok(TermsInForce::amended(
                stored.seq,
                amendment_id.to_string(),
                stored.from_micros,
                before,
            ));
        }
        let terms =
            Self::check_terms_change_in_conn(&mut *conn, tenant, agreement_id, change).await?;
        let json = serde_json::to_value(&terms)
            .map_err(|e| KernelError::internal(format!("serialize terms failed: {e}")))?;
        let row = sqlx::query!(
            r#"
            INSERT INTO public.kernel_agreement_terms (tenant, agreement_id, terms_seq, amendment_id, terms, effective_from)
            SELECT $1, $2, COALESCE(MAX(terms_seq), 0) + 1, $3, $4,
                   GREATEST(public.economic_now() + (clock_timestamp() - now()), MAX(effective_from) + interval '1 microsecond')
            FROM public.kernel_agreement_terms WHERE tenant = $1 AND agreement_id = $2
            RETURNING terms_seq AS "seq!", (EXTRACT(EPOCH FROM effective_from) * 1000000)::bigint AS "from_micros!"
            "#,
            tenant,
            agreement_id,
            amendment_id,
            json
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("store amended terms failed: {e}")))?;
        record(
            &mut *conn,
            tenant,
            Kind::Agreement,
            &[agreement_id.to_string()],
            "agreement.terms_amended",
        )
        .await?;
        // Rounded up, so that the first planned period does not begin before the new terms do.
        let from = -(-row.from_micros).div_euclid(1_000_000);
        Self::plan_amended_period(conn, tenant, agreement_id, &terms, from).await?;
        Ok(TermsInForce::amended(
            row.seq,
            amendment_id.to_string(),
            row.from_micros,
            terms,
        ))
    }
}
