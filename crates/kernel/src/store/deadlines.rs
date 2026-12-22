//! What time makes due: the next billing period of every agreement that states an interval, and the obligations whose due moment has passed.
use super::PgKernelStore;
use super::history::{SHOP_WORKER, record_by};
use crate::billing::BillingPeriod;
use crate::replay::EntityKind as Kind;
use crate::terms::{AgreementTerms, period_begin};
use crate::traits::KernelError;
use sqlx::PgConnection;

/// The longest pause after a period could not be closed: six hours.
const MAX_PAUSE_SECS: i64 = 6 * 3_600;
/// What is kept of the reason a period could not be closed.
const REASON_CHARS: usize = 500;

/// A billing period that is over and still open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuePeriod {
    pub agreement_id: String,
    /// The calendar key; an agreement with several subscriptions has one such period for each.
    pub period_key: String,
    pub attempts: i32,
}

fn failed(what: &'static str) -> impl Fn(sqlx::Error) -> KernelError {
    move |e| KernelError::internal(format!("{what} failed: {e}"))
}

/// Plan the period an agreement is billed for next, unless it has a plan already.
async fn plan(
    conn: &mut PgConnection,
    tenant: &str,
    agreement_id: &str,
    period: &BillingPeriod,
    close_at: i64,
) -> Result<(), KernelError> {
    sqlx::query!(
        r#"
        INSERT INTO public.kernel_billing_schedule (tenant, agreement_id, period_key, close_at, available_at)
        VALUES ($1, $2, $3, to_timestamp(($4::bigint)::double precision), to_timestamp(($4::bigint)::double precision))
        ON CONFLICT (tenant, agreement_id) DO NOTHING
        "#,
        tenant,
        agreement_id,
        period.key,
        close_at
    )
    .execute(conn)
    .await
    .map_err(failed("plan billing period"))?;
    Ok(())
}

impl PgKernelStore {
    /// Plan the first period of a new agreement: the one its commit lies in.
    pub(super) async fn plan_first_period(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        terms: &AgreementTerms,
    ) -> Result<(), KernelError> {
        let Some(billing) = terms.billing else {
            return Ok(());
        };
        let now = sqlx::query_scalar!(r#"SELECT EXTRACT(EPOCH FROM now())::bigint AS "now!""#)
            .fetch_one(&mut *conn)
            .await
            .map_err(failed("read server time"))?;
        let period = billing.interval.period_at(now);
        plan(
            conn,
            tenant,
            agreement_id,
            &period,
            billing.close_at(&period),
        )
        .await
    }

    /// Plan the first whole period after an amendment that gave an agreement its interval. One that is billed already
    /// keeps its plan: the running period follows the terms it began with.
    pub(super) async fn plan_amended_period(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        terms: &AgreementTerms,
        effective_from: i64,
    ) -> Result<(), KernelError> {
        let Some(billing) = terms.billing else {
            return Ok(());
        };
        let period = billing.interval.first_from(effective_from);
        plan(
            conn,
            tenant,
            agreement_id,
            &period,
            billing.close_at(&period),
        )
        .await
    }

    /// The first shop after `after` in name order with a period to close now, so that shops take turns.
    pub async fn shop_with_due_period_in_conn(
        conn: &mut PgConnection,
        after: &str,
    ) -> Result<Option<String>, KernelError> {
        sqlx::query_scalar!(
            r#"SELECT min(tenant) AS "tenant?" FROM public.kernel_billing_schedule WHERE available_at <= now() AND tenant > $1"#,
            after
        )
        .fetch_one(conn)
        .await
        .map_err(failed("find due billing periods"))
    }

    /// Take the period of a shop that has waited longest. It stays taken until the transaction ends; another worker
    /// gets the next one.
    pub async fn take_due_period_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
    ) -> Result<Option<DuePeriod>, KernelError> {
        sqlx::query_as!(
            DuePeriod,
            r#"
            SELECT agreement_id AS "agreement_id!", period_key AS "period_key!", attempts AS "attempts!"
            FROM public.kernel_billing_schedule
            WHERE tenant = $1 AND available_at <= now()
            ORDER BY available_at, agreement_id LIMIT 1
            FOR UPDATE SKIP LOCKED
            "#,
            tenant
        )
        .fetch_optional(conn)
        .await
        .map_err(failed("take due billing period"))
    }

