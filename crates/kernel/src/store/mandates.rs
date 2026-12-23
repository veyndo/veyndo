//! The administration of mandates: saving their terms without widening what the person who saves them may do, how each one stands now, and what it has bound.
use super::authority::{APPROVE, Authority, undecided};
use super::history::record;
use super::{MandateScopeDoc, PgKernelStore, limits};
use crate::principal::{BUDGET_PERIODS, Mandate, Principal};
use crate::references::impersonal;
use crate::replay::EntityKind as Kind;
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::BTreeSet;

/// Mandates that let their holder approve, read at once for the names of possible approvers.
const APPROVING: i64 = 200;

/// Under which conditions the terms of a mandate are saved.
#[derive(Clone, Copy, Debug, Default)]
pub struct MandateSaving<'a> {
    /// The person who saves. The terms never let this person do more than before, neither under the mandate itself nor
    /// under one that rests on it.
    pub by: Option<&'a str>,
    /// The revision the person read, 0 for a new mandate. Another one stands in the store when somebody else saved.
    pub revision: Option<i64>,
    /// The holder, added when the shop does not know this principal yet.
    pub holder: Option<&'a Principal>,
}

/// A mandate as the people who administer mandates see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MandateStanding {
    #[serde(flatten)]
    pub mandate: Mandate,
    /// Why it permits nothing now: `revoked`, `expired`, `holder` when its holder is inactive, or `origin` when a mandate
    /// it rests on permits nothing. None while it stands.
    pub ended: Option<String>,
    /// What it may still bind after its own sum and those of its origins; none without a limit.
    pub left_minor: Option<i64>,
    /// The amount above which another person approves, the lowest of the mandate and its origins.
    pub approval_above_minor: Option<i64>,
    /// The principals who may approve an action just above that amount now.
    pub approvers: Vec<String>,
    /// Whether the reader holds it or a mandate that rests on it, and so may not widen it.
    pub own: bool,
}

/// One action that counted against a mandate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MandateUse {
    pub id: String,
    pub verb: String,
    pub subject: String,
    pub unit: String,
    pub amount_minor: i64,
    pub recorded_at_epoch_secs: i64,
    /// The mandate the action ran under, when it is another one that rests on this mandate.
    pub under_mandate_id: Option<String>,
    /// Who approved the action, when it needed that.
    pub approver_principal_id: Option<String>,
}

/// Admits the terms of a mandate and returns its origin and unit without blanks.
fn admit(mandate: &Mandate) -> Result<(Option<String>, Option<String>), KernelError> {
    limits::kept_by_no_owner(&mandate.id)?;
    impersonal("mandateId", &mandate.id)?;
    impersonal("role", &mandate.role)?;
    mandate
        .allowed_actions
        .iter()
        .try_for_each(|action| impersonal("allowedActions", action))?;
    let filled = |value: &Option<String>| value.clone().filter(|v| !v.trim().is_empty());
    let (delegated_from, budget_unit) = (
        filled(&mandate.delegated_from),
        filled(&mandate.budget_unit),
    );
    let limited = mandate
        .budget_ceiling_minor
        .or(mandate.action_ceiling_minor);
    if limited.is_some() && budget_unit.is_none() {
        return Err(KernelError::validation(
            "a budget ceiling needs the unit it counts (budgetUnit)",
        ));
    }
    if let Some(period) = &mandate.budget_period
        && !BUDGET_PERIODS.contains(&period.as_str())
    {
        return Err(KernelError::validation(format!(
            "a budget counts per {}, not per '{period}'",
            BUDGET_PERIODS.join(", ")
        )));
    }
    Ok((delegated_from, budget_unit))
}

/// Refuses terms that let `person` do more: under this mandate, or under one of theirs that rests on it.
fn check_editor(authority: &Authority, person: &str, next: &Mandate) -> Result<(), KernelError> {
    let refused = |term: &str| {
        KernelError::unauthorized(format!(
            "nobody widens their own mandate: '{}' would permit '{person}' more ({term}); another person has to save it",
            next.id
        ))
    };
    let Some(level) = authority.levels.get(&next.id) else {
        // A new mandate, or the missing origin of an existing one.
        let missed = authority
            .levels
            .values()
            .any(|level| level.mandate.delegated_from.as_deref() == Some(next.id.as_str()));
        return if next.principal_id == person || missed {
            Err(refused("a new mandate"))
        } else {
            Ok(())
        };
    };
    if !authority.concerns(person, &next.id) {
        return Ok(());
    }
    match level.mandate.widened_by(next) {
        Some(term) => Err(refused(term)),
        None => Ok(()),
    }
}

