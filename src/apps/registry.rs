//! Atomic installation and additive schema upgrades; immutable version digests preserve history.
use super::{Manifest, data, install_host, service_limits};
use crate::foundation::App;
use serde_json::Value;
use veyndo_app_platform::domain::package_contract::Contract;
use veyndo_app_platform::store::package_install;
pub(crate) use veyndo_app_platform::store::packages::package;
use veyndo_core::Result;
/// Installs a package with its signed contract (agent effects, ports, rollbacks).
pub(crate) async fn install_package(
    a: &App,
    t: &str,
    m: Manifest,
    contract: Option<&Contract>,
) -> Result<Value> {
    package_install::install_package(&service_limits::platform(a), t, m, contract).await
}
/// Installs one of the packages a release or a new sandbox brings, with the contract it had where it comes from. The
/// caller checks the ports of all of them together.
pub(crate) async fn install_released_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    m: Manifest,
    contract: Option<Contract>,
) -> Result<Value> {
    let (rules, commerce) = (&data::BUNDLED, &install_host::COMMERCE);
    package_install::install_together_tx(rules, commerce, tx, t, m, contract.as_ref()).await
}
