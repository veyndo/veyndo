//! The provider-neutral shape of a purchase an agent presents: who the agent is, the delegated payment credential it hands over and the mandates that bind it; set only by protocol adapters, never read from transport headers.
use serde::{Deserialize, Serialize};

/// The kinds of agent-supplied payment credentials the payment contract knows.
pub const CREDENTIAL_KINDS: &[&str] = &[
    "shared_payment_token",
    "network_token",
    "ap2_payment_mandate",
];

/// An agent identity established by a verification scheme (for example Visa Trusted Agent Protocol).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentIdentity {
    /// The identity scheme that produced the verdict, for example `visa_tap`.
    pub scheme: String,
    /// Stable agent identifier: `<scheme>:<keyid>`.
    pub agent_id: String,
    pub key_id: String,
    /// The signature verified against a registered key, inside its time window and without replay.
    pub verified: bool,
    /// The agent's display name from the registered key, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The interaction the agent declared (`agent-browser-auth`, `agent-payer-auth`, `web-bot-auth`).
    pub tag: String,
    /// Web Bot Auth: the `Signature-Agent` key directory the verified key was found in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
}

/// The consent scopes a shopper can grant a personal agent, each explicitly.
pub const LINK_SCOPES: &[&str] = &["catalog", "cart", "purchase", "orders", "profile"];

/// A shopper's link of a personal agent to their account, as the gateway admitted it for this request; set only by the gateway after the link token and the agent identity binding were checked.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentLink {
    pub link_id: String,
    /// The registered personal agent of the shop.
    pub agent: String,
    pub agent_name: String,
    /// The customer's stable ID (never their email).
    pub customer_id: String,
    pub scopes: Vec<String>,
    /// `always`, `over_limit` or `never`.
    pub approval_mode: String,
}

impl AgentLink {
    /// The shopper granted this scope to the agent.
    pub fn grants(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }
}

/// The limits an issuer bound the credential to; checked by Core before any provider call.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CredentialConstraints {
    /// The seller the credential was issued for (the Veyndo shop or its provider account).
    pub seller: String,
    pub max_amount_minor: i64,
    pub currency: String,
    /// Unix seconds.
    pub expires_at: i64,
    pub single_use: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkout_session_id: Option<String>,
    /// The issuer stated these limits (allowance, payment mandate); false when Core derived them from the checkout and only the provider knows the real limits.
    pub declared: bool,
}

/// An agent-supplied payment credential: a Stripe Shared Payment Token, a network agentic token via a PSP or an AP2 payment mandate.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DelegatedCredential {
    pub kind: String,
    pub scheme: String,
    /// Opaque to Core; forwarded only to the provider service of the attempt.
    pub token: String,
    pub constraints: CredentialConstraints,
}

/// The AP2 mandates of a UCP purchase after Core verified the checkout mandate.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedMandates {
    /// `sha256:<hex>` of the checkout mandate as received.
    pub checkout_mandate_digest: String,
    /// The key that signed the checkout mandate (`kid` or JWK thumbprint).
    pub signer: String,
    /// Unix seconds the checkout mandate stops being valid.
    pub expires_at: i64,
    /// The checkout mandate's unique ID (`jti`), recorded once per tenant against replay.
    pub mandate_id: String,
    /// The payment mandate, forwarded to the provider as evidence; the PSP verifies it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_mandate: Option<String>,
}

/// One agent purchase as a protocol adapter presents it to checkout.
#[derive(Clone, Debug, Default)]
pub struct AgentPurchase {
    /// `acp`, `ucp` or `mcp`.
    pub protocol: &'static str,
    pub agent: Option<AgentIdentity>,
    pub credential: Option<DelegatedCredential>,
    pub mandates: Option<VerifiedMandates>,
    /// The operations graph marks the purchase operation as needing a person's approval (high risk or irreversible).
    pub operation_requires_approval: bool,
    /// The shopper's personal-agent link the purchase is made under, if any.
    pub link: Option<AgentLink>,
}

impl AgentPurchase {
    /// The agent buys without a person in the loop at the moment of payment: it pays with a credential it holds.
    pub fn autonomous(&self) -> bool {
        self.credential.is_some()
    }
    /// The identifier policy is keyed by; an unidentified agent is `unverified`.
    pub fn agent_key(&self) -> &str {
        self.agent
            .as_ref()
            .filter(|a| a.verified)
            .map_or("unverified", |a| a.agent_id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{AgentIdentity, AgentPurchase};

    #[test]
    fn only_a_verified_identity_names_the_agent() {
        let mut p = AgentPurchase {
            protocol: "acp",
            ..AgentPurchase::default()
        };
        assert_eq!(p.agent_key(), "unverified");
        p.agent = Some(AgentIdentity {
            agent_id: "visa_tap:k1".into(),
            verified: false,
            ..AgentIdentity::default()
        });
        assert_eq!(p.agent_key(), "unverified");
        p.agent.as_mut().unwrap().verified = true;
        assert_eq!(p.agent_key(), "visa_tap:k1");
        assert!(!p.autonomous());
    }
}
