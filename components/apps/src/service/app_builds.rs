//! App Studio builds: immutable development versions saved after admission, proposed by a model, merged again, listed, archived, and staged into an environment the shop owns.
use crate::domain::consent::actor_permissions;
use crate::domain::generation_merge::Proposal;
use crate::domain::native_lifecycle::validate_locale;
use crate::domain::package_contract::Contract;
use crate::domain::{build_admission, design_context, service_endpoint};
use crate::ports::{CommerceInstall, Platform, RecordRules};
use crate::service::build_lineage::{self, Author, Lineage};
use crate::service::hook_builds;
use crate::service::package_verification::verify_package;
use crate::store::package_install::install_tx;
use crate::store::{developer_builds, locks};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, Row};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::{Manifest, value_digest};
use veyndo_app_storage::Scope;
use veyndo_app_storage::build_versions as shared;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::store::environments::{owned_stage, parent};
use veyndo_core::{
    Error, RequestContext, Result, State, StatusCode, bad, conflict, process_config, uid,
};
use veyndo_identity::{merchant, permit};

/// Seed of the lock that orders the versions of one app.
const VERSIONS: i64 = 7312;

/// The live shop of a merchant request; environment management never runs from inside a stage.
pub async fn live(a: &State, h: &RequestContext) -> Result<String> {
    let t = merchant(h)?;
    if parent(a, &t).await?.is_some() {
        return Err(bad("Use the live workspace for environment management"));
    }
    Ok(t)
}

/// The storage error of a build or draft as the error a caller sees.
pub fn error(e: veyndo_app_storage::Error) -> Error {
    match e {
        veyndo_app_storage::Error::Database(e) => e.into(),
        veyndo_app_storage::Error::Invalid(s) => bad(s),
        veyndo_app_storage::Error::Conflict(s) => conflict(s),
        veyndo_app_storage::Error::Quota(s) => Error(StatusCode::TOO_MANY_REQUESTS, s.into()),
    }
}

fn stage_error(e: shared::StageError<Error>) -> Error {
    match e {
        shared::StageError::Database(e) => e.into(),
        shared::StageError::Unavailable => Error(StatusCode::NOT_FOUND, "Build unavailable".into()),
        shared::StageError::Conflict(s) => conflict(s),
        shared::StageError::Host(e) => e,
    }
}

/// Admission of a stored build into an environment: current ownership, current package rules and the rights of the actor.
struct Admission<'a> {
    live: &'a str,
    actor: &'a RequestContext,
    rules: &'a dyn RecordRules,
    commerce: &'a dyn CommerceInstall,
    /// The contract the version came with, once the person approved it.
    contract: Option<Contract>,
}
impl<'db> shared::StageAdmission<'db> for Admission<'_> {
    type Error = Error;
    fn install<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'db, sqlx::Postgres>,
        environment: &'a str,
        manifest: &'a Value,
    ) -> shared::StageFuture<'a, Self::Error>
    where
        'db: 'a,
    {
        Box::pin(async move {
            owned_stage(&mut **tx, self.live, environment).await?;
            let m: Manifest =
                serde_json::from_value(manifest.clone()).map_err(|_| bad("Invalid app"))?;
            build_admission::validate(&m, &process_config::get().publishers)?;
            actor_permissions(self.actor, &m)?;
            let contract = self.contract.as_ref();
            install_tx(self.rules, self.commerce, tx, environment, m, contract).await
        })
    }
}

/// Where a build came from and what the shop requires of it.
pub struct Origin<'a> {
    /// The provider that produced the manifest, or `import`.
    pub provider: &'a str,
    /// The model that produced it, when one did.
    pub model: Option<&'a str>,
    /// Design evidence kept with the prompt.
    pub evidence: Option<&'a Value>,
    /// The shop main language every label and the summary must carry.
    pub main: &'a str,
    /// The actions a payment provider package gets when it declares none.
    pub payment: &'a [Value],
    /// Who wrote this version.
    pub author: Author,
    /// Digest of the version it descends from.
    pub parent: Option<&'a str>,
    /// Whether the examples of the newest version bind this one: they do for everybody but a person.
    pub frozen: bool,
}

