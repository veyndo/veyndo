//! Separated economic party, acting actor, delegation and commercial scope contracts (B01).
use crate::{Result, bad};
use serde::{Deserialize, Serialize};

/// Origins of the shop's own buyers.
const ACCOUNTS: &str = "customers";
const COMPANIES: &str = "b2b";
const CARTS: &str = "carts";

/// Economic party owning rights and obligations in a transaction, native or external.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartyRef {
    pub tenant: String,
    pub kind: PartyKind,
    /// Origin namespace, e.g. `"customers"`, `"b2b"`, or `"external:fleet-app"`.
    pub source: String,
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartyKind {
    Person,
    Organization,
    Provider,
    External,
}

impl PartyRef {
    /// A customer account of the shop.
    pub fn account(tenant: &str, id: &str) -> Self {
        Self {
            tenant: tenant.into(),
            kind: PartyKind::Person,
            source: ACCOUNTS.into(),
            id: id.into(),
        }
    }

    /// A company customer; its employees act for it.
    pub fn company(tenant: &str, id: &str) -> Self {
        Self {
            tenant: tenant.into(),
            kind: PartyKind::Organization,
            source: COMPANIES.into(),
            id: id.into(),
        }
    }

    /// A buyer without an account: whoever holds the token of this cart.
    pub fn cart(tenant: &str, id: &str) -> Self {
        Self {
            tenant: tenant.into(),
            kind: PartyKind::Person,
            source: CARTS.into(),
            id: id.into(),
        }
    }

    /// The buyer the server recorded for a purchase: the company it was made for, else the account, else the cart.
    pub fn buyer(
        tenant: &str,
        company: Option<&str>,
        account: Option<&str>,
        cart: Option<&str>,
    ) -> Option<Self> {
        let known = |id: &&str| !id.trim().is_empty();
        company
            .filter(known)
            .map(|id| Self::company(tenant, id))
            .or(account.filter(known).map(|id| Self::account(tenant, id)))
            .or(cart.filter(known).map(|id| Self::cart(tenant, id)))
    }

    /// The name agreements, ledgers and entitlements know a party by. An account is its ID; every other
    /// party carries its kind in front, so no company or cart can be named like an account.
    pub fn reference(&self) -> String {
        match self.source.as_str() {
            ACCOUNTS => self.id.clone(),
            COMPANIES => format!("company:{}", self.id),
            CARTS => format!("cart:{}", self.id),
            source => format!("{source}:{}", self.id),
        }
    }

    pub fn external(
        tenant: impl Into<String>,
        source: impl Into<String>,
        id: impl Into<String>,
    ) -> Result<Self> {
        let party = Self {
            tenant: tenant.into(),
            kind: PartyKind::External,
            source: source.into(),
            id: id.into(),
        };
        party.validate()?;
        Ok(party)
    }

    pub fn is_external(&self) -> bool {
        self.kind == PartyKind::External || self.source.starts_with("external:")
    }

    pub fn validate(&self) -> Result<()> {
        for value in [&self.tenant, &self.source, &self.id] {
            if value.trim().is_empty() || value.len() > 160 {
                return Err(bad("Party reference fields must be 1..=160 characters"));
            }
        }
        Ok(())
    }
}

/// Technical or human actor performing an operation, optionally under bounded delegation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActorRef {
    pub kind: ActorKind,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegation: Option<DelegationRef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    Customer,
    Merchant,
    Agent,
    System,
}

/// Bounded authority under which an actor acts for an economic party.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DelegationRef {
    pub principal_id: String,
    pub purpose: String,
    pub expires_epoch_secs: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_minor: Option<u64>,
}

impl DelegationRef {
    pub fn is_valid_at(&self, now_epoch_secs: i64, amount_minor: Option<u64>) -> bool {
        if self.principal_id.trim().is_empty() || self.purpose.trim().is_empty() {
            return false;
        }
        if now_epoch_secs >= self.expires_epoch_secs {
            return false;
        }
        if let (Some(limit), Some(amount)) = (self.max_minor, amount_minor)
            && amount > limit
        {
            return false;
        }
        true
    }
}

/// Confirmed commercial scope resolved for a request: channel, language, region and currency.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommercialScope {
    pub channel: String,
    pub locale: String,
    pub region: String,
    pub currency: String,
}

impl CommercialScope {
    pub fn validate(&self) -> Result<()> {
        if self.channel.trim().is_empty()
            || self.locale.trim().is_empty()
            || self.region.trim().is_empty()
            || self.currency.len() != 3
            || !self.currency.bytes().all(|b| b.is_ascii_uppercase())
        {
            return Err(bad(
                "Commercial scope requires channel, locale, region and 3-letter ISO currency",
            ));
        }
        Ok(())
    }
}

/// Complete B01 context: who holds the economic contract, who executes the call, and in what scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartyContext {
    pub economic_party: PartyRef,
    pub acting_actor: ActorRef,
    pub scope: CommercialScope,
}

impl PartyContext {
    pub fn validate(&self, now_epoch_secs: i64, amount_minor: Option<u64>) -> Result<()> {
        self.economic_party.validate()?;
        if self.acting_actor.id.trim().is_empty() {
            return Err(bad("Acting actor ID must not be empty"));
        }
        if let Some(delegation) = &self.acting_actor.delegation
            && !delegation.is_valid_at(now_epoch_secs, amount_minor)
        {
            return Err(bad("Delegation expired or exceeded its spending limit"));
        }
        self.scope.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_tells_accounts_companies_and_carts_with_one_id_apart() {
        let account = PartyRef::account("shop", "7").reference();
        let company = PartyRef::company("shop", "7").reference();
        let cart = PartyRef::cart("shop", "7").reference();
        assert_eq!(account, "7");
        assert_eq!(company, "company:7");
        assert_eq!(cart, "cart:7");
        let app = PartyRef::external("shop", "external:fleet-app", "7").unwrap();
        assert_eq!(app.reference(), "external:fleet-app:7");
    }

    #[test]
    fn external_app_party_and_delegated_agent_validate_without_native_customers() {
        let context = PartyContext {
            economic_party: PartyRef::external("mobility-co", "external:fleet-app", "user-42")
                .unwrap(),
            acting_actor: ActorRef {
                kind: ActorKind::Agent,
                id: "booking-assistant".into(),
                delegation: Some(DelegationRef {
                    principal_id: "user-42".into(),
                    purpose: "weekend-ebike-rental".into(),
                    expires_epoch_secs: 2_000_000_000,
                    max_minor: Some(25_000),
                }),
            },
            scope: CommercialScope {
                channel: "fleet-api".into(),
                locale: "de-DE".into(),
                region: "DE".into(),
                currency: "EUR".into(),
            },
        };
        assert!(context.economic_party.is_external());
        assert!(context.validate(1_766_000_000, Some(15_000)).is_ok());
        // Over limit or expired delegation fails closed.
        assert!(context.validate(1_766_000_000, Some(30_000)).is_err());
        assert!(context.validate(2_000_000_000, Some(15_000)).is_err());
    }
}
