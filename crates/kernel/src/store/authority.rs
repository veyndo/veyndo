//! Authority inside the transaction of an action: mandates locked up to their origin, the amounts they bind, and approvals another person grants for one action.
use super::history::record;
use super::{MandateScopeDoc, PgKernelStore};
use crate::principal::{
    APPROVAL_SECS_MAX, ApprovalRequest, BindingAction, Mandate, OpenApproval, Principal,
};
use crate::replay::EntityKind as Kind;
use crate::traits::KernelError;
use crate::verified_kernel;
use sqlx::{PgConnection, Postgres, Transaction};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// The verb that grants an approval.
pub(super) const APPROVE: &str = "approve_mandate_action";
/// How long a refused action waits for an approval.
const REQUEST_SECS: i64 = 14 * 24 * 3600;
/// Open requests shown at once.
const LISTED: i64 = 100;

/// A mandate and the principal who holds it.
pub(super) struct Level {
    pub(super) mandate: Mandate,
    pub(super) holder: Principal,
}

/// Mandates with every mandate they are delegated from, as this transaction reads them.
pub(super) struct Authority {
    pub(super) levels: BTreeMap<String, Level>,
    pub(super) now: i64,
}

impl Authority {
    /// Reads the mandates of a principal, one mandate, or both, each with its origins.
    ///
    /// With `lock` the rows stay locked until the transaction ends, always in the order of their ids, so two actions
    /// that share an origin wait for each other instead of for a cycle.
    async fn read(
        conn: &mut PgConnection,
        tenant: &str,
        principal_id: Option<&str>,
        mandate_id: Option<&str>,
        lock: bool,
    ) -> Result<Self, KernelError> {
        let mandate: Vec<String> = mandate_id.map(Into::into).into_iter().collect();
        Self::read_all(conn, tenant, principal_id, &mandate, lock).await
    }