    /// Whether an agreement still owes a period. It does until the obligations its usage is billed under are settled or
    /// cancelled; the period in which that happens is the last one.
    pub async fn owes_period_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
    ) -> Result<bool, KernelError> {
        let row = sqlx::query!(
            r#"
            WITH nodes AS (
                SELECT o.id, o.state, COALESCE(jsonb_typeof(o.payload->'tariff'), 'null') <> 'null' AS metered
                FROM public.kernel_obligations o WHERE o.tenant = $1 AND o.agreement_id = $2
            ), billed AS (
                SELECT id, state FROM nodes WHERE metered OR NOT EXISTS (SELECT 1 FROM nodes n WHERE n.metered)
            )
            SELECT EXISTS (SELECT 1 FROM billed WHERE state IN ('pending', 'ready'))
                   OR NOT EXISTS (SELECT 1 FROM billed) AS "open!",
                   (SELECT EXTRACT(EPOCH FROM max(e.recorded_at))::bigint FROM public.kernel_state_events e
                    WHERE e.tenant = $1 AND e.agreement_id = $2 AND e.entity_kind = 'obligation'
                      AND e.event_type IN ('obligation.satisfied', 'obligation.cancelled')
                      AND e.entity_id IN (SELECT id FROM billed)) AS "ended_at?",
                   EXISTS (SELECT 1 FROM public.kernel_meter_readings m
                           WHERE m.tenant = $1 AND m.agreement_id = $2 AND NOT m.period_closed
                             AND (m.period_key = $3 OR right(m.period_key, length($3) + 1) = ':' || $3)) AS "used!"
            "#,
            tenant,
            agreement_id,
            period_key
        )
        .fetch_one(conn)
        .await
        .map_err(failed("read billed obligations"))?;
        let begun = || {
            period_begin(period_key)
                .zip(row.ended_at)
                .is_some_and(|(begin, ended)| begin <= ended)
        };
        Ok(row.open || row.used || begun())
    }

    /// The subscriptions an agreement ever measured usage for, as its period keys name them. The empty name stands for
    /// the agreement's own meter.
    pub async fn metered_subjects_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<String>, KernelError> {
        sqlx::query_scalar!(
            r#"
            SELECT DISTINCT COALESCE(substring(period_key FROM '^(.*):[^:]*$'), '') AS "subject!"
            FROM public.kernel_meter_readings WHERE tenant = $1 AND agreement_id = $2 ORDER BY 1
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(failed("read metered subscriptions"))
    }

    /// Plan the period after one that is closed or no longer owed. An agreement that bills nothing further loses its plan.
    pub async fn plan_next_period_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        due: &DuePeriod,
        still_owed: bool,
    ) -> Result<(), KernelError> {
        let mut next = None;
        if still_owed && let Some(begin) = period_begin(&due.period_key) {
            let versions =
                Self::agreement_terms_in_conn(&mut *conn, tenant, &due.agreement_id).await?;
            // The interval never changes, so any version that states one names the length of the period just closed.
            if let Some(interval) = versions
                .iter()
                .find_map(|version| version.terms.billing)
                .map(|billing| billing.interval)
            {
                let period = interval.period_at(interval.period_at(begin).end);
                let terms =
                    Self::period_terms(&mut *conn, tenant, &due.agreement_id, &period.key).await?;
                next = (terms.terms.billing).map(|billing| (billing.close_at(&period), period));
            }
        }
        let Some((close_at, period)) = next else {
            sqlx::query!(
                "DELETE FROM public.kernel_billing_schedule WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3",
                tenant,
                due.agreement_id,
                due.period_key
            )
            .execute(conn)
            .await
            .map_err(failed("end billing plan"))?;
            return Ok(());
        };
        sqlx::query!(
            r#"
            UPDATE public.kernel_billing_schedule
            SET period_key = $4, close_at = to_timestamp(($5::bigint)::double precision),
                available_at = to_timestamp(($5::bigint)::double precision), attempts = 0, last_error = NULL
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
            "#,
            tenant,
            due.agreement_id,
            due.period_key,
            period.key,
            close_at
        )
        .execute(conn)
        .await
        .map_err(failed("plan next billing period"))?;
        Ok(())
    }

    /// Note why a period could not be closed and try it again later: after 30 seconds, then twice as long each time.
    pub async fn postpone_period_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        due: &DuePeriod,
        reason: &str,
    ) -> Result<(), KernelError> {
        let doublings = u32::try_from(due.attempts.clamp(0, 20)).unwrap_or_default();
        let pause = (30_i64 << doublings).min(MAX_PAUSE_SECS);
        let reason: String = reason.chars().take(REASON_CHARS).collect();
        sqlx::query!(
            r#"
            UPDATE public.kernel_billing_schedule
            SET attempts = attempts + 1, last_error = $4,
                available_at = now() + make_interval(secs => ($5::bigint)::double precision)
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3 AND attempts = $6
            "#,
            tenant,
            due.agreement_id,
            due.period_key,
            reason,
            pause,
            due.attempts
        )
        .execute(conn)
        .await
        .map_err(failed("postpone billing period"))?;
        Ok(())
    }

    /// Atom 5: Mark obligations overdue, once each. Only one whose turn it is and whose due moment has passed is marked.
    ///
    /// Agreements another transaction works on are left for the next call, so nobody waits for them here.
    pub async fn mark_overdue_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        obligation_ids: &[String],
    ) -> Result<Vec<String>, KernelError> {
        let free = sqlx::query_scalar!(
            r#"
            SELECT a.id AS "id!" FROM public.kernel_agreements a
            WHERE a.tenant = $1 AND a.id IN (
                SELECT o.agreement_id FROM public.kernel_obligations o WHERE o.tenant = $1 AND o.id = ANY($2)
            )
            ORDER BY a.id FOR UPDATE SKIP LOCKED
            "#,
            tenant,
            obligation_ids
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(failed("lock agreements of late obligations"))?;
        let marked = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_obligations o
            SET overdue_at = now(), revision = o.revision + 1
            WHERE o.tenant = $1 AND o.id = ANY($2) AND o.agreement_id = ANY($3)
              AND o.state = 'ready' AND o.overdue_at IS NULL AND o.due_at <= now()
            RETURNING o.id AS "id!"
            "#,
            tenant,
            obligation_ids,
            &free
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(failed("mark late obligations"))?;
        record_by(
            conn,
            tenant,
            Kind::Obligation,
            &marked,
            "obligation.overdue",
            Some(SHOP_WORKER),
        )
        .await?;
        Ok(marked)
    }
}
