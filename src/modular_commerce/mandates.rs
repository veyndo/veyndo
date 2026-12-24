//! The mandates of a shop for the people who administer them: who may spend how much on what and until when, who approves above an amount, and what was used. Nobody widens a mandate their own rights rest on.
use super::{kernel_store_for_app, map_kernel_err};
use crate::auth::{SecureRoutes, allowed};
use crate::eis_access;
use crate::foundation::{App, merchant};
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_identity::service::people::people;
use veyndo_intelligence::ports::EXPERIMENT_VERBS;
use veyndo_kernel::eis::{MONEY_VERBS, all_eis_verbs};
use veyndo_kernel::principal::{Mandate, Principal};
use veyndo_kernel::store::{MandateSaving, MandateStanding, MandateUse, PgKernelStore};

/// Mandates of one answer: the form offers each of them as the one another rests on.
const MANDATES: usize = 200;
/// Uses of one answer.
const USES: usize = 50;
/// The principal every credential without a person acts as.
const ACCESS: &str = "operator";
/// The verb that approves, and the right its route asks for besides the mandate.
const APPROVE: &str = "approve_mandate_action";

/// Whom a mandate can be given to, by the name the shop knows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Holder {
    principal_id: String,
    /// The member's name; none for the access without a person.
    name: Option<String>,
    active: bool,
}

/// The team as a mandate needs it.
struct Team {
    holders: Vec<Holder>,
    /// Members whose rights do not let them approve, whatever their mandate says.
    cannot_approve: BTreeSet<String>,
}

impl Team {
    async fn read(a: &App, tenant: &str) -> Result<Self> {
        let mut team = Self {
            holders: Vec::new(),
            cannot_approve: BTreeSet::new(),
        };
        for person in people(&a.core, tenant, eis_access::permission(APPROVE)).await? {
            if !person.allowed {
                team.cannot_approve.insert(person.id.clone());
            }
            team.holders.push(Holder {
                principal_id: person.id,
                name: Some(person.name),
                active: person.active,
            });
        }
        team.holders.push(Holder {
            principal_id: ACCESS.into(),
            name: None,
            active: true,
        });
        Ok(team)
    }

    /// The mandate with the approvers whose rights still let them approve.
    fn admit(&self, mut standing: MandateStanding) -> MandateStanding {
        standing
            .approvers
            .retain(|id| !self.cannot_approve.contains(id));
        standing
    }

    /// The principal a new mandate goes to, when the shop can name it itself.
    fn principal(&self, tenant: &str, id: &str) -> Option<Principal> {
        self.holders
            .iter()
            .find(|holder| holder.active && holder.principal_id == id)
            .map(|holder| Principal {
                tenant: tenant.into(),
                id: id.into(),
                party_ref: format!("party:{id}"),
                display_kind: if holder.name.is_some() {
                    "person"
                } else {
                    ACCESS
                }
                .into(),
                active: true,
                revision: 1,
            })
    }
}

/// An action a mandate can permit.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Permittable {
    verb: &'static str,
    /// Whether it counts against the limit and can need an approval.
    binds_money: bool,
}

/// Every action a mandate can name: the verbs of the kernel and the steps of an experiment, which spend a goal's budget.
fn permittable() -> impl Iterator<Item = Permittable> {
    let kernel = all_eis_verbs().into_iter().map(|verb| Permittable {
        verb: verb.verb,
        binds_money: MONEY_VERBS.contains(&verb.verb),
    });
    kernel.chain(EXPERIMENT_VERBS.map(|verb| Permittable {
        verb,
        binds_money: true,
    }))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MandatePage {
    elements: Vec<MandateStanding>,
    next_cursor: Option<String>,
    /// The people and the access a mandate can be given to, and whoever holds or approves one.
    holders: Vec<Holder>,
    actions: Vec<Permittable>,
    /// The principal of the person who reads: they never widen their own mandate.
    you: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MandateDetail {
    mandate: MandateStanding,
    uses: Vec<MandateUse>,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    after: Option<String>,
}

/// The terms of a mandate as the editor sends them, with the revision the person saw.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Terms {
    /// 0 creates the mandate.
    revision: i64,
    principal_id: String,
    allowed_actions: BTreeSet<String>,
    budget_ceiling_minor: Option<i64>,
    budget_unit: Option<String>,
    approval_threshold_minor: Option<i64>,
    delegated_from: Option<String>,
    expires_at_epoch_secs: Option<i64>,
    active: bool,
}

impl Terms {
    fn check(&self) -> Result<()> {
        let known: BTreeSet<&str> = permittable().map(|action| action.verb).collect();
        if self.allowed_actions.is_empty() {
            return Err(bad("A mandate permits at least one action"));
        }
        if let Some(unknown) = self
            .allowed_actions
            .iter()
            .find(|verb| *verb != "*" && !known.contains(verb.as_str()))
        {
            return Err(bad(format!("Unknown action: {unknown}")));
        }
        if [self.budget_ceiling_minor, self.approval_threshold_minor]
            .iter()
            .flatten()
            .any(|minor| *minor < 0)
        {
            return Err(bad("An amount of a mandate is not negative"));
        }
        let currency =
            |unit: &String| unit.len() == 3 && unit.bytes().all(|b| b.is_ascii_uppercase());
        match &self.budget_unit {
            Some(unit) if !currency(unit) => Err(bad("budgetUnit is a currency such as EUR")),
            None if self.budget_ceiling_minor.is_some() => Err(bad(
                "A budget ceiling needs the unit it counts (budgetUnit)",
            )),
            _ => Ok(()),
        }
    }
}

/// One page of `rows`, of which one more was read, and whether another page follows.
fn paged<T>(
    mut rows: Vec<T>,
    page: usize,
    name: impl Fn(&T) -> String,
) -> (Vec<T>, Option<String>) {
    let more = rows.len() > page;
    rows.truncate(page);
    let next = rows.last().filter(|_| more).map(name);
    (rows, next)
}

/// `GET /api/merchant/commerce/mandates`: every mandate with how it stands now, and what an editor offers.
async fn list_http(
    State(a): State<App>,
    h: RequestContext,
    Query(query): Query<After>,
) -> Result<Json<MandatePage>> {
    let tenant = merchant(&a, &h)?;
    let you = eis_access::own(&h);
    let after = query.after.unwrap_or_default();
    let listed = kernel_store_for_app(&a)
        .mandate_standings(&tenant, you, &after, MANDATES as i64 + 1)
        .await
        .map_err(map_kernel_err)?;
    let (elements, next_cursor) = paged(listed, MANDATES, |one| one.mandate.id.clone());
    let team = Team::read(&a, &tenant).await?;
    Ok(Json(MandatePage {
        elements: elements.into_iter().map(|one| team.admit(one)).collect(),
        next_cursor,
        holders: team.holders,
        actions: permittable().collect(),
        you: you.into(),
    }))
}

async fn standing(
    a: &App,
    store: &PgKernelStore,
    tenant: &str,
    reader: &str,
    id: &str,
) -> Result<MandateStanding> {
    let found = store
        .mandate_standing(tenant, reader, id)
        .await
        .map_err(map_kernel_err)?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "Mandate not found".into()))?;
    Ok(Team::read(a, tenant).await?.admit(found))
}

