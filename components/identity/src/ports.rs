//! What identity needs from the server: the shop languages role names are written in, Web Bot Auth key directories, and external credential admission (apps/channels).
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::OnceLock;
use veyndo_core::PortFuture;
use veyndo_core::access::ChannelSnapshot;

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

/// App package digest verification and sales channel snapshot lookup for credential resolution.
pub trait IdentityScope: Send + Sync {
    /// Whether `app` is active in `tenant` with matching `digest`.
    fn package_matches_digest<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        app: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, bool>;
    /// Reads the sales channel snapshot when resolving a storefront/channel token.
    fn sales_channel<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Option<ChannelSnapshot>>;
}

static IDENTITY_SCOPE: OnceLock<Box<dyn IdentityScope>> = OnceLock::new();

/// Installs the server's identity-scope port at startup; a second installation keeps the first.
pub fn install_scope(scope: Box<dyn IdentityScope>) {
    let _ = IDENTITY_SCOPE.set(scope);
}

pub(crate) fn identity_scope() -> veyndo_core::Result<&'static dyn IdentityScope> {
    IDENTITY_SCOPE
        .get()
        .map(Box::as_ref)
        .ok_or(veyndo_core::Error(
            veyndo_core::StatusCode::INTERNAL_SERVER_ERROR,
            "Identity scope port is not installed".into(),
        ))
}
