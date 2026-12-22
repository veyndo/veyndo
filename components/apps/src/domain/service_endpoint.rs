//! The two endpoints an operator may configure for one app service: the live one of a live shop and an optional `sandbox` one for its private stages. Neither ever stands in for the other.
use crate::domain::approval::{approved, canonical_digest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::document::{lenient, view};

/// Who a service call is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// A live shop, its customers and its data.
    Live,
    /// A private stage or personal preview of a live shop.
    Stage,
}
impl Audience {
    /// The audience of a shop that has (`true`) or has no live parent.
    pub fn of(stage: bool) -> Self {
        if stage { Self::Stage } else { Self::Live }
    }
}

/// One endpoint as the operator configured it, typed as it is read.
#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Endpoint {
    #[serde(deserialize_with = "lenient")]
    pub url: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub token: Option<String>,
    /// Test values for the declared settings of the app; read for a sandbox endpoint only.
    pub settings: Value,
}

/// The stage endpoint inside the operator's entry of one app service.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Entry {
    sandbox: Value,
}

/// The operator's entry of an app for one audience; null when there is none. A missing stage entry is never
/// replaced by the live one.
pub fn entry(services: &Value, app: &str, audience: Audience) -> Value {
    let service = &services[app];
    match audience {
        Audience::Live => service.clone(),
        Audience::Stage => view::<Entry>(service).sandbox,
    }
}

/// Address, credential and test settings of an entry.
pub fn endpoint(entry: &Value) -> Endpoint {
    view(entry)
}

/// Whether an endpoint is configured and whether it accepts exactly this package.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Status {
    pub configured: bool,
    pub approved: bool,
}

/// What an operator prepared for a package, without addresses or credentials. `digest` is the value to pin.
#[derive(Serialize)]
pub struct Report {
    pub digest: String,
    pub live: Status,
    pub sandbox: Status,
}

/// The endpoints of a service package; `None` for a package that calls no service.
pub fn report(m: &Manifest, services: &Value) -> Option<Report> {
    let status = |audience| {
        let entry = entry(services, &m.id, audience);
        let configured = endpoint(&entry).url.is_some();
        Status {
            configured,
            approved: configured && approved(m, &entry),
        }
    };
    (m.runtime == "service" && m.permissions.iter().any(|p| p == "service.call")).then(|| Report {
        digest: canonical_digest(m),
        live: status(Audience::Live),
        sandbox: status(Audience::Stage),
    })
}

/// Why the sandbox endpoint of an entry cannot be used, checked once at startup. A sandbox that shares the live
/// credential could act on live accounts, so it needs its own.
pub fn sandbox_fault(service: &Value, admitted: impl Fn(&str) -> bool) -> Option<&'static str> {
    let sandbox = view::<Entry>(service).sandbox;
    if sandbox.is_null() {
        return None;
    }
    let (live, sandbox) = (endpoint(service), endpoint(&sandbox));
    if !sandbox.url.as_deref().is_some_and(admitted) {
        return Some("App sandbox service origin not approved");
    }
    if sandbox.token.as_deref().unwrap_or_default().is_empty() || sandbox.token == live.token {
        return Some("App sandbox service requires its own token");
    }
    (!sandbox.settings.is_null() && !sandbox.settings.is_object())
        .then_some("App sandbox service settings must be an object")
}

#[cfg(test)]
mod tests {
    use super::{Audience, endpoint, entry, report, sandbox_fault};
    use crate::domain::approval::{canonical_digest, installation};
    use serde_json::{Value, json};
    use veyndo_app_model::manifest::Manifest;

    fn package() -> Manifest {
        serde_json::from_str(include_str!(
            "../../../../extensions/apps/assistant-examples/integration.json"
        ))
        .unwrap()
    }
    fn services(live: &[&str], sandbox: &[&str]) -> Value {
        json!({"example_integration":{"url":"https://live.example","token":"live","approvedDigests":live,
            "sandbox":{"url":"https://test.example","token":"test","approvedDigests":sandbox}}})
    }

    #[test]
    fn a_stage_without_its_own_endpoint_gets_none() {
        let only_live = json!({"app":{"url":"https://live.example","token":"live"}});
        assert_eq!(entry(&only_live, "app", Audience::Stage), Value::Null);
        let none = endpoint(&entry(&only_live, "app", Audience::Stage));
        assert!(none.url.is_none() && none.token.is_none());
        let both = services(&[], &[]);
        for (audience, url, token) in [
            (Audience::Live, "https://live.example", "live"),
            (Audience::Stage, "https://test.example", "test"),
        ] {
            let found = endpoint(&entry(&both, "example_integration", audience));
            assert_eq!(found.url.as_deref(), Some(url));
            assert_eq!(found.token.as_deref(), Some(token));
        }
    }

    #[test]
    fn each_endpoint_accepts_only_its_own_pins() {
        let m = package();
        let digest = canonical_digest(&m);
        for (live, sandbox) in [(true, false), (false, true), (false, false), (true, true)] {
            let pins = |yes: bool| if yes { vec![digest.as_str()] } else { vec![] };
            let services = services(&pins(live), &pins(sandbox));
            let found = report(&m, &services).unwrap();
            assert_eq!(found.digest, digest);
            assert_eq!(
                (found.live.approved, found.sandbox.approved),
                (live, sandbox)
            );
            assert!(found.live.configured && found.sandbox.configured);
            // A stage may hold what either side accepts; a live shop only what the live side accepts.
            assert_eq!(installation(&m, &services, Audience::Live).is_ok(), live);
            assert_eq!(
                installation(&m, &services, Audience::Stage).is_ok(),
                live || sandbox
            );
        }
        let mut native = m;
        native.runtime = "declarative".into();
        assert!(report(&native, &json!({})).is_none());
    }

    #[test]
    fn an_unusable_sandbox_stops_the_start() {
        let admitted = |url: &str| url.starts_with("https://");
        assert_eq!(
            sandbox_fault(&json!({"url":"https://live.example"}), admitted),
            None
        );
        let fault = |sandbox: Value| {
            sandbox_fault(
                &json!({"url":"https://live.example","token":"live","sandbox":sandbox}),
                admitted,
            )
        };
        assert_eq!(
            fault(json!({"url":"https://test.example","token":"test"})),
            None
        );
        for broken in [
            json!({"token":"test"}),
            json!({"url":"http://test.example","token":"test"}),
            json!({"url":"https://test.example"}),
            json!({"url":"https://test.example","token":"live"}),
            json!({"url":"https://test.example","token":"test","settings":[]}),
            json!(true),
        ] {
            assert!(fault(broken.clone()).is_some(), "{broken}");
        }
    }
}