/// The input of an App Studio build operation: save, archive or stage.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct BuildInput {
    #[serde(deserialize_with = "lenient")]
    environment: Option<String>,
    manifest: Value,
    #[serde(deserialize_with = "lenient")]
    prompt: Option<String>,
    summary: Value,
    #[serde(deserialize_with = "lenient")]
    app: Option<String>,
    #[serde(deserialize_with = "lenient")]
    archived: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
    digest: Value,
    /// The contract the person read, for a version that came with one.
    contract_digest: Value,
}

/// Validates a manifest for a private environment of the shop and stores it as an immutable development version.
pub async fn save(
    a: &State,
    t: &str,
    v: &Value,
    origin: &Origin<'_>,
    lineage: &Lineage,
) -> Result<Value> {
    let input: BuildInput = view(v);
    let stage = input
        .environment
        .as_deref()
        .ok_or(bad("Private environment required"))?;
    owned_stage(&a.db, t, stage).await?;
    let value = build_lineage::prepared(&input.manifest, origin.payment)?;
    let m: Manifest = serde_json::from_value(value).map_err(|e| bad(e.to_string()))?;
    build_admission::validate(&m, &process_config::get().publishers)?;
    let prompt = input
        .prompt
        .as_deref()
        .filter(|s| !s.trim().is_empty() && s.len() <= 8000)
        .ok_or(bad("Prompt required, maximum 8000 bytes"))?;
    validate_locale(&m, origin.main)?;
    build_admission::main_language(&m, &input.summary, origin.main)?;
    verify_package(&m).await?;
    let manifest = json!(m);
    let service = service_endpoint::report(&m, &process_config::get().services);
    let id = uid();
    let retained = design_context::stored(prompt, origin.evidence);
    let scope = Scope {
        tenant: t,
        app: &m.id,
    };
    let mut tx = a.db.begin().await?;
    // Versions of one app are stored one after the other: none can miss an example that was saved a moment earlier.
    locks::advisory(&mut tx, &format!("{t}:{}", m.id), VERSIONS).await?;
    if origin.frozen {
        build_lineage::keeps_examples(&mut tx, scope, &manifest).await?;
    }
    hook_builds::admit(&mut tx, t, m.commerce_hooks.as_ref()).await?;
    let digest = shared::save(
        &mut tx,
        &shared::Build {
            scope,
            id: &id,
            environment: stage,
            version: &m.version,
            manifest: &manifest,
            prompt: &retained,
            provider: origin.provider,
            model: origin.model,
            summary: &input.summary,
            lineage: shared::Lineage {
                origin: origin.author.name(),
                parent: origin.parent,
                document: Some(&json!(lineage)),
            },
        },
    )
    .await
    .map_err(error)?;
    tx.commit().await?;
    Ok(
        json!({"id":id,"app":m.id,"version":m.version,"digest":digest,"manifest":manifest,"summary":input.summary,"state":"draft","environment":stage,"origin":origin.author.name(),"parent":origin.parent,"designEvidence":origin.evidence,"service":service}),
    )
}

/// The saved proposal with the places a reviewer has to decide.
#[derive(Serialize)]
struct Reviewed<'a> {
    conflicts: &'a [crate::domain::generation_merge::Conflict],
}

/// A merged definition inside the build document it is saved with.
#[derive(Serialize)]
struct Definition<'a> {
    manifest: &'a Value,
}

/// Saves a proposal after merging it with what the person has now. The person's value stays at every conflict
/// unless `accept` names it; the answer lists all of them.
pub async fn propose(
    a: &State,
    t: &str,
    v: &Value,
    origin: &Origin<'_>,
    proposal: Proposal,
    human: &Value,
    accept: &BTreeSet<String>,
) -> Result<Value> {
    let (_, version) = build_lineage::identity(&view::<BuildInput>(v).manifest)?;
    let merged = build_lineage::candidates(&proposal, human, accept, &version, origin.payment);
    let lineage = Lineage::from(proposal);
    let last = merged.len().saturating_sub(1);
    for (n, candidate) in merged.iter().enumerate() {
        let mut document = v.clone();
        merge(
            &mut document,
            Definition {
                manifest: &candidate.manifest,
            },
        )?;
        match save(a, t, &document, origin, &lineage).await {
            Ok(mut saved) => {
                merge(
                    &mut saved,
                    Reviewed {
                        conflicts: &candidate.conflicts,
                    },
                )?;
                return Ok(saved);
            }
            Err(error) if n < last && error.0 == StatusCode::BAD_REQUEST => {}
            Err(error) => return Err(error),
        }
    }
    Err(bad("The proposal has no mergeable definition"))
}

