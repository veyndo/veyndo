//! What identity needs from the server: the shop languages role names are written in, and the Web Bot Auth key directories it may fetch through the server's public egress.
use serde_json::Value;
use veyndo_core::PortFuture;

/// The content languages of a shop, read from its settings.
pub trait RoleLanguages: Send + Sync {
    /// The main and the enabled content languages.
    fn languages<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, (String, Vec<String>)>;
    /// Checks localized role names under the settings lock the role transaction holds until it commits.
    fn check_names<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        tenant: &'a str,
        names: &'a Value,
    ) -> PortFuture<'a, ()>;
}

/// Web Bot Auth key directories (`Signature-Agent` URLs), fetched through the server's pinned public egress with size, time and cache bounds.
pub trait KeyDirectories: Send + Sync {
    /// The directory's JWK Set, or none when it is unavailable, too large or not a key set.
    fn keys<'a>(&'a self, url: &'a str) -> PortFuture<'a, Option<Value>>;
}

/// No directory fetching: only shop-registered and operator keys verify.
pub struct NoDirectories;

impl KeyDirectories for NoDirectories {
    fn keys<'a>(&'a self, _url: &'a str) -> PortFuture<'a, Option<Value>> {
        Box::pin(async { Ok(None) })
    }
}
