//! What an employee may do in the name of their company outside the company cart: buy for it, read its agreements and bind one directly.
use crate::types::model::{Member, Unit};
use veyndo_core::{Error, Result, StatusCode};

/// One active membership: the unit, its company and the policies that hold there.
pub struct Seat {
    pub company: String,
    pub unit: String,
    pub policy: Unit,
    pub member: Member,
}

/// Whether the employee holds this permission in some unit of the company.
pub fn holds(seats: &[Seat], company: &str, permission: &str) -> bool {
    seats
        .iter()
        .any(|seat| seat.company == company && seat.member.allows(permission))
}

/// Refuses an agreement the employee may not bind on their own. A direct agreement passes no cart, so a unit admits it only where the cart would have nothing left to check: no budget, purchase order, private catalogue or method restriction, its own currency, and a total below every approval threshold.
pub fn binds_directly(seats: &[Seat], company: &str, currency: &str, total: u64) -> Result<()> {
    if !holds(seats, company, "buy") {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Company permission required: buy".into(),
        ));
    }
    let admits = |seat: &Seat| {
        let unit = &seat.policy;
        unit.currency == currency
            && unit.budget_minor.is_none()
            && !unit.require_purchase_order
            && !unit.restricted_catalog
            && unit.allowed_shipping.is_empty()
            && unit.allowed_payments.is_empty()
            && [unit.approval_above_minor, seat.member.approval_above_minor]
                .into_iter()
                .flatten()
                .all(|limit| total <= limit)
    };
    if seats
        .iter()
        .any(|seat| seat.company == company && seat.member.allows("buy") && admits(seat))
    {
        return Ok(());
    }
    Err(Error(
        StatusCode::FORBIDDEN,
        "Your purchasing unit checks this purchase in the company cart: place it there so that its budget, approval and catalogue apply".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn seat(company: &str, unit: serde_json::Value, member: serde_json::Value) -> Seat {
        let mut policy = json!({"name": {"en": "Unit"}, "active": true, "currency": "EUR"});
        for (key, value) in unit.as_object().unwrap() {
            policy[key] = value.clone();
        }
        let mut grant = json!({"active": true, "permissions": ["buy"]});
        for (key, value) in member.as_object().unwrap() {
            grant[key] = value.clone();
        }
        Seat {
            company: company.into(),
            unit: "unit".into(),
            policy: serde_json::from_value(policy).unwrap(),
            member: serde_json::from_value(grant).unwrap(),
        }
    }

    #[test]
    fn a_unit_with_rules_of_the_cart_admits_no_direct_agreement() {
        let binds = |unit: serde_json::Value, member: serde_json::Value, currency: &str, total| {
            binds_directly(&[seat("acme", unit, member)], "acme", currency, total).is_ok()
        };
        assert!(binds(json!({}), json!({}), "EUR", 10_000));
        assert!(!binds(json!({}), json!({}), "USD", 10_000));
        for rule in [
            json!({"budgetMinor": 1_000_000}),
            json!({"requirePurchaseOrder": true}),
            json!({"restrictedCatalog": true}),
            json!({"allowedShipping": ["standard"]}),
            json!({"allowedPayments": ["invoice"]}),
        ] {
            assert!(!binds(rule.clone(), json!({}), "EUR", 1), "{rule}");
        }
        let limit = json!({"approvalAboveMinor": 5_000});
        assert!(binds(limit.clone(), json!({}), "EUR", 5_000));
        assert!(!binds(limit.clone(), json!({}), "EUR", 5_001));
        assert!(!binds(json!({}), limit, "EUR", 5_001));
    }

    #[test]
    fn a_permission_counts_only_in_the_company_that_gave_it() {
        let seats = [
            seat("acme", json!({}), json!({"permissions": ["companyOrders"]})),
            seat("other", json!({}), json!({})),
        ];
        assert!(holds(&seats, "acme", "companyOrders") && !holds(&seats, "acme", "buy"));
        assert!(binds_directly(&seats, "acme", "EUR", 1).is_err());
        assert!(binds_directly(&seats, "other", "EUR", 1).is_ok());
        let paused = [seat("acme", json!({}), json!({"active": false}))];
        assert!(!holds(&paused, "acme", "buy"));
    }
}
