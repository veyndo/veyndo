//! Independently deployable worker roles; leases and durable receipts coordinate replicas.
use crate::foundation::App;
use crate::ports::orders_kernel::buyer_names;
use crate::{agent_runs, assets, cognition, outbox, payments, runtime_config, translations};
use std::env;
use std::sync::Arc;
use veyndo_core::work_signal;
mod app_lane;
pub(crate) use app_lane::AppWorkers;

pub(crate) fn app_enabled(role: &str) -> bool {
    let value = env::var_os("APP_WORKER_ENABLED").map(|value| {
        value
            .into_string()
            .expect("APP_WORKER_ENABLED must be UTF-8")
    });
    select_app_lane(role, value.as_deref())
        .expect("APP_WORKER_ENABLED accepts true or false only with PROCESS_ROLE=all")
}

/// Memory-worker projections: the storefront listing, product feeds, the overview order totals
/// and the compaction of completed carts.
fn start_projections(a: &App) {
    if crate::project::process_includes("catalog") {
        // The storefront listing projection follows committed product changes and order sales.
        let listing = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut ticks = work_signal::subscribe();
            loop {
                ticks.tick().await;
                match veyndo_catalog::service::listing::work_once(&listing.core).await {
                    Ok(worked) => ticks.worked(worked),
                    Err(e) => eprintln!("listing worker status={}", e.0.as_u16()),
                }
            }
        });
        // Product feeds follow the same committed product changes, then map, publish and diagnose
        // through the surface apps.
        let feeds = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut ticks = work_signal::subscribe();
            loop {
                ticks.tick().await;
                match veyndo_catalog::service::feeds::work_once(&feeds.core).await {
                    Ok(worked) => ticks.worked(worked),
                    Err(e) => eprintln!("feed worker status={}", e.0.as_u16()),
                }
            }
        });
    }
    if crate::project::process_includes("orders") {
        let projector = a.clone();
        tokio::spawn(veyndo::tenant_scope::scoped(
            veyndo::tenant_scope::Scope::System,
            async move {
                let mut ticks = work_signal::subscribe();
                loop {
                    ticks.tick().await;
                    match veyndo_orders::service::order_totals::once(&projector).await {
                        Ok(worked) => ticks.worked(worked),
                        Err(e) => eprintln!("order totals projection status={}", e.0.as_u16()),
                    }
                }
            },
        ));
    }
    if crate::project::process_includes("orders") {
        // Agreements of an earlier release that name their buyer in words get the buyer's reference. An older
        // process can still write such words while a release is rolled out, so the pass runs again once a day.
        let keeper = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut position = buyer_names::Position::default();
            loop {
                let wait = match buyer_names::once(&keeper.db, position.clone()).await {
                    Ok(Some(next)) => {
                        position = next;
                        std::time::Duration::from_millis(200)
                    }
                    Ok(None) => {
                        position = buyer_names::Position::default();
                        std::time::Duration::from_secs(24 * 60 * 60)
                    }
                    Err(e) => {
                        eprintln!("buyer references status={}", e.0.as_u16());
                        std::time::Duration::from_secs(60)
                    }
                };
                tokio::time::sleep(wait).await;
            }
        });
    }
    if crate::project::process_includes("checkout") {
        // Completed carts drop their order copy in bounded batches (the order row keeps it); the
        // cursor restarts from the oldest cart after an idle pause or a restart.
        let compactor = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut cursor: Option<String> = None;
            loop {
                match veyndo_checkout::store::carts::compact_completed(
                    &compactor,
                    cursor.as_deref(),
                    500,
                )
                .await
                {
                    Ok((500, last)) => cursor = last,
                    Ok(_) => {
                        cursor = None;
                        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    }
                    Err(e) => {
                        eprintln!("cart compaction status={}", e.0.as_u16());
                        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    }
                }
            }
        });
    }
}

fn select_app_lane(role: &str, value: Option<&str>) -> Option<bool> {
    match (role, value) {
        ("all", None | Some("true")) | ("app-worker", None) => Some(true),
        ("all", Some("false")) | (_, None) => Some(false),
        _ => None,
    }
}

