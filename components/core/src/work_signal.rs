//! One dedicated LISTEN connection per worker process. Commit notifications are hints; polling repairs lost hints.
use std::sync::{Arc, OnceLock};
use tokio::sync::{Semaphore, SemaphorePermit, broadcast};
static SIGNAL: OnceLock<broadcast::Sender<()>> = OnceLock::new();
static WORKER_SLOTS: OnceLock<Semaphore> = OnceLock::new();

fn worker_slots() -> &'static Semaphore {
    WORKER_SLOTS.get_or_init(|| {
        // Reserve primary pool connections for HTTP traffic by capping concurrent background workers.
        let pool_max = crate::store::config::get().pool_max as usize;
        let permits = (pool_max / 2).clamp(1, 8);
        Semaphore::new(permits)
    })
}

pub struct Wakeup {
    rx: broadcast::Receiver<()>,
    fast_until: std::time::Instant,
    active_slot: Option<SemaphorePermit<'static>>,
}
pub fn subscribe() -> Wakeup {
    let sender = SIGNAL.get_or_init(|| broadcast::channel(64).0);
    Wakeup {
        rx: sender.subscribe(),
        fast_until: std::time::Instant::now(),
        active_slot: None,
    }
}
impl Wakeup {
    pub fn worked(&mut self, worked: bool) {
        self.active_slot = None;
        if worked {
            self.fast_until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        }
    }
    pub async fn tick(&mut self) {
        self.active_slot = None;
        let delay = if std::time::Instant::now() < self.fast_until {
            250
        } else {
            5000
        };
        tokio::select! {
            _=tokio::time::sleep(std::time::Duration::from_millis(delay))=>{},
            _=self.rx.recv()=>{self.fast_until=std::time::Instant::now()+std::time::Duration::from_secs(10);},
        }
        self.active_slot = worker_slots().acquire().await.ok();
    }
}
pub fn start(db_url: Arc<String>) {
    let sender = SIGNAL.get_or_init(|| broadcast::channel(64).0).clone();
    veyndo_runtime::tenant_scope::spawn(async move {
        loop {
            let result = async {
                let mut listener = sqlx::postgres::PgListener::connect(&db_url).await?;
                listener.listen("veyndo_work_ready").await?;
                // Drain preexisting jobs on startup/reconnection, before relying on commit hints.
                let _ = sender.send(());
                loop {
                    listener.recv().await?;
                    let _ = sender.send(());
                }
                #[allow(unreachable_code)]
                Ok::<(), sqlx::Error>(())
            }
            .await;
            if result.is_err() {
                eprintln!("worker_notifications_unavailable: bounded polling continues");
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    });
}
