//! Taking a released App Studio build back out of the live shop. A shop that ran the app before returns to that
//! version under the rollback rules of its contract; an app that is new with this build is switched off and keeps its
//! data. Whatever was released after the build wins and stays.
use crate::ports::Platform;
use crate::store::app_host_reads::package_state;
use crate::store::{activation, developer_builds, package_contracts, package_install};
use veyndo_app_storage::Scope;
use veyndo_app_storage::activation as shared;
use veyndo_core::{Error, RequestContext, Result, StatusCode};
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

/// Takes the build out of the live shop `t` again; the caller admitted the approval.
pub async fn take_back(
    a: &Platform,
    h: &RequestContext,
    t: &str,
    build: &str,
) -> Result<TakenBack> {
    permit(h, "apps.manage")?;
    let mut tx = a.db.begin().await?;
    let build = developer_builds::one(&mut tx, t, build)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Build unavailable".into()))?;
    let app = build.app;
    let kept = |reason| {
        Ok(TakenBack::Kept {
            app: app.clone(),
            reason,
        })
    };
    let Some(live) = package_state(&mut tx, t, &app).await? else {
        return kept("not_released");
    };
    // The package is what was released only while it is exactly the reviewed definition.
    if live.manifest != build.manifest {
        return kept("changed_since");
    }
    if !live.active {
        return kept("already_off");
    }
    let versions = package_contracts::versions(&mut tx, t, &app).await?;
    let before = versions
        .iter()
        .skip_while(|v| v.version != build.version)
        .nth(1)
        .map(|v| v.version.clone());
    tx.rollback().await?;
    if let Some(version) = before {
        package_install::rollback(a, t, &app, &version).await?;
        return Ok(TakenBack::Restored { app, version });
    }
    let mut tx = a.db.begin().await?;
    shared::set(
        &mut tx,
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
    crate::types::events::activation(&mut tx, t, &app, false, "taken_back").await?;
    tx.commit().await?;
    Ok(TakenBack::Deactivated { app })
}
