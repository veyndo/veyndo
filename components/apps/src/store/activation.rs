//! Native current-actor/trust/connected-frontend/commerce admission for the shared package-state transaction; original configuration lock order retained.
use crate::domain::service_endpoint::Audience;
use crate::domain::{approval, consent};
use crate::ports::CommerceInstall;
use crate::store::app_host_reads::package_state;
use crate::store::packages::package_on;
use crate::store::{commerce_hooks, dependencies, native_lifecycle, package_contracts};
use veyndo_app_storage::{Scope, activation as shared, installation::HookFuture};
use veyndo_core::store::environments::live_parent;
use veyndo_core::{Error, RequestContext, Result, bad, conflict, process_config};

/// The admission of one activation or deactivation, run by the shared package-state change.
pub struct Host<'a> {
    pub tenant: &'a str,
    pub app: &'a str,
    pub actor: &'a RequestContext,
    pub commerce: &'a dyn CommerceInstall,
}
impl<'db> shared::StateHooks<'db> for Host<'_> {
    type Error = Error;
    fn prepare<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'db, sqlx::Postgres>,
    ) -> HookFuture<'a, Error>
    where
        'db: 'a,
    {
        Box::pin(async move { self.commerce.lock(tx, self.tenant).await })
    }
    fn activating<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'db, sqlx::Postgres>,
    ) -> HookFuture<'a, Error>
    where
        'db: 'a,
    {
        Box::pin(async move {
            let m = package_on(&mut **tx, self.tenant, self.app, false).await?;
            consent::actor_permissions(self.actor, &m)?;
            let config = process_config::get();
            let stage = live_parent(tx, self.tenant).await?.is_some();
            approval::installation(&m, &config.services, Audience::of(stage))?;
            dependencies::check(tx, self.tenant, &m, &config.publishers).await?;
            commerce_hooks::admission(tx, self.tenant, &m).await?;
            native_lifecycle::admission(tx, self.tenant, &m).await?;
            package_contracts::admit_activation(tx, self.commerce, self.tenant, &m).await
        })
    }
    fn deactivating<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'db, sqlx::Postgres>,
    ) -> HookFuture<'a, Error>
    where
        'db: 'a,
    {
        Box::pin(async move {
            let used =
                veyndo_shop::store::app_frontends::app_in_use(tx, self.tenant, self.app).await?;
            if used {
                return Err(conflict(
                    "App is required by connected frontends; disconnect them first",
                ));
            }
            package_contracts::admit_deactivation(tx, self.commerce, self.tenant, self.app).await
        })
    }
}
/// Puts an app that a release switched through the change a person makes in Studio, with everything it asks. A release
/// switches several apps at once, so this follows when every one of them has its switch.
pub async fn admit_switched(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    host: &Host<'_>,
    active: bool,
) -> Result<()> {
    let state = package_state(tx, host.tenant, host.app).await?;
    let change = shared::Change {
        scope: Scope {
            tenant: host.tenant,
            app: host.app,
        },
        active,
        revision: state.map(|state| state.revision),
    };
    shared::set(tx, &change, host).await.map_err(error)?;
    Ok(())
}
/// The response for a refused or failed state change.
pub fn error(e: shared::ChangeError<Error>) -> Error {
    match e {
        shared::ChangeError::Database(e) => e.into(),
        shared::ChangeError::Invalid(s) => bad(s),
        shared::ChangeError::Conflict(s) => conflict(s),
        shared::ChangeError::Host(e) => e,
    }
}
