//! Every background job of the server with the one worker role that runs it. `all` runs each of them in one process; with
//! separate processes a job runs in its role and nowhere else, so each role has to be deployed.
use crate::foundation::App;
use crate::ports::orders_kernel::buyer_names;
use crate::{agent_runs, assets, cognition, currencies, outbox, payments, translations};
use veyndo_core::work_signal;
use veyndo_intelligence::knowledge;

/// The roles a process can take. `all` does everything; `http` answers requests.
pub(super) const ROLES: [&str; 8] = [
    "all",
    "http",
    "memory-worker",
    "payment-worker",
    "app-worker",
    "translation-worker",
    "media-worker",
    "agent-worker",
];

/// One background job. A new one gets its role, its component and its start here; the app lane has its own switch and
/// is started by `workers::start` in `app-worker`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Job {
    AgentRuns,
    LimitGuards,
    Translations,
    CatalogTransfers,
    PricesAndRates,
    Images,
    RequestMetrics,
    ShopMoves,
    Embeddings,
    VectorWrites,
    Listing,
    Feeds,
    OrderTotals,
    DueWork,
    EndedHolds,
    BuyerReferences,
    CompletedCarts,
    EventDelivery,
    Payments,
}

impl Job {
    pub(super) const ALL: [Job; 19] = [
        Job::AgentRuns,
        Job::LimitGuards,
        Job::Translations,
        Job::CatalogTransfers,
        Job::PricesAndRates,
        Job::Images,
        Job::RequestMetrics,
        Job::ShopMoves,
        Job::Embeddings,
        Job::VectorWrites,
        Job::Listing,
        Job::Feeds,
        Job::OrderTotals,
        Job::DueWork,
        Job::EndedHolds,
        Job::BuyerReferences,
        Job::CompletedCarts,
        Job::EventDelivery,
        Job::Payments,
    ];

    /// The role that runs the job besides `all`.
    pub(super) fn role(self) -> &'static str {
        match self {
            Job::AgentRuns | Job::LimitGuards => "agent-worker",
            // The catalogue lane: whatever changes many products of a shop in bounded batches.
            Job::Translations | Job::CatalogTransfers | Job::PricesAndRates => "translation-worker",
            Job::Images => "media-worker",
            Job::RequestMetrics => "http",
            Job::Payments => "payment-worker",
            Job::ShopMoves
            | Job::Embeddings
            | Job::VectorWrites
            | Job::Listing
            | Job::Feeds
            | Job::OrderTotals
            | Job::DueWork
            | Job::EndedHolds
            | Job::BuyerReferences
            | Job::CompletedCarts
            | Job::EventDelivery => "memory-worker",
        }
    }

    pub(super) fn runs_in(self, role: &str) -> bool {
        role == "all" || role == self.role()
    }

    /// Whether this composition of the server has what the job works for.
    fn included(self) -> bool {
        let has = crate::project::process_includes;
        match self {
            Job::RequestMetrics | Job::ShopMoves => true,
            Job::AgentRuns | Job::LimitGuards | Job::Embeddings | Job::VectorWrites => {
                has("intelligence")
            }
            Job::Translations | Job::Images | Job::Listing | Job::Feeds => has("catalog"),
            Job::CatalogTransfers => has("studio"),
            Job::PricesAndRates => has("pricing"),
            Job::OrderTotals | Job::DueWork | Job::BuyerReferences => has("orders"),
            Job::EndedHolds => has("inventory"),
            Job::CompletedCarts => has("checkout"),
            Job::EventDelivery => has("marketing") || has("apps"),
            Job::Payments => has("payments"),
        }
    }

    fn start(self, a: &App) {
        match self {
            Job::AgentRuns => run_agents(a),
            Job::LimitGuards => guard_limits(a.clone()),
            Job::Translations => translate(a),
            Job::CatalogTransfers => transfer_catalogs(a),
            Job::PricesAndRates => currencies::worker(a),
            Job::Images => render_images(a),
            Job::RequestMetrics => store_metrics(a),
            Job::ShopMoves => move_shops(a.clone()),
            Job::Embeddings => embed(a),
            Job::VectorWrites => knowledge::vectors::start(a.db.clone()),
            Job::Listing => project_listing(a),
            Job::Feeds => build_feeds(a),
            Job::OrderTotals => sum_orders(a),
            Job::DueWork => do_due_work(a),
            Job::EndedHolds => release_holds(a),
            Job::BuyerReferences => name_buyers(a),
            Job::CompletedCarts => compact_carts(a),
            Job::EventDelivery => deliver_events(a),
            Job::Payments => settle_payments(a),
        }
    }
}