    /// As [`Self::read`], for any number of mandates.
    pub(super) async fn read_all(
        conn: &mut PgConnection,
        tenant: &str,
        principal_id: Option<&str>,
        mandates: &[String],
        lock: bool,
    ) -> Result<Self, KernelError> {
        let failed = |e| KernelError::internal(format!("read mandates failed: {e}"));
        let ids = sqlx::query_scalar!(
            r#"
            WITH RECURSIVE chain(id, delegated_from) AS (
                SELECT m.id, m.delegated_from FROM public.kernel_mandates m
                WHERE m.tenant = $1 AND (m.principal_id = $2 OR m.id = ANY($3))
                UNION
                SELECT m.id, m.delegated_from FROM public.kernel_mandates m
                JOIN chain c ON m.tenant = $1 AND m.id = c.delegated_from
            )
            SELECT id AS "id!" FROM chain
            "#,
            tenant,
            principal_id,
            mandates
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(failed)?;
        if lock {
            sqlx::query!(
                "SELECT id FROM public.kernel_mandates WHERE tenant = $1 AND id = ANY($2) ORDER BY id FOR UPDATE",
                tenant,
                &ids
            )
            .fetch_all(&mut *conn)
            .await
            .map_err(failed)?;
        }
        // Read after the lock: only now the sums include what a concurrent action just bound.
        let rows = sqlx::query!(
            r#"
            SELECT m.id AS "id!", m.principal_id AS "principal_id!", m.role AS "role!", m.scope AS "scope!",
                   m.delegated_from, m.approval_threshold_minor, m.budget_ceiling_minor, m.budget_unit,
                   m.action_ceiling_minor, m.budget_period,
                   public.kernel_mandate_bound(m.tenant, m.id) AS "spent_minor!", EXTRACT(EPOCH FROM m.expires_at)::bigint AS expires_at_secs,
                   m.active AS "active!", m.revision AS "revision!",
                   p.party_ref AS "party_ref!", p.display_kind AS "display_kind!", p.active AS "holder_active!",
                   p.revision AS "holder_revision!", EXTRACT(EPOCH FROM clock_timestamp())::bigint AS "now_secs!"
            FROM public.kernel_mandates m
            JOIN public.kernel_principals p ON p.tenant = m.tenant AND p.id = m.principal_id
            WHERE m.tenant = $1 AND m.id = ANY($2)
            "#,
            tenant,
            &ids
        )
        .fetch_all(conn)
        .await
        .map_err(failed)?;
        let now = rows.first().map_or(0, |row| row.now_secs);
        let levels = rows
            .into_iter()
            .map(|row| {
                let scope: MandateScopeDoc = serde_json::from_value(row.scope).map_err(|e| {
                    KernelError::internal(format!("decode mandate scope failed: {e}"))
                })?;
                let mandate = Mandate {
                    tenant: tenant.to_string(),
                    id: row.id.clone(),
                    principal_id: row.principal_id.clone(),
                    role: row.role,
                    allowed_actions: scope.allowed_actions,
                    delegated_from: row.delegated_from,
                    approval_threshold_minor: row.approval_threshold_minor,
                    budget_ceiling_minor: row.budget_ceiling_minor,
                    budget_unit: row.budget_unit,
                    action_ceiling_minor: row.action_ceiling_minor,
                    budget_period: row.budget_period,
                    spent_minor: row.spent_minor,
                    expires_at_epoch_secs: row.expires_at_secs,
                    active: row.active,
                    revision: row.revision,
                };
                let holder = Principal {
                    tenant: tenant.to_string(),
                    id: row.principal_id,
                    party_ref: row.party_ref,
                    display_kind: row.display_kind,
                    active: row.holder_active,
                    revision: row.holder_revision,
                };
                Ok((row.id, Level { mandate, holder }))
            })
            .collect::<Result<_, KernelError>>()?;
        Ok(Self { levels, now })
    }

    /// The mandates a principal holds itself, by id.
    pub(super) fn held_by<'a>(&'a self, principal_id: &'a str) -> impl Iterator<Item = &'a str> {
        self.levels
            .iter()
            .filter(move |(_, level)| level.holder.id == principal_id)
            .map(|(id, _)| id.as_str())
    }

    /// The mandate and its origins, if every one of them permits the verb: a delegated mandate is never stronger than its origin.
    pub(super) fn chain(&self, mandate_id: &str, verb: &str) -> Result<Vec<&Level>, KernelError> {
        let mut chain: Vec<&Level> = Vec::new();
        let mut next = Some(mandate_id);
        while let Some(id) = next {
            if chain.iter().any(|level| level.mandate.id == id) {
                return Err(KernelError::unauthorized(format!(
                    "mandate '{mandate_id}' is delegated in a circle"
                )));
            }
            let level = self.levels.get(id).ok_or_else(|| {
                KernelError::unauthorized(format!(
                    "mandate '{mandate_id}' rests on mandate '{id}', which does not exist"
                ))
            })?;
            level
                .mandate
                .permit(&level.holder, verb, self.now)
                .map_err(|e| {
                    if chain.is_empty() {
                        e
                    } else {
                        KernelError::unauthorized(format!(
                            "mandate '{mandate_id}' rests on mandate '{id}': {}",
                            e.message
                        ))
                    }
                })?;
            chain.push(level);
            next = level.mandate.delegated_from.as_deref();
        }
        Ok(chain)
    }

    /// The mandate reduced to what its origins still give it.
    pub(super) fn effective(&self, mandate_id: &str) -> Mandate {
        let mut mandate = self.levels[mandate_id].mandate.clone();
        let everything = |actions: &BTreeSet<String>| actions.contains("*");
        let mut seen = BTreeSet::new();
        let mut next = Some(mandate_id);
        while let Some(id) = next {
            let Some(level) = self.levels.get(id).filter(|_| seen.insert(id)) else {
                mandate.active = false;
                break;
            };
            let expired = level
                .mandate
                .expires_at_epoch_secs
                .is_some_and(|at| self.now >= at);
            mandate.active &= level.mandate.active && level.holder.active && !expired;
            if everything(&mandate.allowed_actions) {
                mandate
                    .allowed_actions
                    .clone_from(&level.mandate.allowed_actions);
            } else if !everything(&level.mandate.allowed_actions) {
                mandate
                    .allowed_actions
                    .retain(|action| level.mandate.allowed_actions.contains(action));
            }
            next = level.mandate.delegated_from.as_deref();
        }
        mandate
    }

    /// The first mandate of the principal that permits the verb, or why none does.
    fn permitting(&self, principal_id: &str, verb: &str) -> Result<&Mandate, KernelError> {
        let mut refusal = KernelError::unauthorized(format!(
            "principal '{principal_id}' has no authorizing mandate for '{verb}'"
        ));
        for id in self.held_by(principal_id) {
            match self.chain(id, verb) {
                Ok(chain) => return Ok(&chain[0].mandate),
                Err(e) => refusal = e,
            }
        }
        Err(refusal)
    }
}

/// Who may not approve an action: its holder, and each origin whose own threshold the amount exceeds.
pub(super) fn undecided(chain: &[&Level], amount_minor: i64) -> BTreeSet<String> {
    chain
        .iter()
        .enumerate()
        .filter(|(depth, level)| {
            *depth == 0 || level.mandate.exceeded_threshold(amount_minor).is_some()
        })
        .map(|(_, level)| level.holder.id.clone())
        .collect()
}

/// The mandate under which a principal may approve an action whose own side is `parties`.
///
/// It is another person, and no mandate on the way to the approver's origin belongs to one of the `parties`.
async fn approving_mandate(
    conn: &mut PgConnection,
    tenant: &str,
    approver: &str,
    parties: &BTreeSet<String>,
) -> Result<String, KernelError> {
    if parties.contains(approver) {
        return Err(KernelError::unauthorized(
            "another person has to approve this action: its own holder cannot",
        ));
    }
    let authority = Authority::read(conn, tenant, Some(approver), None, false).await?;
    let mut refusal = KernelError::unauthorized("principal lacks mandate approval authority");
    for id in authority.held_by(approver) {
        if let Ok(chain) = authority.chain(id, APPROVE) {
            if !chain.iter().any(|level| parties.contains(&level.holder.id)) {
                return Ok(id.to_string());
            }
            refusal = KernelError::unauthorized(
                "another person has to approve this action: the approver's mandate is delegated by its holder",
            );
        }
    }
    Err(refusal)
}

/// Whether the person who granted an approval may still approve this action. Without that right nothing is granted.
async fn grant_stands(
    conn: &mut PgConnection,
    tenant: &str,
    approver: Option<&str>,
    parties: &BTreeSet<String>,
) -> Result<bool, KernelError> {
    let Some(approver) = approver else {
        return Ok(false);
    };
    match approving_mandate(conn, tenant, approver, parties).await {
        Ok(_) => Ok(true),
        Err(e) if e.code == "unauthorized" => Ok(false),
        Err(e) => Err(e),
    }
}

/// A stored request or approval, as far as a decision needs it.
struct StoredApproval {
    id: String,
    granted: bool,
    in_time: bool,
    unused: bool,
    approver: Option<String>,
}

impl StoredApproval {
    fn is_open(&self) -> bool {
        self.in_time && self.unused
    }
}

/// The most useful row for a digest: an open one before a used or expired one, a granted one before a request.
async fn stored_approval(
    conn: &mut PgConnection,
    tenant: &str,
    mandate_id: &str,
    digest: &str,
) -> Result<Option<StoredApproval>, KernelError> {
    sqlx::query_as!(
        StoredApproval,
        r#"
        SELECT id AS "id!", approved_at IS NOT NULL AS "granted!", expires_at > clock_timestamp() AS "in_time!",
               consumed_at IS NULL AS "unused!", approver_principal_id AS approver
        FROM public.kernel_mandate_approvals
        WHERE tenant = $1 AND mandate_id = $2 AND action_digest = $3
        ORDER BY (consumed_at IS NULL AND expires_at > clock_timestamp()) DESC, approved_at IS NOT NULL DESC,
                 requested_at DESC, id
        LIMIT 1
        "#,
        tenant,
        mandate_id,
        digest
    )
    .fetch_optional(conn)
    .await
    .map_err(|e| KernelError::internal(format!("read approval failed: {e}")))
}

/// What an action binds, before a mandate is chosen for it.
#[derive(Clone, Copy, Debug)]
pub struct Binding<'a> {
    /// The quote, stored proposal, effect or period by reference.
    pub subject: &'a str,
    pub amount_minor: i64,
    pub unit: &'a str,
    /// The idempotency key of the command.
    pub reference: &'a str,
    /// The digest a refusal named earlier, once another person approved it.
    pub approval_digest: Option<&'a str>,
}

