//! A running shop leaves its host with everything it owes. The source freezes it, seals its rows for the key of one target and lets go of it when the target answers; the target writes and checks it in one transaction and opens it with the code the source then names. The two installations never speak to each other: the owner carries the archive and two codes. The protocol is described in docs/managed-hosting.md.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use crate::store::move_rows as rows;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post, put};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use uuid::Uuid;
use veyndo_core::store::shop_moves::{self as moves, Move};
use veyndo_core::store::tenants;
use veyndo_core::{Error, Result, StatusCode, conflict};

mod archive;
mod arrive;
mod envelope;
mod leave;
mod operator;
mod owner;
mod pages;
mod report;
mod tables;

pub(crate) use tables::install;

/// How long a worker holds a move without renewing it, in seconds.
const LEASE: f64 = 90.0;

/// The platform key of this installation as bytes; the codes and the target key follow from it.
fn platform_key() -> Result<Vec<u8>> {
    let raw = crate::glass_ops::require_secret_env("PLATFORM_SECRET_KEY")?;
    let digits = raw.as_bytes();
    if digits.len() != 64 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "PLATFORM_SECRET_KEY must contain 64 hexadecimal characters".into(),
        ));
    }
    Ok((0..64)
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(&raw[i..i + 2], 16).ok())
        .collect())
}

/// The key that opens archives sealed for this installation.
fn target_key() -> Result<envelope::TargetKey> {
    Ok(envelope::TargetKey::of(&platform_key()?))
}

/// The status of a live shop under an update lock; nothing for an unknown shop and for a test environment.
async fn shop_status(conn: &mut sqlx::PgConnection, shop: &str) -> Result<Option<String>> {
    Ok(tenants::live_status_locked(conn, shop)
        .await?
        .map(|s| s.status))
}

async fn set_shop_status(conn: &mut sqlx::PgConnection, shop: &str, status: &str) -> Result<()> {
    tenants::set_status(conn, shop, status).await
}

/// An entry in the journal of the operator, which outlives the shop.
async fn audit(
    conn: &mut sqlx::PgConnection,
    actor: &str,
    action: &str,
    shop: &str,
    data: &serde_json::Value,
) -> Result<()> {
    veyndo_shop::store::operator_control::audit(conn, actor, action, shop, data).await
}

/// The worker's hold on one move. A second process may take it over once it is no longer renewed.
struct Holder {
    lost: Arc<AtomicBool>,
    renewing: tokio::task::JoinHandle<()>,
}

impl Holder {
    fn new(a: &App, m: &Move, lease: Uuid) -> Self {
        let lost = Arc::new(AtomicBool::new(false));
        let (a, held, flag) = (a.clone(), m.clone(), lost.clone());
        let renewing = veyndo::tenant_scope::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(20)).await;
                let kept = async {
                    let mut tx = a.db.begin_privileged().await?;
                    let kept = moves::hold(&mut tx, &held, lease, LEASE).await?;
                    tx.commit().await?;
                    Ok::<bool, Error>(kept)
                }
                .await;
                if matches!(kept, Ok(false)) {
                    flag.store(true, Ordering::Relaxed);
                    return;
                }
            }
        });
        Self { lost, renewing }
    }
    /// Stops work somebody else has taken over or taken back.
    fn still(&self) -> Result<()> {
        if self.lost.load(Ordering::Relaxed) {
            return Err(conflict("The move was taken back or taken over"));
        }
        Ok(())
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        self.renewing.abort();
    }
}

/// Removes every row of these shops from this database and returns how many each table held. Fails when one is left. A shop and its test environments go together, because rows of the one name the other.
async fn empty(
    a: &App,
    tx: &mut sqlx::PgConnection,
    shops: &[String],
    holder: Option<&Holder>,
) -> Result<BTreeMap<String, i64>> {
    let mut held = BTreeMap::from([("tenants".to_owned(), shops.len() as i64)]);
    rows::defer_references(tx).await?;
    let order: Vec<String> = tables::emptying(tx)
        .await?
        .into_iter()
        .filter(|t| t != "tenants")
        .collect();
    for shop in shops {
        veyndo_identity::store::sessions::end_of_shop(tx, shop).await?;
        for table in &order {
            let rows = rows::count(tx, shop, table, &tables::reach(table)).await?;
            if rows > 0 {
                *held.entry(table.clone()).or_default() += rows;
            }
        }
    }
    // Removing a row can make another one, such as an entry in the history of the shop, so the tables are emptied until none gives a row back.
    let mut again = true;
    while again {
        again = false;
        for table in &order {
            if let Some(holder) = holder {
                holder.still()?;
            }
            a.db.renew_privileged(tx).await?;
            for shop in shops {
                again |= rows::clear(tx, shop, table, &tables::reach(table)).await? > 0;
            }
        }
    }
    rows::check_references(tx).await?;
    for shop in shops {
        for table in &order {
            let left = rows::count(tx, shop, table, &tables::reach(table)).await?;
            if left > 0 {
                return Err(conflict(&format!(
                    "{table} still holds {left} rows of {shop}"
                )));
            }
        }
        rows::clear(tx, shop, "tenants", &rows::Reach::default()).await?;
    }
    Ok(held)
}

