//! Budgets of merchant goals in the kernel: every goal is a principal with one mandate, delegated from the mandate of the person who gave it, and every step reserves its amount there.
use crate::{eis_access, modular_commerce};
use veyndo_core::{PortFuture, RequestContext, State};
use veyndo_intelligence::domain::experiment_outcome::RefusalReason;
use veyndo_intelligence::ports::{
    Admission, BudgetState, BudgetTerms, GoalBudgets, OpenStep, PUBLISH_EXPERIMENT,
    START_EXPERIMENT, StepTerms,
};
use veyndo_kernel::principal::{Mandate, Principal};
use veyndo_kernel::store::{Binding, BoundAction, PgKernelStore};
use veyndo_kernel::traits::KernelError;

pub(super) struct Goals;

/// What the mandate of a goal permits, and nothing else.
const VERBS: [&str; 2] = [START_EXPERIMENT, PUBLISH_EXPERIMENT];

/// The principal and the mandate of a goal carry the same reference; neither names a person or the goal's words.
fn reference(goal: &str) -> String {
    format!("goal:{goal}")
}

fn kernel(a: &State) -> PgKernelStore {
    modular_commerce::kernel_store(&a.db)
}

fn refusal(e: KernelError) -> veyndo_core::Error {
    modular_commerce::map_kernel_err(e)
}

/// A step the mandate does not carry is an answer; anything else is a failure and may be tried again.
fn refused(e: KernelError) -> veyndo_core::Result<Admission> {
    let reason = if e.approval.is_some() {
        RefusalReason::Approval
    } else if ["unauthorized", "validation_error"].contains(&e.code.as_str()) {
        RefusalReason::Budget
    } else {
        return Err(refusal(e));
    };
    Ok(Admission::Refused(reason, refusal(e)))
}

struct Step(BoundAction);

impl OpenStep for Step {
    fn conn(&mut self) -> &mut sqlx::PgConnection {
        self.0.conn()
    }
    fn commit(self: Box<Self>) -> PortFuture<'static, ()> {
        Box::pin(async move { self.0.commit().await.map_err(refusal) })
    }
}

impl GoalBudgets for Goals {
    fn holder<'a>(&self, h: &'a RequestContext) -> &'a str {
        eis_access::own(h)
    }

    fn admit<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        person: &'a str,
        verb: &'static str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            // Dropped without a commit: this only asks whether the person may do it.
            let action = kernel(a).begin_shop_action(t, person, verb).await;
            action.map(drop).map_err(refusal)
        })
    }

    fn open<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        terms: BudgetTerms<'a>,
    ) -> PortFuture<'a, String> {
        Box::pin(async move {
            let kernel = kernel(a);
            // A person who holds mandates gives from one of them, so its ceiling, threshold and end hold for the goal
            // as well. A person without any acts on the shop's permission.
            let held = kernel
                .effective_mandates(t, terms.giver)
                .await
                .map_err(refusal)?;
            let permits = |m: &Mandate| {
                m.active
                    && (m.allowed_actions.contains("*")
                        || VERBS.iter().all(|verb| m.allowed_actions.contains(*verb)))
            };
            let origin = match held.iter().find(|m| permits(m)) {
                Some(mandate) => Some(mandate.id.clone()),
                None if held.is_empty() => None,
                None => {
                    return Err(refusal(KernelError::unauthorized(
                        "none of your mandates permits starting and publishing experiments",
                    )));
                }
            };
            let id = reference(terms.goal);
            kernel
                .upsert_principal(&Principal {
                    tenant: t.into(),
                    id: id.clone(),
                    party_ref: id.clone(),
                    display_kind: "goal".into(),
                    active: true,
                    revision: 1,
                })
                .await
                .map_err(refusal)?;
            kernel
                .upsert_mandate(&Mandate {
                    tenant: t.into(),
                    id: id.clone(),
                    principal_id: id.clone(),
                    role: "goal".into(),
                    allowed_actions: VERBS.iter().map(|verb| (*verb).to_owned()).collect(),
                    delegated_from: origin,
                    approval_threshold_minor: None,
                    budget_ceiling_minor: Some(terms.total_minor),
                    budget_unit: Some(terms.currency.into()),
                    action_ceiling_minor: None,
                    budget_period: None,
                    spent_minor: 0,
                    expires_at_epoch_secs: Some(terms.ends_at),
                    active: true,
                    revision: 1,
                })
                .await
                .map_err(refusal)?;
            Ok(id)
        })
    }

    fn step<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        terms: StepTerms<'a>,
    ) -> PortFuture<'a, Admission> {
        Box::pin(async move {
            let principal = reference(terms.goal);
            // A goal never acts on the shop's permission alone: without its mandate no step starts.
            let action = match kernel(a).begin_action(t, &principal, terms.verb).await {
                Ok(action) => action,
                Err(e) => return refused(e),
            };
            let reserved = action
                .reserve(Binding {
                    subject: &format!("experiment:{}", terms.experiment),
                    amount_minor: terms.amount_minor,
                    unit: terms.currency,
                    reference: &format!("{}:{}", terms.verb, terms.experiment),
                    approval_digest: terms.approval_digest,
                })
                .await;
            match reserved {
                Ok(action) => Ok(Admission::Open(Box::new(Step(action)))),
                Err(e) => refused(e),
            }
        })
    }

    fn states<'a>(
        &'a self,
        a: &'a State,
        t: &'a str,
        mandates: &'a [String],
    ) -> PortFuture<'a, Vec<BudgetState>> {
        Box::pin(async move {
            let kernel = kernel(a);
            let mut out = Vec::with_capacity(mandates.len());
            for id in mandates {
                // The mandate of a goal has the id of its only holder.
                let held = kernel.effective_mandates(t, id).await.map_err(refusal)?;
                out.extend(held.into_iter().map(|m| BudgetState {
                    total_minor: m.budget_ceiling_minor.unwrap_or_default(),
                    reserved_minor: m.spent_minor,
                    usable: m.active,
                    mandate: m.id,
                }));
            }
            Ok(out)
        })
    }

    fn close<'a>(&'a self, a: &'a State, t: &'a str, mandate: &'a str) -> PortFuture<'a, ()> {
        Box::pin(async move { kernel(a).revoke_mandate(t, mandate).await.map_err(refusal) })
    }
}