impl Authority {
    /// Whether a principal holds the mandate, or one that rests on it.
    fn concerns(&self, principal_id: &str, mandate_id: &str) -> bool {
        self.held_by(principal_id).any(|held| {
            let mut seen = BTreeSet::new();
            let mut next = Some(held);
            while let Some(id) = next.filter(|id| seen.insert(*id)) {
                if id == mandate_id {
                    return true;
                }
                next = self
                    .levels
                    .get(id)
                    .and_then(|level| level.mandate.delegated_from.as_deref());
            }
            false
        })
    }

    /// The mandate and the origins that exist, from the mandate up.
    fn line(&self, mandate_id: &str) -> Vec<&Mandate> {
        let mut line: Vec<&Mandate> = Vec::new();
        let mut next = Some(mandate_id);
        while let Some(level) = next.and_then(|id| self.levels.get(id)) {
            if line.iter().any(|known| known.id == level.mandate.id) {
                break;
            }
            line.push(&level.mandate);
            next = level.mandate.delegated_from.as_deref();
        }
        line
    }

    fn standing(&self, mandate_id: &str, reader: &str, approving: &Self) -> MandateStanding {
        let level = &self.levels[mandate_id];
        let mandate = level.mandate.clone();
        let line = self.line(mandate_id);
        let expired = mandate
            .expires_at_epoch_secs
            .is_some_and(|at| self.now >= at);
        let ended = if !mandate.active {
            Some("revoked")
        } else if expired {
            Some("expired")
        } else if !level.holder.active {
            Some("holder")
        } else if self.effective(mandate_id).active {
            None
        } else {
            Some("origin")
        };
        let limited: Vec<(&str, i64)> = line
            .iter()
            .filter_map(|m| {
                let left = m.budget_ceiling_minor?.saturating_sub(m.spent_minor);
                Some((m.budget_unit.as_deref().unwrap_or_default(), left.max(0)))
            })
            .collect();
        // Limits in two units cover no action, because it has only one.
        let one_unit = limited.windows(2).all(|pair| pair[0].0 == pair[1].0);
        let left_minor = limited
            .iter()
            .map(|(_, left)| if one_unit { *left } else { 0 })
            .min();
        let approval_above_minor = line.iter().filter_map(|m| m.approval_threshold_minor).min();
        MandateStanding {
            own: self.concerns(reader, mandate_id),
            approvers: approval_above_minor
                .filter(|_| ended.is_none())
                .map_or_else(Vec::new, |above| {
                    let chain: Vec<_> =
                        line.iter().filter_map(|m| self.levels.get(&m.id)).collect();
                    approving.approvers(&undecided(&chain, above.saturating_add(1)))
                }),
            ended: ended.map(Into::into),
            left_minor,
            approval_above_minor,
            mandate,
        }
    }

    /// The holders here who may approve an action whose own side is `parties`.
    fn approvers(&self, parties: &BTreeSet<String>) -> Vec<String> {
        let names: BTreeSet<&str> = self
            .levels
            .values()
            .filter(|level| !parties.contains(&level.holder.id))
            .filter(|level| {
                self.chain(&level.mandate.id, APPROVE)
                    .is_ok_and(|chain| !chain.iter().any(|on| parties.contains(&on.holder.id)))
            })
            .map(|level| level.holder.id.as_str())
            .collect();
        names.into_iter().map(Into::into).collect()
    }
}

impl PgKernelStore {
    /// Atom 1: Save the terms of a Mandate as the shop's setup does, whatever stands.
    pub async fn upsert_mandate(&self, mandate: &Mandate) -> Result<(), KernelError> {
        self.save_mandate(mandate, MandateSaving::default())
            .await
            .map(|_| ())
    }

