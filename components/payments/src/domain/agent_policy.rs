//! The merchant's policy for agent purchases and its verdict: allowed agents, per-order and per-day limits, a mandate for autonomous purchases, blocked categories and the approval threshold the operations graph marks for irreversible high-risk payments. Pure; it narrows checkout, never grants a right.
use serde::{Deserialize, Serialize};

/// The shop-wide default row key; an agent row overrides it field by field.
pub const DEFAULT: &str = "*";
/// The row key of agents without a verified identity.
pub const UNVERIFIED: &str = "unverified";

/// One stored policy row.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Policy {
    pub agent: String,
    pub allowed: bool,
    pub max_order_minor: Option<i64>,
    pub max_day_minor: Option<i64>,
    pub mandate_required: bool,
    pub approval_threshold_minor: Option<i64>,
    pub blocked_categories: Vec<String>,
    pub revision: i64,
}

impl Default for Policy {
    /// Without any configuration agents may buy within their credential's own limits; unverified agents too.
    fn default() -> Self {
        Policy {
            agent: DEFAULT.into(),
            allowed: true,
            max_order_minor: None,
            max_day_minor: None,
            mandate_required: false,
            approval_threshold_minor: None,
            blocked_categories: vec![],
            revision: 0,
        }
    }
}

/// The policy that applies to an agent: its own row, else the unverified row for unidentified agents, else the shop default; blocked categories add up.
pub fn effective(rows: &[Policy], agent: &str) -> Policy {
    let default = rows
        .iter()
        .find(|p| p.agent == DEFAULT)
        .cloned()
        .unwrap_or_default();
    let own = rows.iter().find(|p| p.agent == agent).cloned();
    match own {
        Some(mut p) => {
            for c in &default.blocked_categories {
                if !p.blocked_categories.contains(c) {
                    p.blocked_categories.push(c.clone());
                }
            }
            p
        }
        None => default,
    }
}

/// The purchase the policy judges.
pub struct Purchase<'a> {
    pub amount_minor: i64,
    /// What this agent already spent today in this shop, in the same currency.
    pub spent_today_minor: i64,
    pub categories: &'a [String],
    pub autonomous: bool,
    pub mandate: bool,
    /// The operations graph marks the payment operation as needing a person's approval (high risk or irreversible).
    pub operation_requires_approval: bool,
    /// A merchant already approved exactly this purchase.
    pub approved: bool,
}

/// The policy verdict; refusals carry the stable code an agent receives.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Admit,
    Approval,
    Refuse(&'static str),
}

pub fn decide(p: &Policy, purchase: &Purchase<'_>) -> Verdict {
    if !p.allowed {
        return Verdict::Refuse("agent_not_allowed");
    }
    if purchase
        .categories
        .iter()
        .any(|c| p.blocked_categories.contains(c))
    {
        return Verdict::Refuse("agent_category_blocked");
    }
    if p.max_order_minor
        .is_some_and(|max| purchase.amount_minor > max)
    {
        return Verdict::Refuse("agent_order_limit_exceeded");
    }
    if p.max_day_minor.is_some_and(|max| {
        purchase
            .spent_today_minor
            .saturating_add(purchase.amount_minor)
            > max
    }) {
        return Verdict::Refuse("agent_daily_limit_exceeded");
    }
    if purchase.autonomous && p.mandate_required && !purchase.mandate {
        return Verdict::Refuse("agent_mandate_required");
    }
    if purchase.autonomous
        && purchase.operation_requires_approval
        && !purchase.approved
        && p.approval_threshold_minor
            .is_some_and(|threshold| purchase.amount_minor >= threshold)
    {
        return Verdict::Approval;
    }
    Verdict::Admit
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT, Policy, Purchase, Verdict, decide, effective};

    fn purchase(amount: i64) -> Purchase<'static> {
        Purchase {
            amount_minor: amount,
            spent_today_minor: 0,
            categories: &[],
            autonomous: true,
            mandate: false,
            operation_requires_approval: true,
            approved: false,
        }
    }

    #[test]
    fn each_limit_refuses_with_its_code_and_approval_follows_the_threshold() {
        let open = Policy::default();
        assert_eq!(decide(&open, &purchase(10_000)), Verdict::Admit);
        let p = Policy {
            max_order_minor: Some(5000),
            max_day_minor: Some(8000),
            approval_threshold_minor: Some(3000),
            mandate_required: true,
            blocked_categories: vec!["alcohol".into()],
            ..Policy::default()
        };
        assert_eq!(
            decide(&p, &purchase(5001)),
            Verdict::Refuse("agent_order_limit_exceeded")
        );
        let spent = Purchase {
            spent_today_minor: 6000,
            mandate: true,
            ..purchase(2500)
        };
        assert_eq!(
            decide(&p, &spent),
            Verdict::Refuse("agent_daily_limit_exceeded")
        );
        assert_eq!(
            decide(&p, &purchase(1000)),
            Verdict::Refuse("agent_mandate_required")
        );
        let mandated = Purchase {
            mandate: true,
            ..purchase(3000)
        };
        assert_eq!(decide(&p, &mandated), Verdict::Approval);
        let approved = Purchase {
            approved: true,
            mandate: true,
            ..purchase(3000)
        };
        assert_eq!(decide(&p, &approved), Verdict::Admit);
        let reversible = Purchase {
            operation_requires_approval: false,
            mandate: true,
            ..purchase(3000)
        };
        assert_eq!(decide(&p, &reversible), Verdict::Admit);
        let cats = ["alcohol".to_string()];
        let blocked = Purchase {
            categories: &cats,
            mandate: true,
            ..purchase(10)
        };
        assert_eq!(
            decide(&p, &blocked),
            Verdict::Refuse("agent_category_blocked")
        );
        let denied = Policy {
            allowed: false,
            ..Policy::default()
        };
        assert_eq!(
            decide(&denied, &purchase(1)),
            Verdict::Refuse("agent_not_allowed")
        );
    }

    #[test]
    fn an_agent_row_overrides_the_default_and_keeps_its_blocked_categories() {
        let rows = vec![
            Policy {
                agent: DEFAULT.into(),
                max_order_minor: Some(100),
                blocked_categories: vec!["a".into()],
                ..Policy::default()
            },
            Policy {
                agent: "visa_tap:k".into(),
                max_order_minor: Some(900),
                blocked_categories: vec!["b".into()],
                ..Policy::default()
            },
        ];
        let own = effective(&rows, "visa_tap:k");
        assert_eq!(own.max_order_minor, Some(900));
        assert_eq!(
            own.blocked_categories,
            vec!["b".to_string(), "a".to_string()]
        );
        assert_eq!(effective(&rows, "other").max_order_minor, Some(100));
        assert_eq!(effective(&[], "x"), Policy::default());
    }
}
