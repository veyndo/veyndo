//! Taking a released App Studio build back out of the live shop. A shop that ran the app before returns to that
//! version with the data steps its contract declares or both definitions imply; an app that is new with this build
//! is switched off and keeps its data. Whatever was released after the build wins and stays. A release that is taken
//! back goes the same way.
use crate::domain::package_contract::Rollback;
use crate::domain::schema_changes;
use crate::ports::Platform;
use crate::store::app_host_reads::package_state;
use crate::store::package_contracts::Wiring;
use crate::store::{
    activation, developer_builds, locks, package_contracts, package_install, records,
};
use serde::Serialize;
use sqlx::{PgConnection, Postgres, Transaction};
use veyndo_app_model::evolution::Step;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_storage::Scope;
use veyndo_app_storage::activation as shared;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict};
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

/// The data steps back from the installed definition to an earlier one: those the installed contract declares, else those
/// both definitions imply, as App Studio releases carry no contract. `None` when the records need the installed version.
pub async fn way_back(
    conn: &mut PgConnection,
    t: &str,
    current: &Manifest,
    earlier: &Manifest,
) -> Result<Option<Vec<Step>>> {
    let declared = package_install::declared(conn, t, &current.id, &earlier.version).await?;
    Ok(match declared {
        Some(declared) => Some(declared.steps),
        None => schema_changes::undone(current, earlier),
    })
}

/// A field whose values go with the way back, and how many records have one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loss {
    pub entity: String,
    pub field: String,
    pub records: i64,
}

/// The values these steps delete.
pub async fn losses(
    conn: &mut PgConnection,
    t: &str,
    app: &str,
    steps: &[Step],
) -> Result<Vec<Loss>> {
    let mut lost = Vec::new();
    for step in steps {
        if let Step::Remove { entity, field } = step {
            let records = records::with_value(&mut *conn, t, app, entity, field).await?;
            if records > 0 {
                lost.push(Loss {
                    entity: entity.clone(),
                    field: field.clone(),
                    records,
                });
            }
        }
    }
    Ok(lost)
}

/// Runs an earlier version of an installed app again, with its records on the way back.
pub async fn restore(
    a: &Platform,
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    earlier: Manifest,
    wiring: Wiring,
) -> Result<()> {
    let live = package_state(tx, t, &earlier.id)
        .await?
        .ok_or(bad("App unavailable"))?;
    let current: Manifest =
        serde_json::from_value(live.manifest).map_err(|_| bad("Invalid installed manifest"))?;
    let steps = way_back(tx, t, &current, &earlier)
        .await?
        .ok_or_else(|| conflict("The records of this app need its present version"))?;
    let (id, version) = (earlier.id.clone(), earlier.version.clone());
    let (_, contract) = package_contracts::version(tx, t, &id, &version).await?;
    let steps = Rollback {
        to_version: version,
        steps,
    };
    package_install::restore_tx(a, tx, t, earlier, contract.as_ref(), &steps, wiring).await?;
    Ok(())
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
        let (earlier, _) = package_contracts::version(tx, t, &app, &version).await?;
        let current: Manifest =
            serde_json::from_value(live.manifest).map_err(|_| bad("Invalid installed manifest"))?;
        if way_back(tx, t, &current, &earlier).await?.is_none() {
            return kept("records_need_it");
        }
        restore(a, tx, t, earlier, Wiring::Now).await?;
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