    /// Atom 1: Save the terms of a Mandate: scope, origin, threshold, ceiling and expiry. Returns its new revision.
    ///
    /// What the mandate has bound follows from its reservations alone: `mandate.spent_minor` is ignored, a new mandate
    /// starts at zero and saving keeps the sum. The mandate stays with the principal it was given to.
    pub async fn save_mandate(
        &self,
        mandate: &Mandate,
        saving: MandateSaving<'_>,
    ) -> Result<i64, KernelError> {
        let (delegated_from, budget_unit) = admit(mandate)?;
        let mut tx = self.begin_tenant_tx(&mandate.tenant).await?;
        // Locked before the sum is read below, so a reservation that runs now is either complete or waits.
        let named: Vec<String> = std::iter::once(mandate.id.clone())
            .chain(delegated_from.clone())
            .collect();
        let authority =
            Authority::read_all(&mut tx, &mandate.tenant, saving.by, &named, true).await?;
        let standing = authority
            .levels
            .get(&mandate.id)
            .map(|level| &level.mandate);
        if saving
            .revision
            .is_some_and(|read| read != standing.map_or(0, |before| before.revision))
        {
            return Err(KernelError::conflict(format!(
                "mandate '{}' changed meanwhile; read it again",
                mandate.id
            )));
        }
        if let Some(person) = saving.by {
            let next = Mandate {
                delegated_from: delegated_from.clone(),
                budget_unit: budget_unit.clone(),
                ..mandate.clone()
            };
            check_editor(&authority, person, &next)?;
        }
        if let Some(origin) = delegated_from
            .as_deref()
            .filter(|_| saving.revision.is_some())
        {
            if !authority.levels.contains_key(origin) {
                return Err(KernelError::validation(format!(
                    "mandate '{origin}' does not exist, so nothing can rest on it"
                )));
            }
            if authority.line(origin).iter().any(|m| m.id == mandate.id) {
                return Err(KernelError::validation(format!(
                    "mandate '{origin}' rests on '{}' already",
                    mandate.id
                )));
            }
        }
        if let Some(holder) = saving.holder {
            Self::add_principal(&mut tx, holder).await?;
        }
        let scope_json = serde_json::to_value(MandateScopeDoc {
            allowed_actions: mandate.allowed_actions.clone(),
        })
        .map_err(|e| KernelError::internal(format!("serialize mandate scope failed: {e}")))?;
        let saved = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_mandates (
                tenant, id, principal_id, role, scope, delegated_from,
                approval_threshold_minor, budget_ceiling_minor, budget_unit,
                spent_minor, expires_at, active, revision, action_ceiling_minor, budget_period
            )
            VALUES (
                $1, $2, $3, $4, $5, $6,
                $7, $8, $9,
                0, CASE WHEN $10::bigint IS NULL THEN NULL ELSE to_timestamp(($10::bigint)::double precision) END,
                $11, $12, $13, $14
            )
            ON CONFLICT (tenant, id) DO UPDATE SET
                role = EXCLUDED.role,
                scope = EXCLUDED.scope,
                delegated_from = EXCLUDED.delegated_from,
                approval_threshold_minor = EXCLUDED.approval_threshold_minor,
                budget_ceiling_minor = EXCLUDED.budget_ceiling_minor,
                budget_unit = EXCLUDED.budget_unit,
                action_ceiling_minor = EXCLUDED.action_ceiling_minor,
                budget_period = EXCLUDED.budget_period,
                spent_minor = CASE
                    WHEN EXCLUDED.budget_period IS NOT NULL THEN 0
                    WHEN public.kernel_mandates.budget_period IS NULL
                         AND public.kernel_mandates.budget_unit IS NOT DISTINCT FROM EXCLUDED.budget_unit
                        THEN public.kernel_mandates.spent_minor
                    ELSE (SELECT COALESCE(SUM(s.amount_minor), 0)::bigint FROM public.kernel_mandate_spend s
                          WHERE s.tenant = $1 AND s.mandate_id = $2 AND s.unit = EXCLUDED.budget_unit)
                END,
                expires_at = EXCLUDED.expires_at,
                active = EXCLUDED.active,
                revision = public.kernel_mandates.revision + 1
            WHERE public.kernel_mandates.principal_id = EXCLUDED.principal_id
            RETURNING revision AS "revision!"
            "#,
            mandate.tenant,
            mandate.id,
            mandate.principal_id,
            mandate.role,
            scope_json,
            delegated_from,
            mandate.approval_threshold_minor,
            mandate.budget_ceiling_minor,
            budget_unit,
            mandate.expires_at_epoch_secs,
            mandate.active,
            mandate.revision.max(1),
            mandate.action_ceiling_minor,
            mandate.budget_period
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| {
            let unknown = e
                .as_database_error()
                .is_some_and(sqlx::error::DatabaseError::is_foreign_key_violation);
            if unknown {
                KernelError::validation(format!(
                    "principal '{}' does not exist; name them before you give them a mandate",
                    mandate.principal_id
                ))
            } else {
                KernelError::internal(format!("upsert mandate failed: {e}"))
            }
        })?
        .ok_or_else(|| {
            KernelError::conflict(format!(
                "mandate '{}' was given to another principal; revoke it and create a new one",
                mandate.id
            ))
        })?;
        record(
            &mut tx,
            &mandate.tenant,
            Kind::Mandate,
            std::slice::from_ref(&mandate.id),
            "mandate.saved",
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mandate failed: {e}")))?;
        Ok(saved)
    }