/// The mandates that carry an action, from the acting one to its origin, and the approval it uses.
struct Grant {
    mandates: Vec<String>,
    approval: Option<String>,
}

/// One action of a principal in the transaction that carries it out.
///
/// The principal's mandates are locked before anything else, so amounts are checked against the final sums and two
/// actions never lock in opposite order. Without [`BoundAction::commit`] neither the action nor its amount remains.
pub struct BoundAction {
    store: PgKernelStore,
    tx: Transaction<'static, Postgres>,
    tenant: String,
    principal_id: String,
    verb: &'static str,
    authority: Authority,
}

impl BoundAction {
    /// The transaction the action writes in.
    pub fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// Whether the principal holds no mandate at all; only [`PgKernelStore::begin_shop_action`] lets such an action start.
    fn on_permission_alone(&self) -> bool {
        self.authority.held_by(&self.principal_id).next().is_none()
    }

    /// Whether every mandate the principal could use here limits amounts.
    pub fn is_limited(&self) -> bool {
        self.authority
            .held_by(&self.principal_id)
            .filter_map(|id| self.authority.chain(id, self.verb).ok())
            .all(|chain| {
                chain.iter().any(|level| {
                    level.mandate.budget_ceiling_minor.is_some()
                        || level.mandate.approval_threshold_minor.is_some()
                })
            })
    }

