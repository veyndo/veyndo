//! Standalone digital entitlements and access rights with payment-gated activation, redemption, renewal and revocation (C01).
use serde::{Deserialize, Serialize};
use veyndo_core::{Result, bad, conflict};
use veyndo_pricing::offer::SubjectRef;

/// The ID of the right that a line of an offer grants in an order.
pub fn right_of_line(order_id: &str, line_id: &str) -> String {
    format!("ent_{order_id}_{line_id}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntitlementState {
    PendingPayment,
    Active,
    Exhausted,
    Revoked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entitlement {
    pub id: String,
    pub order_id: String,
    pub holder_party_id: String,
    pub subject: SubjectRef,
    pub valid_from_utc: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until_utc: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_redemptions: Option<u32>,
    pub redemptions: u32,
    pub state: EntitlementState,
}

impl Entitlement {
    pub fn grant_pending(
        id: impl Into<String>,
        order_id: impl Into<String>,
        holder_party_id: impl Into<String>,
        subject: SubjectRef,
        valid_from_utc: i64,
        valid_until_utc: Option<i64>,
        max_redemptions: Option<u32>,
    ) -> Self {
        Self {
            id: id.into(),
            order_id: order_id.into(),
            holder_party_id: holder_party_id.into(),
            subject,
            valid_from_utc,
            valid_until_utc,
            max_redemptions,
            redemptions: 0,
            state: EntitlementState::PendingPayment,
        }
    }

    pub fn activate_on_payment(&mut self) -> Result<()> {
        if self.state != EntitlementState::PendingPayment {
            return Err(conflict("Entitlement is not awaiting payment"));
        }
        self.state = EntitlementState::Active;
        Ok(())
    }

    pub fn is_valid_at(&self, now_utc: i64) -> bool {
        self.state == EntitlementState::Active
            && now_utc >= self.valid_from_utc
            && self.valid_until_utc.is_none_or(|end| now_utc < end)
    }

    pub fn redeem(&mut self, now_utc: i64) -> Result<()> {
        if !self.is_valid_at(now_utc) {
            return Err(conflict("Entitlement is not active at this time"));
        }
        self.redemptions += 1;
        if let Some(max) = self.max_redemptions
            && self.redemptions >= max
        {
            self.state = EntitlementState::Exhausted;
        }
        Ok(())
    }

    pub fn renew(&mut self, new_valid_until_utc: i64) -> Result<()> {
        if self.state == EntitlementState::Revoked {
            return Err(conflict("Revoked entitlement cannot be renewed"));
        }
        if new_valid_until_utc <= self.valid_from_utc {
            return Err(bad("Renewal end must be after start"));
        }
        self.valid_until_utc = Some(new_valid_until_utc);
        if self.state == EntitlementState::Exhausted {
            self.state = EntitlementState::Active;
        }
        Ok(())
    }

    pub fn revoke(&mut self) {
        self.state = EntitlementState::Revoked;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entitlement_activates_redeems_renews_and_revokes_without_stock_or_shipping() {
        let mut ent = Entitlement::grant_pending(
            "ent-1",
            "ord-1",
            "user-42",
            SubjectRef::external("atelier", "app:analytics", "license", "pro", "2").unwrap(),
            1000,
            Some(2000),
            Some(2),
        );
        assert!(ent.redeem(1200).is_err());
        ent.activate_on_payment().unwrap();
        ent.redeem(1200).unwrap();
        ent.redeem(1300).unwrap();
        assert_eq!(ent.state, EntitlementState::Exhausted);
        assert!(ent.redeem(1400).is_err());
        ent.renew(3000).unwrap();
        assert_eq!(ent.state, EntitlementState::Active);
        ent.revoke();
        assert!(!ent.is_valid_at(1500));
        assert!(ent.renew(4000).is_err());
    }
}
