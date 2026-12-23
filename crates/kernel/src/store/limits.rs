//! Limits on purchases whose terms an owner keeps in a table of its own: what a customer lets a personal agent spend, and the
//! budget of a purchasing unit. Each is a mandate that counts per period. A purchase counts in the transaction that places
//! its order, and the end of that order gives it back once.
//!
//! The terms are written by `kernel_keep_limit` in the database, because more than one release writes the owners' tables.
use super::authority::Authority;
use super::{Kind, PgKernelStore, record};
use crate::principal::Mandate;
use crate::traits::KernelError;
use sqlx::PgConnection;

/// The action that counts a purchase within its limit.
const PLACE: &str = "place_order";
/// The action that counts a purchase above a ceiling, which the person who gave the limit approved.
const EXCEED: &str = "exceed_limit";
/// The action that gives back what a purchase counted.
const RETURN: &str = "return_order";

/// What the limits of personal agents and of purchasing units are named after.
const AGENT_LINK: &str = "agent-link:";
const COMPANY_UNIT: &str = "company-unit:";

/// The limit of the link between a customer and a personal agent.
pub fn agent_link_limit(link: &str) -> String {
    format!("{AGENT_LINK}{link}")
}

/// The limit of a purchasing unit of a company.
pub fn company_unit_limit(unit: &str) -> String {
    format!("{COMPANY_UNIT}{unit}")
}

/// The names such limits have, as patterns of `LIKE`.
pub(super) fn names() -> [String; 2] {
    [AGENT_LINK, COMPANY_UNIT].map(|owner| format!("{owner}%"))
}

/// Refuses the name of a limit to everybody but the owner of its terms.
pub(super) fn kept_by_no_owner(id: &str) -> Result<(), KernelError> {
    if [AGENT_LINK, COMPANY_UNIT]
        .iter()
        .any(|owner| id.starts_with(owner))
    {
        return Err(KernelError::conflict(format!(
            "'{id}' is the limit of a personal agent or of a purchasing unit; change it there"
        )));
    }
    Ok(())
}

/// A purchase as a limit counts it.
#[derive(Clone, Copy, Debug)]
pub struct CountedPurchase<'a> {
    pub order: &'a str,
    /// What names the purchase under this limit; it counts once.
    pub reference: &'a str,
    pub amount_minor: i64,
    pub unit: &'a str,
    /// Whether the person who may approve purchases above the limit's threshold approved this one.
    pub approved: bool,
}