    /// Counts the amount against the mandate and every origin, and uses the approval if the amount needs one.
    ///
    /// The same command with the same key counts once. An amount of zero binds nothing, and neither does an action the
    /// shop's permission alone allows. When another person has to approve first, the whole action is undone, the
    /// request is stored, and the error names it.
    pub async fn reserve(mut self, binding: Binding<'_>) -> Result<Self, KernelError> {
        if binding.amount_minor < 0 {
            return Err(KernelError::validation("amount_minor must be non-negative"));
        }
        if binding.amount_minor == 0
            || self.on_permission_alone()
            || self.reserved_before(&binding).await?
        {
            return Ok(self);
        }
        let mut refusal: Option<KernelError> = None;
        let held: Vec<String> = self
            .authority
            .held_by(&self.principal_id)
            .map(Into::into)
            .collect();
        for mandate_id in held {
            match self.grant(&mandate_id, &binding).await {
                Ok(grant) => {
                    self.write(&grant, &binding).await?;
                    return Ok(self);
                }
                // A request another person can approve says more than any other refusal.
                Err(e) if refusal.as_ref().is_none_or(|r| r.approval.is_none()) => {
                    refusal = Some(e);
                }
                Err(_) => {}
            }
        }
        let refusal = refusal.unwrap_or_else(|| {
            KernelError::unauthorized(format!(
                "principal '{}' has no authorizing mandate for '{}'",
                self.principal_id, self.verb
            ))
        });
        let Some(request) = refusal.approval else {
            return Err(refusal);
        };
        let undone = |e| KernelError::internal(format!("roll back refused action failed: {e}"));
        self.tx.rollback().await.map_err(undone)?;
        let request = self.store.request_approval(&self.tenant, *request).await?;
        Err(KernelError::approval_required(refusal.message, request))
    }

    /// Whether this command already counted. The same key for another amount or subject is a conflict.
    async fn reserved_before(&mut self, binding: &Binding<'_>) -> Result<bool, KernelError> {
        let held: Vec<String> = self
            .authority
            .held_by(&self.principal_id)
            .map(Into::into)
            .collect();
        let earlier = sqlx::query!(
            r#"
            SELECT subject AS "subject!", unit AS "unit!", amount_minor AS "amount_minor!"
            FROM public.kernel_mandate_spend
            WHERE tenant = $1 AND mandate_id = ANY($2) AND acting_mandate_id = mandate_id AND verb = $3 AND reference = $4
            "#,
            self.tenant,
            &held,
            self.verb,
            binding.reference
        )
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(|e| KernelError::internal(format!("read reservation failed: {e}")))?;
        match earlier {
            None => Ok(false),
            Some(row)
                if row.subject == binding.subject
                    && row.unit == binding.unit
                    && row.amount_minor == binding.amount_minor =>
            {
                Ok(true)
            }
            Some(_) => Err(KernelError::conflict(
                "this idempotency key already bound another amount",
            )),
        }
    }