/// A reviewer's decision on a stored proposal: the current canvas and the conflicts given to the model.
#[derive(Deserialize, Default)]
#[serde(default)]
struct MergeInput {
    manifest: Value,
    #[serde(deserialize_with = "lenient")]
    accept: Option<BTreeSet<String>>,
}

/// Merges a stored proposal with the current canvas again and saves the result as a new version. The proposal
/// itself stays as it was, so an edit made while it was open costs neither side its work. `frozen` holds for a
/// canvas that is not the work of a person.
pub async fn merge_again(
    a: &State,
    t: &str,
    id: &str,
    v: &Value,
    main: &str,
    payment: &[Value],
    frozen: bool,
) -> Result<Value> {
    let input: MergeInput = view(v);
    let accept = input.accept.unwrap_or_default();
    if accept.len() > 512 || input.manifest.to_string().len() > 65536 {
        return Err(bad("The merge exceeds its budget"));
    }
    let mut tx = a.db.begin().await?;
    let row = shared::proposal(&mut tx, t, id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Build unavailable".into()))?;
    tx.commit().await?;
    let proposal = row
        .get::<Option<Value>, _>("lineage")
        .and_then(|stored| view::<Lineage>(&stored).proposal())
        .ok_or(conflict("This version holds no proposal to merge"))?;
    let (app, current) = build_lineage::identity(&input.manifest)?;
    if app != row.get::<String, _>("app") {
        return Err(conflict("The proposal belongs to another app"));
    }
    let (_, proposed) = build_lineage::identity(&proposal.output)?;
    let version = build_lineage::next_version(a, t, &app, [&current, &proposed]).await?;
    let retained: String = row.get("prompt");
    let (prompt, evidence) = design_context::reopened(&retained);
    let mut manifest = proposal.output.clone();
    merge(&mut manifest, Numbered { version: &version })?;
    let document = json!({"environment":view::<BuildInput>(v).environment,"manifest":manifest,"prompt":prompt,"summary":row.get::<Value, _>("summary")});
    let (provider, model, parent): (String, Option<String>, String) =
        (row.get("provider"), row.get("model"), row.get("digest"));
    propose(
        a,
        t,
        &document,
        &Origin {
            provider: &provider,
            model: model.as_deref(),
            evidence: evidence.as_ref(),
            main,
            payment,
            author: if row.get::<Option<String>, _>("origin").as_deref() == Some("agent") {
                Author::Agent
            } else {
                Author::Model
            },
            parent: Some(&parent),
            frozen,
        },
        proposal,
        &input.manifest,
        &accept,
    )
    .await
}

/// The version number written into a renewed proposal.
#[derive(Serialize)]
struct Numbered<'a> {
    version: &'a str,
}

/// A stored version as the Studio lists it; `service` says what the operator prepared for a service package.
fn build(r: &PgRow, contracts: &BTreeMap<String, Value>) -> Value {
    let manifest = r.get::<Value, _>("manifest");
    let service = serde_json::from_value::<Manifest>(manifest.clone())
        .ok()
        .and_then(|m| service_endpoint::report(&m, &process_config::get().services));
    let contract = contracts.get(&r.get::<String, _>("id"));
    let contract_digest = contract.map(value_digest);
    json!({"service":service,"contract":contract,"contractDigest":contract_digest,"id":r.get::<String,_>("id"),"environment":r.get::<String,_>("environment"),"app":r.get::<String,_>("app"),"version":r.get::<String,_>("version"),"digest":r.get::<String,_>("digest"),"manifest":manifest,"summary":r.get::<Value,_>("summary"),"state":r.get::<String,_>("state"),"provider":r.get::<String,_>("provider"),"model":r.get::<Option<String>,_>("model"),"origin":r.get::<Option<String>,_>("origin"),"parent":r.get::<Option<String>,_>("parent_digest"),"designEvidence":design_context::restored(&r.get::<String,_>("prompt"))})
}