impl PgKernelStore {
    /// A limit with what it has bound in its current period, if it stands in the kernel.
    ///
    /// With `lock` other purchases under it wait until the transaction ends. An order that ends does not: it may
    /// already hold stock, and a purchase holds its limits while it takes stock.
    pub async fn purchase_limit_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        limit: &str,
        lock: bool,
    ) -> Result<Option<Mandate>, KernelError> {
        if lock {
            sqlx::query!(
                "SELECT id FROM public.kernel_mandates WHERE tenant = $1 AND id = $2 FOR NO KEY UPDATE",
                tenant,
                limit
            )
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("lock limit failed: {e}")))?;
        }
        let mut found =
            Authority::read_all(conn, tenant, None, &[limit.to_string()], false).await?;
        Ok(found.levels.remove(limit).map(|level| level.mandate))
    }

    /// Counts a purchase against a limit, or refuses it. An amount of zero binds nothing, and the same purchase counts once.
    pub async fn count_purchase_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        limit: &str,
        purchase: CountedPurchase<'_>,
    ) -> Result<(), KernelError> {
        if purchase.amount_minor == 0 {
            return Ok(());
        }
        let terms = Self::purchase_limit_in_conn(conn, tenant, limit, true)
            .await?
            .filter(|terms| terms.active)
            .ok_or_else(|| KernelError::unauthorized(format!("the limit '{limit}' was revoked")))?;
        if Self::counted(conn, tenant, limit, &purchase).await? {
            return Ok(());
        }
        if !purchase.approved
            && let Some(above) = terms.exceeded_threshold(purchase.amount_minor)
        {
            return Err(KernelError::unauthorized(format!(
                "a purchase above {above} {} needs an approval",
                purchase.unit
            )));
        }
        let verb = match terms.cover(purchase.amount_minor, purchase.unit) {
            Ok(()) => PLACE,
            Err(_) if purchase.approved && terms.allowed_actions.contains(EXCEED) => EXCEED,
            Err(refused) => return Err(refused),
        };
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_mandate_spend (
                tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor
            )
            VALUES ($1, $2, $3, $3, $4, $5, 'order:' || $6::text, $7, $8)
            "#,
            tenant,
            id,
            limit,
            verb,
            purchase.reference,
            purchase.order,
            purchase.unit,
            purchase.amount_minor
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("count purchase failed: {e}")))?;
        record(conn, tenant, Kind::MandateSpend, &[id], "mandate.reserved").await
    }

    /// Whether the limit has this purchase already. Another amount under the same reference is a conflict.
    async fn counted(
        conn: &mut PgConnection,
        tenant: &str,
        limit: &str,
        purchase: &CountedPurchase<'_>,
    ) -> Result<bool, KernelError> {
        let earlier = sqlx::query!(
            r#"
            SELECT unit AS "unit!", amount_minor AS "amount_minor!" FROM public.kernel_mandate_spend
            WHERE tenant = $1 AND mandate_id = $2 AND reference = $3 AND returns_id IS NULL
            "#,
            tenant,
            limit,
            purchase.reference
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read counted purchase failed: {e}")))?;
        match earlier {
            None => Ok(false),
            Some(row)
                if (row.unit.as_str(), row.amount_minor)
                    == (purchase.unit, purchase.amount_minor) =>
            {
                Ok(true)
            }
            Some(_) => Err(KernelError::conflict(
                "this purchase already counted another amount",
            )),
        }
    }

    /// Gives back what an order counted, once: under its own name, and under the names in `taken`, each a limit and the
    /// reference of a purchase that counted before its order was known. Returns how many counts it gave back.
    pub async fn return_purchases_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        order: &str,
        taken: &[(String, String)],
    ) -> Result<usize, KernelError> {
        let (limits, references): (Vec<String>, Vec<String>) = taken.iter().cloned().unzip();
        let returned = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_mandate_spend (
                tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor, returns_id
            )
            SELECT s.tenant, gen_random_uuid()::text, s.mandate_id, s.acting_mandate_id, $5, s.reference, s.subject, s.unit,
                   -s.amount_minor, s.id
            FROM public.kernel_mandate_spend s
            WHERE s.tenant = $1 AND s.returns_id IS NULL AND s.verb = ANY($6) AND (
                s.subject = 'order:' || $2::text
                OR (s.mandate_id, s.reference) IN (SELECT * FROM unnest($3::text[], $4::text[]))
            )
            ON CONFLICT DO NOTHING
            RETURNING id
            "#,
            tenant,
            order,
            &limits,
            &references,
            RETURN,
            &[PLACE.to_string(), EXCEED.to_string()]
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("give back purchase failed: {e}")))?;
        record(
            conn,
            tenant,
            Kind::MandateSpend,
            &returned,
            "mandate.returned",
        )
        .await?;
        Ok(returned.len())
    }

    /// Whether a purchase counts against the limit, in whatever period, that no order gave back.
    pub async fn limit_is_used_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        limit: &str,
    ) -> Result<bool, KernelError> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM public.kernel_mandate_spend s
                WHERE s.tenant = $1 AND s.mandate_id = $2 AND s.returns_id IS NULL AND NOT EXISTS (
                    SELECT 1 FROM public.kernel_mandate_spend r WHERE r.tenant = s.tenant AND r.returns_id = s.id)
            ) AS "used!"
            "#,
            tenant,
            limit
        )
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read limit use failed: {e}")))
    }
}