    /// Whether this mandate carries the action: every level permits and covers it, and an approval is at hand if one needs it.
    async fn grant(
        &mut self,
        mandate_id: &str,
        binding: &Binding<'_>,
    ) -> Result<Grant, KernelError> {
        let chain = self.authority.chain(mandate_id, self.verb)?;
        for level in &chain {
            level.mandate.cover(binding.amount_minor, binding.unit)?;
        }
        let mandates = chain.iter().map(|l| l.mandate.id.clone()).collect();
        let Some(threshold) = chain
            .iter()
            .filter_map(|level| level.mandate.exceeded_threshold(binding.amount_minor))
            .min()
        else {
            return Ok(Grant {
                mandates,
                approval: None,
            });
        };
        let parties = undecided(&chain, binding.amount_minor);
        let digest = BindingAction {
            tenant: &self.tenant,
            mandate_id,
            verb: self.verb,
            subject: binding.subject,
            amount_minor: binding.amount_minor,
            unit: binding.unit,
        }
        .digest()?;
        let stored = stored_approval(&mut self.tx, &self.tenant, mandate_id, &digest).await?;
        let mut used = false;
        if let Some(stored) = stored {
            let other_person = grant_stands(
                &mut self.tx,
                &self.tenant,
                stored.approver.as_deref(),
                &parties,
            )
            .await?;
            if verified_kernel::mandate_approval_admissible(
                other_person,
                binding.approval_digest == Some(digest.as_str()),
                stored.granted,
                stored.in_time,
                stored.unused,
            ) {
                return Ok(Grant {
                    mandates,
                    approval: Some(stored.id),
                });
            }
            used = !stored.unused;
        }
        Err(KernelError::approval_required(
            format!(
                "amount {} {} exceeds mandate approval threshold {threshold}; {}another person approves digest {digest} with approve_mandate_action, then the same action names it as approvalDigest",
                binding.amount_minor,
                binding.unit,
                if used {
                    "the earlier approval is used; "
                } else {
                    ""
                }
            ),
            ApprovalRequest {
                mandate_id: mandate_id.to_string(),
                holder_principal_id: self.principal_id.clone(),
                verb: self.verb.to_string(),
                subject: binding.subject.to_string(),
                amount_minor: binding.amount_minor,
                unit: binding.unit.to_string(),
                approval_digest: digest,
                state: "requested".into(),
                expires_at_epoch_secs: 0,
                approver_principal_id: None,
            },
        ))
    }

    /// Writes one row per mandate, adds them to the sums and marks the approval as used. A mandate with a period has no
    /// sum: it follows from the rows.
    async fn write(&mut self, grant: &Grant, binding: &Binding<'_>) -> Result<(), KernelError> {
        let ids: Vec<String> = grant
            .mandates
            .iter()
            .map(|_| uuid::Uuid::new_v4().to_string())
            .collect();
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_mandate_spend (
                tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor, approval_id
            )
            SELECT $1, row.id, row.mandate_id, $4, $5, $6, $7, $8, $9, $10
            FROM unnest($2::text[], $3::text[]) AS row(id, mandate_id)
            "#,
            self.tenant,
            &ids,
            &grant.mandates,
            grant.mandates[0],
            self.verb,
            binding.reference,
            binding.subject,
            binding.unit,
            binding.amount_minor,
            grant.approval
        )
        .execute(&mut *self.tx)
        .await
        .map_err(|e| {
            if e.as_database_error().is_some_and(|db| db.is_unique_violation()) {
                KernelError::conflict("this idempotency key already bound an amount")
            } else {
                KernelError::internal(format!("reserve amount failed: {e}"))
            }
        })?;
        sqlx::query!(
            r#"
            UPDATE public.kernel_mandates SET spent_minor = spent_minor + $4
            WHERE tenant = $1 AND id = ANY($2) AND budget_unit = $3 AND budget_period IS NULL
            "#,
            self.tenant,
            &grant.mandates,
            binding.unit,
            binding.amount_minor
        )
        .execute(&mut *self.tx)
        .await
        .map_err(|e| KernelError::internal(format!("add to mandate sum failed: {e}")))?;
        record(
            &mut self.tx,
            &self.tenant,
            Kind::MandateSpend,
            &ids,
            "mandate.reserved",
        )
        .await?;
        if let Some(approval) = &grant.approval {
            sqlx::query!(
                r#"
                UPDATE public.kernel_mandate_approvals SET consumed_at = clock_timestamp(), consumed_reference = $3
                WHERE tenant = $1 AND id = $2
                "#,
                self.tenant,
                approval,
                binding.reference
            )
            .execute(&mut *self.tx)
            .await
            .map_err(|e| KernelError::internal(format!("use approval failed: {e}")))?;
            record(
                &mut self.tx,
                &self.tenant,
                Kind::MandateApproval,
                std::slice::from_ref(approval),
                "approval.used",
            )
            .await?;
        }
        Ok(())
    }

    /// Makes the action and what it bound final.
    pub async fn commit(self) -> Result<(), KernelError> {
        self.tx
            .commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit {} failed: {e}", self.verb)))
    }
}