/// Takes one move one step further; `false` when nothing was due.
pub(crate) async fn work_once(a: &App) -> Result<bool> {
    let lease = Uuid::new_v4();
    let mut tx = a.db.begin_privileged().await?;
    let claimed = moves::claim(&mut tx, lease, LEASE).await?;
    tx.commit().await?;
    let Some(m) = claimed else {
        return Ok(false);
    };
    let holder = Holder::new(a, &m, lease);
    let done = step(a, &m, &holder).await;
    drop(holder);
    let mut tx = a.db.begin_privileged().await?;
    match done {
        Ok(true) => {}
        Ok(false) => moves::later(&mut tx, &m, lease, 1.0, None).await?,
        // The database or a store beside it was not there: the same step again, and later each time.
        Err(e) if e.0.is_server_error() && m.attempts < 5 => {
            let wait = f64::from(2 << m.attempts);
            moves::later(&mut tx, &m, lease, wait, Some(&e.1)).await?;
        }
        Err(e) => {
            // Letting go and deleting cannot be refused any more; a person has to look at the reason.
            let next = match m.state.as_str() {
                "checking" => "refused",
                "freezing" | "packing" => "failed",
                _ => {
                    moves::later(&mut tx, &m, lease, 3600.0, Some(&e.1)).await?;
                    tx.commit().await?;
                    return Ok(true);
                }
            };
            if next == "refused" {
                moves::drop_parts(&mut tx, &m).await?;
            }
            moves::advance(&mut tx, &m, next, Some(&e.1)).await?;
        }
    }
    tx.commit().await?;
    Ok(true)
}

/// `true` when the step put the move into its next state itself.
async fn step(a: &App, m: &Move, holder: &Holder) -> Result<bool> {
    match m.state.as_str() {
        "freezing" => leave::freeze(a, m).await,
        "packing" => leave::pack(a, m, holder).await.map(|()| true),
        "confirmed" => {
            let mut tx = a.db.begin_privileged().await?;
            moves::advance(&mut tx, m, "deleting", None).await?;
            tx.commit().await?;
            Ok(true)
        }
        "deleting" => leave::delete(a, m, holder).await.map(|()| true),
        "checking" => arrive::arrive(a, m, holder).await.map(|()| true),
        _ => Ok(true),
    }
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/shop-moves",
            &[("GET", "settings.read"), ("POST", "settings.write")],
            get(owner::list).post(owner::start),
        )
        .secure_route(
            "/api/shop-moves/pages",
            &[("POST", "settings.write")],
            post(pages::rebuild),
        )
        .secure_route(
            "/api/shop-moves/{id}/archive",
            &[("GET", "settings.write")],
            get(owner::download),
        )
        .secure_route(
            "/api/shop-moves/{id}/cancel",
            &[("POST", "settings.write")],
            post(owner::cancel),
        )
        .secure_route(
            "/api/shop-moves/{id}/confirm",
            &[("POST", "settings.write")],
            post(owner::confirm),
        )
        .secure_route(
            "/api/platform/shop-moves",
            &[("GET", "platform"), ("POST", "platform")],
            get(operator::list).post(operator::announce),
        )
        .secure_route(
            "/api/platform/shop-moves/{shop}/{id}/pieces/{seq}",
            &[("PUT", "platform")],
            put(operator::receive).layer(DefaultBodyLimit::max(leave::PART)),
        )
        .secure_route(
            "/api/platform/shop-moves/{shop}/{id}/check",
            &[("POST", "platform")],
            post(operator::check),
        )
        .secure_route(
            "/api/platform/shop-moves/{shop}/{id}/open",
            &[("POST", "platform")],
            post(operator::open),
        )
        .secure_route(
            "/api/platform/shop-moves/{shop}/{id}/discard",
            &[("POST", "platform")],
            post(operator::discard),
        )
}