/// `GET /api/merchant/commerce/mandates/{id}`: the mandate and what it was used for, newest first.
async fn detail_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(query): Query<After>,
) -> Result<Json<MandateDetail>> {
    let tenant = merchant(&a, &h)?;
    let store = kernel_store_for_app(&a);
    let mandate = standing(&a, &store, &tenant, eis_access::own(&h), &id).await?;
    let uses = store
        .mandate_uses(&tenant, &id, query.after.as_deref(), USES as i64 + 1)
        .await
        .map_err(map_kernel_err)?;
    let (uses, next_cursor) = paged(uses, USES, |one| one.id.clone());
    Ok(Json(MandateDetail {
        mandate,
        uses,
        next_cursor,
    }))
}

/// `PUT /api/merchant/commerce/mandates/{id}`: creates a mandate or changes its terms, from the revision the person saw.
async fn save_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(terms): Json<Terms>,
) -> Result<Json<MandateStanding>> {
    let tenant = merchant(&a, &h)?;
    terms.check()?;
    let you = eis_access::own(&h);
    let store = kernel_store_for_app(&a);
    let known = store
        .mandate_standing(&tenant, you, &id)
        .await
        .map_err(map_kernel_err)?;
    let holder = match &known {
        Some(_) => None,
        None => Team::read(&a, &tenant)
            .await?
            .principal(&tenant, &terms.principal_id),
    };
    if known.is_none()
        && holder.is_none()
        && store
            .principal(&tenant, &terms.principal_id)
            .await
            .map_err(map_kernel_err)?
            .is_none()
    {
        return Err(bad("Nobody in this shop has this principal"));
    }
    let role = known.map_or_else(|| ACCESS.to_string(), |known| known.mandate.role);
    let saving = MandateSaving {
        by: Some(you),
        revision: Some(terms.revision),
        holder: holder.as_ref(),
    };
    let mandate = Mandate {
        tenant: tenant.clone(),
        id: id.clone(),
        principal_id: terms.principal_id,
        role,
        allowed_actions: terms.allowed_actions,
        delegated_from: terms.delegated_from,
        approval_threshold_minor: terms.approval_threshold_minor,
        budget_ceiling_minor: terms.budget_ceiling_minor,
        budget_unit: terms.budget_unit,
        action_ceiling_minor: None,
        budget_period: None,
        spent_minor: 0,
        expires_at_epoch_secs: terms.expires_at_epoch_secs,
        active: terms.active,
        revision: 1,
    };
    store
        .save_mandate(&mandate, saving)
        .await
        .map_err(map_kernel_err)?;
    standing(&a, &store, &tenant, you, &id).await.map(Json)
}

/// Whom a setup saves mandates as. Whoever runs the team sets up the shop, their own mandate included; everybody else
/// widens only the mandates of other people.
pub(super) fn setup_by<'a>(h: &RequestContext, caller: &'a str) -> Option<&'a str> {
    (!allowed(h, "team.manage")).then_some(caller)
}

/// Refuses a setup that lets its own caller act again after the shop paused them.
pub(super) async fn admit_principal(
    store: &PgKernelStore,
    by: Option<&str>,
    next: &Principal,
) -> Result<()> {
    if by != Some(next.id.as_str()) || !next.active {
        return Ok(());
    }
    let known = store
        .principal(&next.tenant, &next.id)
        .await
        .map_err(map_kernel_err)?;
    if known.is_some_and(|known| !known.active) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Another person has to let you act again".into(),
        ));
    }
    Ok(())
}

pub(super) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/mandates",
            &[("GET", "settings.write")],
            get(list_http),
        )
        .secure_route(
            "/api/merchant/commerce/mandates/{id}",
            &[("GET", "settings.write"), ("PUT", "settings.write")],
            get(detail_http).put(save_http),
        )
}
