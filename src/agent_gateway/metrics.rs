//! Bounded per-process counters of the personal-agent gateway for the operator metrics endpoint: signature verdicts, key-directory fetches, link admissions, OAuth steps and purchase gate outcomes. Fixed labels only; never tenants, agents, customers or tokens.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Every counted event, with its metric name and label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    SignatureVerifiedVisaTap,
    SignatureVerifiedWebBotAuth,
    SignatureUnverified,
    SignatureRefused,
    DirectoryCached,
    DirectoryFetched,
    DirectoryFailed,
    DirectoryDisabled,
    LinkAdmitted,
    LinkInvalid,
    LinkIdentityRequired,
    LinkDisabled,
    OauthAuthorized,
    OauthRefused,
    TokenIssued,
    TokenRefused,
    TokenRevoked,
    PurchaseAdmitted,
    PurchaseApprovalRequired,
    PurchaseRefused,
    PurchasePlaced,
    PurchaseReleased,
    PurchaseUncertain,
}

const ALL: [Event; 23] = [
    Event::SignatureVerifiedVisaTap,
    Event::SignatureVerifiedWebBotAuth,
    Event::SignatureUnverified,
    Event::SignatureRefused,
    Event::DirectoryCached,
    Event::DirectoryFetched,
    Event::DirectoryFailed,
    Event::DirectoryDisabled,
    Event::LinkAdmitted,
    Event::LinkInvalid,
    Event::LinkIdentityRequired,
    Event::LinkDisabled,
    Event::OauthAuthorized,
    Event::OauthRefused,
    Event::TokenIssued,
    Event::TokenRefused,
    Event::TokenRevoked,
    Event::PurchaseAdmitted,
    Event::PurchaseApprovalRequired,
    Event::PurchaseRefused,
    Event::PurchasePlaced,
    Event::PurchaseReleased,
    Event::PurchaseUncertain,
];

impl Event {
    /// The metric family and its `outcome` label.
    fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::SignatureVerifiedVisaTap => ("agent_signatures", "verified_visa_tap"),
            Self::SignatureVerifiedWebBotAuth => ("agent_signatures", "verified_web_bot_auth"),
            Self::SignatureUnverified => ("agent_signatures", "unverified"),
            Self::SignatureRefused => ("agent_signatures", "refused"),
            Self::DirectoryCached => ("agent_key_directories", "cached"),
            Self::DirectoryFetched => ("agent_key_directories", "fetched"),
            Self::DirectoryFailed => ("agent_key_directories", "failed"),
            Self::DirectoryDisabled => ("agent_key_directories", "disabled"),
            Self::LinkAdmitted => ("agent_link_requests", "admitted"),
            Self::LinkInvalid => ("agent_link_requests", "invalid_token"),
            Self::LinkIdentityRequired => ("agent_link_requests", "identity_required"),
            Self::LinkDisabled => ("agent_link_requests", "linking_disabled"),
            Self::OauthAuthorized => ("agent_link_oauth", "authorize_accepted"),
            Self::OauthRefused => ("agent_link_oauth", "authorize_refused"),
            Self::TokenIssued => ("agent_link_oauth", "token_issued"),
            Self::TokenRefused => ("agent_link_oauth", "token_refused"),
            Self::TokenRevoked => ("agent_link_oauth", "revoked"),
            Self::PurchaseAdmitted => ("agent_link_purchases", "admitted"),
            Self::PurchaseApprovalRequired => ("agent_link_purchases", "approval_required"),
            Self::PurchaseRefused => ("agent_link_purchases", "refused"),
            Self::PurchasePlaced => ("agent_link_purchases", "placed"),
            Self::PurchaseReleased => ("agent_link_purchases", "released"),
            Self::PurchaseUncertain => ("agent_link_purchases", "uncertain"),
        }
    }
}

static COUNTS: [AtomicU64; 23] = [const { AtomicU64::new(0) }; 23];

/// Counts one event.
pub(crate) fn record(event: Event) {
    if let Some(i) = ALL.iter().position(|e| *e == event) {
        COUNTS[i].fetch_add(1, Relaxed);
    }
}

/// The counters as JSON, grouped by metric family.
pub(crate) fn snapshot() -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for (i, event) in ALL.iter().enumerate() {
        let (family, outcome) = event.name();
        let entry = out.entry(family).or_insert_with(|| serde_json::json!({}));
        entry[outcome] = COUNTS[i].load(Relaxed).into();
    }
    serde_json::Value::Object(out)
}

/// The counters in the Prometheus text exposition.
pub(crate) fn prometheus() -> String {
    let mut text = String::new();
    let mut family = "";
    for (i, event) in ALL.iter().enumerate() {
        let (name, outcome) = event.name();
        if name != family {
            family = name;
            text.push_str(&format!(
                "# HELP veyndo_{name}_total Personal-agent gateway events of this process by outcome.\n# TYPE veyndo_{name}_total counter\n"
            ));
        }
        text.push_str(&format!(
            "veyndo_{name}_total{{outcome=\"{outcome}\"}} {}\n",
            COUNTS[i].load(Relaxed)
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_event_is_counted_once_under_a_fixed_label() {
        let before = snapshot();
        record(Event::LinkAdmitted);
        let after = snapshot();
        assert_eq!(
            after["agent_link_requests"]["admitted"].as_u64().unwrap(),
            before["agent_link_requests"]["admitted"].as_u64().unwrap() + 1
        );
        let names: std::collections::HashSet<_> = ALL.iter().map(|e| e.name()).collect();
        assert_eq!(names.len(), ALL.len());
        assert!(prometheus().contains("veyndo_agent_link_purchases_total{outcome=\"placed\"}"));
    }
}