pub(crate) fn start(a: &App, role: &str, app_enabled: bool) -> Option<AppWorkers> {
    assert!(
        [
            "all",
            "http",
            "memory-worker",
            "payment-worker",
            "app-worker",
            "translation-worker",
            "media-worker",
            "agent-worker"
        ]
        .contains(&role),
        "Unsupported PROCESS_ROLE"
    );
    if role != "http" {
        work_signal::start(Arc::new(runtime_config::get().listener_url.clone()));
    }
    if ["all", "agent-worker"].contains(&role) && crate::project::process_includes("intelligence") {
        for _ in 0..2 {
            let worker = a.clone();
            veyndo::tenant_scope::spawn(async move {
                let mut ticks = work_signal::subscribe();
                loop {
                    ticks.tick().await;
                    match agent_runs::once(&worker).await {
                        Ok(worked) => ticks.worked(worked),
                        Err(e) => eprintln!("agent worker status={}", e.0.as_u16()),
                    }
                    // The autopilot guard shares this lane; it rate-limits itself per process.
                    if let Err(e) = cognition::autonomy_revert::guard_once(&worker).await {
                        eprintln!("autopilot guard status={}", e.0.as_u16());
                    }
                    if let Err(e) = cognition::experiments::auto_once(&worker).await {
                        eprintln!("experiment automation status={}", e.0.as_u16());
                    }
                }
            });
        }
    }
    if ["all", "translation-worker"].contains(&role) && crate::project::process_includes("catalog")
    {
        let worker = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut ticks = work_signal::subscribe();
            loop {
                ticks.tick().await;
                match translations::once(&worker).await {
                    Ok(worked) => ticks.worked(worked),
                    Err(e) => eprintln!("translation worker: {}", e.1),
                }
            }
        });
    }
    if ["all", "translation-worker"].contains(&role) && crate::project::process_includes("studio") {
        // Staged catalogue imports share the catalogue lane: one bounded batch per step, shops in turn.
        for _ in 0..2 {
            let worker = a.clone();
            veyndo::tenant_scope::spawn(async move {
                let mut ticks = work_signal::subscribe();
                loop {
                    ticks.tick().await;
                    match veyndo_studio::service::catalog_import::once(&worker).await {
                        Ok(worked) => ticks.worked(worked),
                        Err(e) => eprintln!("catalog import worker: {}", e.1),
                    }
                    // Bulk exports advance on the same lane, one bounded batch per step.
                    match veyndo_studio::service::bulk_export::once(&worker).await {
                        Ok(worked) => ticks.worked(worked),
                        Err(e) => eprintln!("bulk export worker: {}", e.1),
                    }
                }
            });
        }
    }
    if ["all", "media-worker"].contains(&role) && crate::project::process_includes("catalog") {
        let worker = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut ticks = work_signal::subscribe();
            loop {
                ticks.tick().await;
                match assets::image_once(&worker).await {
                    Ok(worked) => ticks.worked(worked),
                    Err(e) => eprintln!("image worker: {}", e.1),
                }
            }
        });
    }
    if ["all", "http"].contains(&role) {
        let worker = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut ticks = tokio::time::interval(std::time::Duration::from_secs(1));
            loop {
                ticks.tick().await;
                worker.metrics.flush(&worker.db).await;
            }
        });
    }
    if ["all", "memory-worker"].contains(&role) {
        if crate::project::process_includes("intelligence") {
            let indexer = a.clone();
            veyndo::tenant_scope::spawn(async move {
                let mut ticks = work_signal::subscribe();
                loop {
                    ticks.tick().await;
                    match cognition::indexing::index_once(&indexer).await {
                        Ok(worked) => ticks.worked(worked),
                        Err(e) => eprintln!("embedding worker status={}", e.0.as_u16()),
                    }
                }
            });
        }
        start_projections(a);
        if crate::project::process_includes("marketing") || crate::project::process_includes("apps")
        {
            for subscriber in outbox::SUBSCRIBERS {
                let worker = a.clone();
                veyndo::tenant_scope::spawn(async move {
                    let mut ticks = work_signal::subscribe();
                    loop {
                        ticks.tick().await;
                        match outbox::consume_subscriber(&worker, subscriber).await {
                            Ok(worked) => ticks.worked(worked),
                            Err(e) => {
                                eprintln!("outbox subscriber={subscriber} status={}", e.0.as_u16())
                            }
                        }
                    }
                });
            }
        }
    }

    if ["all", "payment-worker"].contains(&role) && crate::project::process_includes("payments") {
        let worker = a.clone();
        veyndo::tenant_scope::spawn(async move {
            let mut ticks = work_signal::subscribe();
            loop {
                ticks.tick().await;
                match payments::payment_once(&worker).await {
                    Ok(worked) => ticks.worked(worked),
                    Err(e) => eprintln!("payment worker: {}", e.1),
                }
            }
        });
    }
    let app_lane = app_enabled && crate::project::process_includes("apps");
    if matches!(role, "all" | "app-worker") {
        println!("app_worker_enabled={app_lane} process_role={role}");
    }
    app_lane.then(|| AppWorkers::start(a))
}

#[cfg(test)]
mod tests {
    use super::select_app_lane;

    #[test]
    fn only_the_combined_role_can_disable_its_app_lane() {
        assert_eq!(select_app_lane("all", None), Some(true));
        assert_eq!(select_app_lane("all", Some("true")), Some(true));
        assert_eq!(select_app_lane("all", Some("false")), Some(false));
        assert_eq!(select_app_lane("all", Some("typo")), None);
        assert_eq!(select_app_lane("app-worker", None), Some(true));
        assert_eq!(select_app_lane("app-worker", Some("false")), None);
        assert_eq!(select_app_lane("http", None), Some(false));
        assert_eq!(select_app_lane("http", Some("true")), None);
    }
}