    /// Atom 1: Revoke a mandate cleanly mid-lifecycle.
    pub async fn revoke_mandate(&self, tenant: &str, mandate_id: &str) -> Result<(), KernelError> {
        limits::kept_by_no_owner(mandate_id)?;
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let updated = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_mandates
            SET active = false, revision = revision + 1
            WHERE tenant = $1 AND id = $2
            RETURNING revision AS "revision!"
            "#,
            tenant,
            mandate_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("revoke mandate failed: {e}")))?;
        if updated.is_none() {
            return Err(KernelError::unauthorized(format!(
                "mandate '{mandate_id}' not found"
            )));
        }
        record(
            &mut tx,
            tenant,
            Kind::Mandate,
            &[mandate_id.to_string()],
            "mandate.revoked",
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit revoke mandate failed: {e}")))?;
        Ok(())
    }

    /// The mandates of the shop in the order of their ids, each with how it stands for the reader now. The limits an
    /// owner keeps in a table of its own are administered there and are left out.
    pub async fn mandate_standings(
        &self,
        tenant: &str,
        reader: &str,
        after: &str,
        limit: i64,
    ) -> Result<Vec<MandateStanding>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let page = sqlx::query_scalar!(
            r#"SELECT id AS "id!" FROM public.kernel_mandates
               WHERE tenant = $1 AND id > $2 AND id NOT LIKE ALL ($4) ORDER BY id LIMIT $3"#,
            tenant,
            after,
            limit,
            &limits::names()
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list mandates failed: {e}")))?;
        let listed = Self::standings(&mut tx, tenant, reader, &page).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mandate list failed: {e}")))?;
        Ok(listed)
    }

    /// One mandate of the shop with how it stands for the reader now.
    pub async fn mandate_standing(
        &self,
        tenant: &str,
        reader: &str,
        mandate_id: &str,
    ) -> Result<Option<MandateStanding>, KernelError> {
        if limits::kept_by_no_owner(mandate_id).is_err() {
            return Ok(None);
        }
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let found = Self::standings(&mut tx, tenant, reader, &[mandate_id.to_string()]).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mandate read failed: {e}")))?;
        Ok(found.into_iter().next())
    }

    async fn standings(
        conn: &mut PgConnection,
        tenant: &str,
        reader: &str,
        ids: &[String],
    ) -> Result<Vec<MandateStanding>, KernelError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let approving = sqlx::query_scalar!(
            r#"
            SELECT id AS "id!" FROM public.kernel_mandates
            WHERE tenant = $1 AND active AND scope -> 'allowedActions' ?| ARRAY['*', $2::text]
            ORDER BY id LIMIT $3
            "#,
            tenant,
            APPROVE,
            APPROVING
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("list approving mandates failed: {e}")))?;
        let approving = Authority::read_all(conn, tenant, None, &approving, false).await?;
        let authority = Authority::read_all(conn, tenant, Some(reader), ids, false).await?;
        Ok(ids
            .iter()
            .filter(|id| authority.levels.contains_key(*id))
            .map(|id| authority.standing(id, reader, &approving))
            .collect())
    }

    /// What a mandate has bound, newest first; `before` is the entry the last page ended with.
    pub async fn mandate_uses(
        &self,
        tenant: &str,
        mandate_id: &str,
        before: Option<&str>,
        limit: i64,
    ) -> Result<Vec<MandateUse>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        if let Some(last) = before {
            let known = sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM public.kernel_mandate_spend
                   WHERE tenant = $1 AND mandate_id = $2 AND id = $3) AS "known!""#,
                tenant,
                mandate_id,
                last
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("find mandate use failed: {e}")))?;
            if !known {
                return Err(KernelError::validation(
                    "Unknown page: the cursor belongs to no use of this mandate",
                ));
            }
        }
        let uses = sqlx::query_as!(
            MandateUse,
            r#"
            SELECT s.id AS "id!", s.verb AS "verb!", s.subject AS "subject!", s.unit AS "unit!",
                   s.amount_minor AS "amount_minor!",
                   EXTRACT(EPOCH FROM s.recorded_at)::bigint AS "recorded_at_epoch_secs!",
                   NULLIF(s.acting_mandate_id, s.mandate_id) AS under_mandate_id,
                   a.approver_principal_id AS "approver_principal_id?"
            FROM public.kernel_mandate_spend s
            LEFT JOIN public.kernel_mandate_approvals a ON a.tenant = s.tenant AND a.id = s.approval_id
            WHERE s.tenant = $1 AND s.mandate_id = $2
              AND ($3::text IS NULL OR (s.recorded_at, s.id) < (
                  SELECT l.recorded_at, l.id FROM public.kernel_mandate_spend l
                  WHERE l.tenant = $1 AND l.mandate_id = $2 AND l.id = $3))
            ORDER BY s.recorded_at DESC, s.id DESC LIMIT $4
            "#,
            tenant,
            mandate_id,
            before,
            limit
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list mandate uses failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mandate uses failed: {e}")))?;
        Ok(uses)
    }
}
