//! Independently deployable worker roles; leases and durable receipts coordinate replicas.
use crate::foundation::App;
use crate::runtime_config;
use std::env;
use std::sync::Arc;
use veyndo_core::work_signal;
mod app_lane;
mod jobs;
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

fn select_app_lane(role: &str, value: Option<&str>) -> Option<bool> {
    match (role, value) {
        ("all", None | Some("true")) | ("app-worker", None) => Some(true),
        ("all", Some("false")) | (_, None) => Some(false),
        _ => None,
    }
}

/// Starts what `role` runs: the jobs `jobs::Job` names for it, and the app lane.
pub(crate) fn start(a: &App, role: &str, app_enabled: bool) -> Option<AppWorkers> {
    assert!(jobs::ROLES.contains(&role), "Unsupported PROCESS_ROLE");
    if role != "http" {
        work_signal::start(Arc::new(runtime_config::get().listener_url.clone()));
    }
    jobs::start(a, role);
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
