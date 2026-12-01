//! Commit-only outbox notifications eagerly evict replica caches; authoritative version probes survive missed events.
//! The same listener feeds the public response cache, which steps aside while notices cannot arrive.
use crate::runtime_config;
use serde::Deserialize;
use serde_json::Value;
use sqlx::postgres::PgListener;
use veyndo_core::document::{lenient, view};
use veyndo_core::public_reads::NOTICE_CHANNEL;

/// The shop a read invalidation names.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Notice {
    #[serde(deserialize_with = "lenient")]
    tenant: Option<String>,
}
pub(crate) fn start() {
    let public = super::public_cache::cache();
    super::public_cache::report();
    veyndo::tenant_scope::spawn(async move {
        let url = &runtime_config::get().listener_url;
        loop {
            super::reads().clear();
            public.set_listening(false);
            let connected = PgListener::connect(url).await;
            if let Ok(mut listener) = connected
                && listener
                    .listen_all(["veyndo_read_invalidation", NOTICE_CHANNEL])
                    .await
                    .is_ok()
            {
                // Entries rendered before this point may have missed notices; listening clears them.
                public.set_listening(true);
                while let Ok(Some(event)) = listener.try_recv().await {
                    if event.channel() == NOTICE_CHANNEL {
                        public.notice(event.payload());
                    } else if let Ok(v) = serde_json::from_str::<Value>(event.payload())
                        && let Some(t) = view::<Notice>(&v).tenant
                    {
                        super::reads().invalidate(&t);
                    } else {
                        super::reads().clear();
                    }
                }
            }
            // Restart clears decoded entries. No stale time window: every normal hit still probes SQL versions.
            public.set_listening(false);
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });
}
