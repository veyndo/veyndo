//! Cluster-wide tenant resource leases. DB serialization protects admission; cancellation releases the fenced lease.
use crate::{Error, Result, State, StatusCode, uid};
use std::time::Duration;
pub struct Lease {
    db: veyndo_runtime::scoped_pool::ScopedPool,
    id: Option<String>,
    heartbeat: Option<tokio::task::JoinHandle<()>>,
}
impl Lease {
    pub async fn acquire(a: &State, tenant: &str, class: &str, limit: usize) -> Result<Self> {
        Self::weighted(&a.db, tenant, class, limit, 1).await
    }
    async fn weighted(
        db: &veyndo_runtime::scoped_pool::ScopedPool,
        tenant: &str,
        class: &str,
        limit: usize,
        slots: i32,
    ) -> Result<Self> {
        veyndo_runtime::tenant_scope::scoped(veyndo_runtime::tenant_scope::Scope::System, async {
            let id = uid();
            let inserted: bool = sqlx::query_scalar!(
                r#"SELECT claim_resource_lease($1,$2,$3,$4,$5) AS "claimed!""#,
                &id,
                tenant,
                class,
                limit as i64,
                slots
            )
            .fetch_one(db)
            .await?;
            if !inserted {
                return Err(Error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Workspace concurrency limit reached across service replicas; retry shortly"
                        .into(),
                ));
            }
            Ok(Self {
                db: db.clone(),
                id: Some(id),
                heartbeat: None,
            })
        })
        .await
    }
    pub async fn connection_budget(db: &veyndo_runtime::scoped_pool::ScopedPool) -> Result<Self> {
        let config = super::config::get();
        let mut lease = Self::weighted(
            db,
            "__runtime",
            "db-connections",
            config.connection_budget as usize,
            config.process_weight() as i32,
        )
        .await?;
        let pool = db.clone();
        let id = lease.id.clone().expect("new connection lease");
        lease.heartbeat = Some(veyndo_runtime::tenant_scope::spawn(async move {
            let mut timer = tokio::time::interval(std::time::Duration::from_secs(60));
            let mut renewed = std::time::Instant::now();
            loop {
                timer.tick().await;
                let result = sqlx::query!("UPDATE resource_leases SET expires_at=now()+interval '310 seconds' WHERE id=$1 AND expires_at>now()", &id).execute(&pool).await;
                match result {
                    Ok(r) if r.rows_affected() == 1 => renewed = std::time::Instant::now(),
                    // The lease expired or was removed: another process may hold the slots now.
                    Ok(_) => budget_lost("expired"),
                    // A busy pool or a database hiccup is retried while the lease (310 s) is
                    // still valid; stopping every replica at the first timeout would turn an
                    // overload into an outage.
                    Err(error) if renewed.elapsed() < std::time::Duration::from_secs(240) => {
                        eprintln!("connection_budget_renewal_retry error={error}");
                    }
                    Err(_) => budget_lost("not renewed for 240 s"),
                }
            }
        }));
        Ok(lease)
    }

    /// Registers this process as a live HTTP replica. Its heartbeat refreshes the lease and the
    /// replica count that divides fleet-wide rate limits; release on shutdown removes it at once.
    pub async fn http_replica(db: &veyndo_runtime::scoped_pool::ScopedPool) -> Result<Self> {
        let mut lease = Self::weighted(db, "__runtime", "http-replicas", 1024, 1).await?;
        let pool = db.clone();
        let id = lease.id.clone().expect("new replica lease");
        if let Ok(count) = super::capacity::count_http_replicas(db).await {
            super::capacity::set_http_replicas(count);
        }
        lease.heartbeat = Some(veyndo_runtime::tenant_scope::spawn(async move {
            let mut timer = tokio::time::interval(std::time::Duration::from_secs(15));
            let mut ticks: u64 = 0;
            loop {
                timer.tick().await;
                // Once a minute: the hourly capacity sample, written by whichever replica comes first.
                if ticks.is_multiple_of(4)
                    && let Err(error) = super::capacity::sample_hour(&pool).await
                {
                    eprintln!("capacity_sample_failed status={}", error.0.as_u16());
                }
                ticks = ticks.wrapping_add(1);
                let refreshed = sqlx::query!("UPDATE resource_leases SET expires_at=now()+interval '60 seconds' WHERE id=$1 AND expires_at>now()", &id).execute(&pool).await;
                if !refreshed.is_ok_and(|r| r.rows_affected() == 1) {
                    // Re-register after a lost lease; the count stays at its last value meanwhile.
                    let _ = sqlx::query!("INSERT INTO resource_leases(id,tenant,class,expires_at,slots) VALUES($1,'__runtime','http-replicas',now()+interval '60 seconds',1) ON CONFLICT DO NOTHING", &id).execute(&pool).await;
                }
                if let Ok(count) = super::capacity::count_http_replicas(&pool).await {
                    super::capacity::set_http_replicas(count);
                }
            }
        }));
        Ok(lease)
    }

    /// Free the cluster slot before handing the local relay slot to a queued request.
    /// Drop still schedules cleanup if the request is cancelled or the database stalls.
    pub async fn finish_relay(mut self) {
        if tokio::time::timeout(Duration::from_millis(100), self.delete())
            .await
            .is_ok_and(|result| result.is_ok())
        {
            self.id = None;
        }
    }

    /// Await release before the Tokio runtime exits; background tasks still hold App clones.
    pub async fn release(&self) {
        if let Some(heartbeat) = &self.heartbeat {
            heartbeat.abort();
        }
        if let Err(error) = self.delete().await {
            eprintln!("Connection lease release failed; expiry will recover it: {error}");
        }
    }

    async fn delete(&self) -> std::result::Result<(), sqlx::Error> {
        veyndo_runtime::tenant_scope::scoped(veyndo_runtime::tenant_scope::Scope::System, async {
            sqlx::query!(
                "DELETE FROM resource_leases WHERE id=$1",
                self.id.as_deref()
            )
            .execute(&self.db)
            .await?;
            Ok(())
        })
        .await
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(heartbeat) = self.heartbeat.take() {
            heartbeat.abort();
        }
        let Some(id) = self.id.take() else {
            return;
        };
        let db = self.db.clone();
        // Only this UUID is released. Expiry recovers a killed process; it cannot remove a replacement lease.
        tokio::spawn(veyndo_runtime::tenant_scope::scoped(
            veyndo_runtime::tenant_scope::Scope::System,
            async move {
                let _ = sqlx::query!("DELETE FROM resource_leases WHERE id=$1", id)
                    .execute(&db)
                    .await;
            },
        ));
    }
}

/// Stops the process when its fleet connection slots can no longer be proven.
fn budget_lost(reason: &str) -> ! {
    eprintln!(
        "Database connection budget lease lost ({reason}); stopping instead of exceeding cluster capacity"
    );
    std::process::exit(1);
}