impl PgKernelStore {
    /// Opens the transaction of one action: locks the principal's mandates with their origins and checks that one permits the verb.
    ///
    /// Every action that binds money for a principal runs through [`BoundAction::reserve`] before it commits.
    pub async fn begin_action(
        &self,
        tenant: &str,
        principal_id: &str,
        verb: &'static str,
    ) -> Result<BoundAction, KernelError> {
        let action = self.open_action(tenant, principal_id, verb).await?;
        action.authority.permitting(principal_id, verb)?;
        Ok(action)
    }

    /// Opens the transaction of a shop operation that does what an EIS verb does, for a person the shop already permitted it.
    ///
    /// Whoever holds a mandate, also a revoked one, acts within it on every route. A person without any mandate acts on
    /// the shop's permission alone, and nothing is counted.
    pub async fn begin_shop_action(
        &self,
        tenant: &str,
        principal_id: &str,
        verb: &'static str,
    ) -> Result<BoundAction, KernelError> {
        let action = self.open_action(tenant, principal_id, verb).await?;
        if !action.on_permission_alone() {
            action.authority.permitting(principal_id, verb)?;
        }
        Ok(action)
    }

    async fn open_action(
        &self,
        tenant: &str,
        principal_id: &str,
        verb: &'static str,
    ) -> Result<BoundAction, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let authority = Authority::read(&mut tx, tenant, Some(principal_id), None, true).await?;
        Ok(BoundAction {
            store: self.clone(),
            tx,
            tenant: tenant.to_string(),
            principal_id: principal_id.to_string(),
            verb,
            authority,
        })
    }

    /// Checks that a principal may use a verb that binds no money. An amount needs [`Self::begin_action`].
    pub async fn authorize_mandate(
        &self,
        tenant: &str,
        principal_id: &str,
        verb: &str,
    ) -> Result<Mandate, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let authority = Authority::read(&mut tx, tenant, Some(principal_id), None, false).await?;
        let mandate = authority.permitting(principal_id, verb)?.clone();
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit auth tx failed: {e}")))?;
        Ok(mandate)
    }

    /// Stores what a refused action needs approved, once while the request is open.
    async fn request_approval(
        &self,
        tenant: &str,
        mut request: ApprovalRequest,
    ) -> Result<ApprovalRequest, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        // The mandate's row keeps two refusals of the same action from storing two requests.
        sqlx::query!(
            "SELECT id FROM public.kernel_mandates WHERE tenant = $1 AND id = $2 FOR UPDATE",
            tenant,
            request.mandate_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock mandate failed: {e}")))?;
        let open = stored_approval(
            &mut tx,
            tenant,
            &request.mandate_id,
            &request.approval_digest,
        )
        .await?
        .filter(StoredApproval::is_open);
        if let Some(open) = open {
            request = Self::open_request(&mut tx, tenant, &open.id).await?;
            let acting =
                Authority::read(&mut tx, tenant, None, Some(&request.mandate_id), false).await?;
            let parties = undecided(
                &acting.chain(&request.mandate_id, &request.verb)?,
                request.amount_minor,
            );
            if !grant_stands(&mut tx, tenant, open.approver.as_deref(), &parties).await? {
                request.await_approver();
            }
        } else {
            let id = uuid::Uuid::new_v4().to_string();
            request.expires_at_epoch_secs = sqlx::query_scalar!(
                r#"
                INSERT INTO public.kernel_mandate_approvals (
                    tenant, id, mandate_id, holder_principal_id, verb, subject, unit, amount_minor, action_digest,
                    expires_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, clock_timestamp() + make_interval(secs => $10::bigint::double precision))
                RETURNING EXTRACT(EPOCH FROM expires_at)::bigint AS "expires!"
                "#,
                tenant,
                id,
                request.mandate_id,
                request.holder_principal_id,
                request.verb,
                request.subject,
                request.unit,
                request.amount_minor,
                request.approval_digest,
                REQUEST_SECS
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("store approval request failed: {e}")))?;
            record(
                &mut tx,
                tenant,
                Kind::MandateApproval,
                &[id],
                "approval.requested",
            )
            .await?;
        }
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit approval request failed: {e}")))?;
        Ok(request)
    }

    /// The mandates of a principal as strong as their origins let them be: a mandate whose origin is missing, revoked or
    /// expired is inactive here, and it permits only what every origin permits.
    pub async fn effective_mandates(
        &self,
        tenant: &str,
        principal_id: &str,
    ) -> Result<Vec<Mandate>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let authority = Authority::read(&mut tx, tenant, Some(principal_id), None, false).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mandates tx failed: {e}")))?;
        Ok(authority
            .held_by(principal_id)
            .map(|id| authority.effective(id))
            .collect())
    }

    /// Atom 1: Approve one requested action of another principal, for `valid_secs` and one use (`approve_mandate_action`).
    ///
    /// `reference` is the idempotency key of the command: a repeat returns its approval and never grants a second one.
    /// An approval whose approver lost the right to give it is taken over by the caller.
    pub async fn approve_mandate_action(
        &self,
        tenant: &str,
        approver: &str,
        mandate_id: &str,
        digest: &str,
        valid_secs: i64,
        reference: &str,
    ) -> Result<ApprovalRequest, KernelError> {
        if !(1..=APPROVAL_SECS_MAX).contains(&valid_secs) {
            return Err(KernelError::validation(format!(
                "an approval is valid for 1 to {APPROVAL_SECS_MAX} seconds"
            )));
        }
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let locked =
            Authority::read(&mut tx, tenant, Some(approver), Some(mandate_id), true).await?;
        if !locked.levels.contains_key(mandate_id) {
            return Err(KernelError::not_found(format!(
                "mandate '{mandate_id}' not found"
            )));
        }
        if let Some(earlier) = Self::approved_before(&mut tx, tenant, approver, reference).await? {
            if earlier.mandate_id == mandate_id && earlier.approval_digest == digest {
                return Ok(earlier);
            }
            return Err(KernelError::conflict(
                "this idempotency key already approved another action",
            ));
        }
        let stored = stored_approval(&mut tx, tenant, mandate_id, digest)
            .await?
            .filter(StoredApproval::is_open)
            .ok_or_else(|| {
                KernelError::not_found(format!(
                    "no open request of mandate '{mandate_id}' has this digest; the refused action names it"
                ))
            })?;
        let mut request = Self::open_request(&mut tx, tenant, &stored.id).await?;
        let parties = undecided(
            &locked.chain(mandate_id, &request.verb)?,
            request.amount_minor,
        );
        let mandate = approving_mandate(&mut tx, tenant, approver, &parties).await?;
        if !grant_stands(&mut tx, tenant, stored.approver.as_deref(), &parties).await? {
            request.expires_at_epoch_secs = sqlx::query_scalar!(
                r#"
                UPDATE public.kernel_mandate_approvals
                SET approver_principal_id = $3, approver_mandate_id = $4, approved_at = clock_timestamp(),
                    approved_reference = $6,
                    expires_at = clock_timestamp() + make_interval(secs => $5::bigint::double precision)
                WHERE tenant = $1 AND id = $2
                RETURNING EXTRACT(EPOCH FROM expires_at)::bigint AS "expires!"
                "#,
                tenant,
                stored.id,
                approver,
                mandate,
                valid_secs,
                reference
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("grant approval failed: {e}")))?;
            request.state = "approved".into();
            request.approver_principal_id = Some(approver.to_string());
            record(
                &mut tx,
                tenant,
                Kind::MandateApproval,
                &[stored.id],
                "approval.granted",
            )
            .await?;
        }
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit approval failed: {e}")))?;
        Ok(request)
    }

    /// The approval a command with this key already granted, also after it was used.
    async fn approved_before(
        conn: &mut PgConnection,
        tenant: &str,
        approver: &str,
        reference: &str,
    ) -> Result<Option<ApprovalRequest>, KernelError> {
        let earlier = sqlx::query_scalar!(
            r#"
            SELECT id AS "id!" FROM public.kernel_mandate_approvals
            WHERE tenant = $1 AND approver_principal_id = $2 AND approved_reference = $3
            "#,
            tenant,
            approver,
            reference
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("read approving command failed: {e}")))?;
        match earlier {
            Some(id) => Self::open_request(conn, tenant, &id).await.map(Some),
            None => Ok(None),
        }
    }

    async fn open_request(
        conn: &mut PgConnection,
        tenant: &str,
        id: &str,
    ) -> Result<ApprovalRequest, KernelError> {
        sqlx::query_as!(
            ApprovalRequest,
            r#"
            SELECT mandate_id AS "mandate_id!", holder_principal_id AS "holder_principal_id!", verb AS "verb!",
                   subject AS "subject!", amount_minor AS "amount_minor!", unit AS "unit!",
                   action_digest AS "approval_digest!",
                   CASE WHEN approved_at IS NULL THEN 'requested' ELSE 'approved' END AS "state!",
                   EXTRACT(EPOCH FROM expires_at)::bigint AS "expires_at_epoch_secs!", approver_principal_id
            FROM public.kernel_mandate_approvals
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            id
        )
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read approval request failed: {e}")))
    }

    /// The open requests a principal waits for or may approve: the newest of every mandate, then the
    /// second newest, so a busy mandate hides no request of another one.
    ///
    /// A caller whose role approves nothing, such as a customer, sees only its own requests (`approves` is false).
    pub async fn open_approvals(
        &self,
        tenant: &str,
        principal_id: &str,
        approves: bool,
    ) -> Result<Vec<OpenApproval>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let own = Authority::read(&mut tx, tenant, Some(principal_id), None, false).await?;
        let approver = approves && own.permitting(principal_id, APPROVE).is_ok();
        let rows = sqlx::query_as!(
            ApprovalRequest,
            r#"
            SELECT mandate_id AS "mandate_id!", holder_principal_id AS "holder_principal_id!", verb AS "verb!",
                   subject AS "subject!", amount_minor AS "amount_minor!", unit AS "unit!",
                   action_digest AS "approval_digest!",
                   CASE WHEN approved_at IS NULL THEN 'requested' ELSE 'approved' END AS "state!",
                   EXTRACT(EPOCH FROM expires_at)::bigint AS "expires_at_epoch_secs!", approver_principal_id
            FROM (
                SELECT a.*, row_number() OVER (PARTITION BY a.mandate_id ORDER BY a.requested_at DESC, a.id) AS place
                FROM public.kernel_mandate_approvals a
                WHERE a.tenant = $1 AND a.consumed_at IS NULL AND a.expires_at > clock_timestamp()
                  AND (a.holder_principal_id = $2 OR $3)
            ) AS open
            ORDER BY place, requested_at DESC, id LIMIT $4
            "#,
            tenant,
            principal_id,
            approver,
            LISTED
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list approval requests failed: {e}")))?;
        let mut open = Vec::with_capacity(rows.len());
        let mut acting: BTreeMap<String, Authority> = BTreeMap::new();
        // Many requests share a mandate and its people, so each question is asked once.
        let mut may_approve: BTreeMap<(String, BTreeSet<String>), bool> = BTreeMap::new();
        for mut request in rows {
            if !acting.contains_key(&request.mandate_id) {
                let read = Authority::read(&mut tx, tenant, None, Some(&request.mandate_id), false);
                acting.insert(request.mandate_id.clone(), read.await?);
            }
            let own = request.holder_principal_id == principal_id;
            let mut can_approve = false;
            // A request of a mandate that no longer permits the action cannot be approved.
            if let Ok(chain) = acting[&request.mandate_id].chain(&request.mandate_id, &request.verb)
            {
                let parties = undecided(&chain, request.amount_minor);
                for who in [Some(principal_id), request.approver_principal_id.as_deref()] {
                    let question = (who.unwrap_or_default().to_string(), parties.clone());
                    if let Entry::Vacant(unknown) = may_approve.entry(question) {
                        unknown.insert(grant_stands(&mut tx, tenant, who, &parties).await?);
                    }
                }
                let may = |who: &str| may_approve[&(who.to_string(), parties.clone())];
                if !may(request.approver_principal_id.as_deref().unwrap_or_default()) {
                    request.await_approver();
                }
                can_approve = may(principal_id);
            }
            if own || can_approve {
                open.push(OpenApproval {
                    can_approve: can_approve && request.approver_principal_id.is_none(),
                    request,
                });
            }
        }
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit approval list failed: {e}")))?;
        Ok(open)
    }
}