/// The current and the archived builds of a shop, newest first.
pub async fn list(a: &State, t: &str) -> Result<(Vec<Value>, Vec<Value>)> {
    let mut tx = a.db.begin().await?;
    let rows = shared::list(&mut tx, t, false).await?;
    let trash = shared::list(&mut tx, t, true).await?;
    let contracts = developer_builds::contracts(&mut tx, t).await?;
    tx.commit().await?;
    let build = |r| build(r, &contracts);
    Ok((
        rows.iter().map(build).collect(),
        trash.iter().map(build).collect(),
    ))
}

/// Moves an App Studio project to the trash or back; installed packages and their records are untouched.
pub async fn archive(a: &State, h: &RequestContext, v: &Value) -> Result<Value> {
    permit(h, "developer.manage")?;
    let t = live(a, h).await?;
    let input: BuildInput = view(v);
    let app = input
        .app
        .as_deref()
        .filter(|s| !s.is_empty() && s.len() <= 32)
        .ok_or(bad("App required"))?;
    let archived = input.archived.ok_or(bad("Archived boolean required"))?;
    if input.approve != Some(true) {
        return Err(bad("Approve the App Studio removal/restore first"));
    }
    let mut tx = a.db.begin().await?;
    let n = shared::archive(&mut tx, Scope { tenant: &t, app }, archived).await?;
    if n == 0 {
        return Err(Error(
            StatusCode::NOT_FOUND,
            "App Studio project unavailable in this state".into(),
        ));
    }
    tx.commit().await?;
    Ok(json!({"app":app,"archived":archived,"versions":n}))
}

/// The contract a version came with, if the person approved exactly this one. It decides which tools an agent runs without
/// asking and which apps call each other, so the digest of the definition alone does not cover it.
async fn approved_contract(
    conn: &mut PgConnection,
    t: &str,
    id: &str,
    read: &Value,
) -> Result<Option<Contract>> {
    let Some(stored) = developer_builds::contract(conn, t, id).await? else {
        return Ok(None);
    };
    if *read != json!(value_digest(&stored)) {
        return Err(Error::conflict_at(
            "/contractDigest",
            "This version came with a contract; read it and approve it with its digest".into(),
        ));
    }
    let contract = serde_json::from_value(stored);
    Ok(Some(
        contract.map_err(|_| bad("The stored contract is unreadable"))?,
    ))
}

/// Installs a reviewed build into its environment after the merchant approved exactly this digest.
pub async fn stage(a: &Platform, h: &RequestContext, id: &str, v: &Value) -> Result<Value> {
    permit(h, "developer.manage")?;
    let t = live(a, h).await?;
    let input: BuildInput = view(v);
    if input.approve != Some(true) {
        return Err(bad("Approve the reviewed build first"));
    }
    let mut tx = a.db.begin_privileged().await?;
    let contract = approved_contract(&mut tx, &t, id, &input.contract_digest).await?;
    let result = shared::stage(
        &mut tx,
        &t,
        id,
        &input.digest,
        &Admission {
            live: &t,
            actor: h,
            rules: a.rules,
            commerce: a.commerce,
            contract,
        },
    )
    .await
    .map_err(stage_error)?;
    tx.commit().await?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{error, stage_error};
    use veyndo_app_storage::build_versions::StageError;
    use veyndo_core::{Error, StatusCode};

    #[test]
    fn storage_errors_keep_their_meaning_for_the_caller() {
        assert_eq!(
            error(veyndo_app_storage::Error::Invalid("bad")).0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            error(veyndo_app_storage::Error::Conflict("stale")).0,
            StatusCode::CONFLICT
        );
        assert_eq!(
            error(veyndo_app_storage::Error::Quota("full")).0,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            stage_error(StageError::Unavailable).0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            stage_error(StageError::Conflict("changed")).0,
            StatusCode::CONFLICT
        );
        let host = Error(StatusCode::FORBIDDEN, "Missing right".into());
        assert_eq!(stage_error(StageError::Host(host)).0, StatusCode::FORBIDDEN);
    }
}
