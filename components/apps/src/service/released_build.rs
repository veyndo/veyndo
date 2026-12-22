//! Taking a released App Studio build back out of the live shop. A shop that ran the app before returns to that
//! version with the data steps its contract declares or both definitions imply; an app that is new with this build
//! is switched off and keeps its data. Whatever was released after the build wins and stays.
use crate::domain::package_contract::Rollback;
use crate::domain::schema_changes;
use crate::ports::Platform;
use crate::store::app_host_reads::package_state;
use crate::store::{activation, developer_builds, locks, package_contracts, package_install};
use sqlx::{Postgres, Transaction};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_storage::Scope;
use veyndo_app_storage::activation as shared;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_identity::permit;

/// What was done with a released build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakenBack {
    /// The app is switched off; its records stay.
    Deactivated { app: String },
    /// The version that ran before this build runs again.
    Restored { app: String, version: String },
    /// Nothing was changed, for this reason.
    Kept { app: String, reason: &'static str },
}

/// Takes the build out of the live shop `t` again on the privileged transaction of the caller, who admitted the
/// approval, notes the result with it and commits. The shop configuration lock makes a release or a second
/// request wait for that commit.
pub async fn take_back_tx(
    a: &Platform,
    tx: &mut Transaction<'_, Postgres>,
    h: &RequestContext,
    t: &str,
    build: &str,
) -> Result<TakenBack> {
    permit(h, "apps.manage")?;
    locks::tenant_scope(tx, t).await?;
    a.commerce.lock(tx, t).await?;
    let build = developer_builds::one(tx, t, build)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Build unavailable".into()))?;
    let app = build.app;
    let kept = |reason| {
        Ok(TakenBack::Kept {
            app: app.clone(),
            reason,
        })
    };
    let Some(live) = package_state(tx, t, &app).await? else {
        return kept("not_released");
    };
    // The package is what was released only while it is exactly the reviewed definition.
    if live.manifest != build.manifest {
        return kept("changed_since");
    }
    if !live.active {
        return kept("already_off");
    }
    let before = package_contracts::versions(tx, t, &app)
        .await?
        .into_iter()
        .skip_while(|v| v.version != build.version)
        .nth(1);
    if let Some(version) = before.map(|v| v.version) {
        let (earlier, contract) = package_contracts::version(tx, t, &app, &version).await?;
        // App Studio releases carry no contract, so the steps back follow from both definitions.
        let steps = match package_install::declared(tx, t, &app, &version).await? {
            Some(declared) => declared,
            None => {
                let current: Manifest = serde_json::from_value(live.manifest)
                    .map_err(|_| bad("Invalid installed manifest"))?;
                let Some(steps) = schema_changes::undone(&current, &earlier) else {
                    return kept("records_need_it");
                };
                Rollback {
                    to_version: version.clone(),
                    steps,
                }
            }
        };
        package_install::restore_tx(a, tx, t, earlier, contract.as_ref(), &steps).await?;
        return Ok(TakenBack::Restored { app, version });
    }
    shared::set(
        tx,
        &shared::Change {
            scope: Scope {
                tenant: t,
                app: &app,
            },
            active: false,
            revision: Some(live.revision),
        },
        &activation::Host {
            tenant: t,
            app: &app,
            actor: h,
            commerce: a.commerce,
        },
    )
    .await
    .map_err(activation::error)?;
    a.commerce.settle(tx, t, &app).await?;
    crate::types::events::activation(tx, t, &app, false, "taken_back").await?;
    Ok(TakenBack::Deactivated { app })
}