/// Starts the jobs of a role.
pub(super) fn start(a: &App, role: &str) {
    for job in Job::ALL {
        if job.runs_in(role) && job.included() {
            job.start(a);
        }
    }
}

fn run_agents(a: &App) {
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
            }
        });
    }
}

/// Judges the limits of the autopilot and of experiments. They are safety rules, so their lane waits for no agent run
/// and for no slot the runs share. Both guards rate-limit themselves per process and use one connection at a time.
fn guard_limits(a: App) {
    veyndo::tenant_scope::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            if let Err(e) = cognition::autonomy_revert::guard_once(&a).await {
                eprintln!("autopilot guard status={}", e.0.as_u16());
            }
            if let Err(e) = cognition::experiments::auto_once(&a).await {
                eprintln!("experiment automation status={}", e.0.as_u16());
            }
        }
    });
}

fn translate(a: &App) {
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

fn transfer_catalogs(a: &App) {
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

fn render_images(a: &App) {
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

fn store_metrics(a: &App) {
    let worker = a.clone();
    veyndo::tenant_scope::spawn(async move {
        let mut ticks = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            ticks.tick().await;
            worker.metrics.flush(&worker.db).await;
        }
    });
}

/// Shops on the move: freeze, pack, check what arrives, and delete the last copy, one step after the other.
fn move_shops(a: App) {
    veyndo::tenant_scope::spawn(async move {
        let mut ticks = work_signal::subscribe();
        loop {
            ticks.tick().await;
            match crate::relocation::work_once(&a).await {
                Ok(worked) => ticks.worked(worked),
                Err(e) => eprintln!("shop moves status={}", e.0.as_u16()),
            }
        }
    });
}

fn embed(a: &App) {
    let indexer = a.clone();
    veyndo::tenant_scope::spawn(async move {
        let mut ticks = work_signal::subscribe();
        loop {
            ticks.tick().await;
            match cognition::indexing::index_once(&indexer).await {
                Ok(worked) => ticks.worked(worked),
                Err(e) => eprintln!("embedding worker status={}", e.0.as_u16()),
            }
            match crate::sharing::index::once(&indexer).await {
                Ok(worked) => ticks.worked(worked),
                Err(e) => eprintln!("shared capability index status={}", e.0.as_u16()),
            }
        }
    });
}

fn project_listing(a: &App) {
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
}

fn build_feeds(a: &App) {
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

fn sum_orders(a: &App) {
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

fn do_due_work(a: &App) {
    // Billing periods that are over are closed and late obligations marked, one shop after the other.
    let due = a.clone();
    veyndo::tenant_scope::spawn(async move {
        let mut ticks = work_signal::subscribe();
        let mut turns = crate::modular_commerce::due::Turns::default();
        loop {
            ticks.tick().await;
            match turns.once(&due).await {
                Ok(worked) => ticks.worked(worked),
                Err(e) => eprintln!("due work status={}", e.0.as_u16()),
            }
        }
    });
}

fn release_holds(a: &App) {
    // A hold that is over counts for nobody already; this frees it in the kernel as well.
    let holds = a.clone();
    veyndo::tenant_scope::spawn(async move {
        loop {
            let more = crate::modular_commerce::holds::release_ended_once(&holds, None)
                .await
                .unwrap_or_else(|e| {
                    eprintln!("ended holds status={}", e.0.as_u16());
                    false
                });
            if !more {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            }
        }
    });
}

fn name_buyers(a: &App) {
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

fn compact_carts(a: &App) {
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

fn deliver_events(a: &App) {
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

fn settle_payments(a: &App) {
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

#[cfg(test)]
mod tests {
    use super::{Job, ROLES};

    #[test]
    fn every_background_job_runs_in_exactly_one_role_of_its_own() {
        for job in Job::ALL {
            let own: Vec<_> = ROLES
                .into_iter()
                .filter(|role| *role != "all" && job.runs_in(role))
                .collect();
            assert_eq!(own, [job.role()], "{job:?}");
            assert!(job.runs_in("all"), "{job:?}");
        }
        for (at, job) in Job::ALL.iter().enumerate() {
            assert!(!Job::ALL[..at].contains(job), "{job:?} is listed twice");
        }
        // The app lane alone makes up `app-worker`.
        for role in ROLES.into_iter().filter(|role| *role != "app-worker") {
            assert!(Job::ALL.iter().any(|job| job.runs_in(role)), "{role}");
        }
    }
}
