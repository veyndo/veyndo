//! Preregistered fixed-horizon experiment parameters and conservative bounded-outcome inference.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::{Result, bad};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Design {
    pub title: String,
    pub locale: String,
    pub channel: String,
    pub control: String,
    pub treatment: String,
    pub currency: String,
    pub duration_hours: i64,
    pub settlement_days: i64,
    pub minimum_per_arm: usize,
    pub outcome_cap_minor: i64,
    pub cuped_theta: f64,
    /// Optional operational rollout. Never used as evidence for automatic adoption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canary_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Automation::is_off")]
    pub automation: Automation,
}
/// What the worker may do after the merchant approved the start: finish and read out, and optionally apply a proved result.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Automation {
    #[serde(default)]
    pub finish: bool,
    #[serde(default)]
    pub apply: bool,
}
impl Automation {
    fn is_off(&self) -> bool {
        !self.finish && !self.apply
    }
}
/// The storefront layouts an experiment may compare.
const LAYOUTS: [&str; 2] = ["discovery", "comparison"];
/// A designer page arm: `page:<slug>` of a published shop page (never a reusable `global-` section).
pub fn page_slug(arm: &str) -> Option<&str> {
    let slug = arm.strip_prefix("page:")?;
    (!slug.is_empty()
        && slug.len() <= 100
        && !slug.starts_with("global-")
        && !slug.starts_with('-')
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
    .then_some(slug)
}
impl Design {
    /// Control and treatment page slugs when both arms are designer pages.
    pub fn pages(&self) -> Option<(&str, &str)> {
        Some((page_slug(&self.control)?, page_slug(&self.treatment)?))
    }
    /// Existing experiments retain their original parity split. For a canary,
    /// use a uniform keyed 32 bit draw with a fixed, preregistered threshold.
    pub fn arm(&self, draw: [u8; 4]) -> i32 {
        match self.canary_percent {
            None => i32::from(draw[0] % 2),
            Some(percent) => {
                i32::from(u64::from(u32::from_be_bytes(draw)) * 100 < (u64::from(percent) << 32))
            }
        }
    }

    pub fn propensity(&self, arm: i32) -> f64 {
        let p = f64::from(self.canary_percent.unwrap_or(50)) / 100.;
        if arm == 1 { p } else { 1. - p }
    }

    pub fn validate(&self) -> Result<()> {
        if let Some(percent) = self.canary_percent
            && (!matches!(percent, 1 | 5 | 10 | 25) || self.pages().is_none())
        {
            return Err(bad(
                "A page canary requires two page arms and 1, 5, 10 or 25 percent",
            ));
        }
        let layouts =
            LAYOUTS.contains(&self.control.as_str()) && LAYOUTS.contains(&self.treatment.as_str());
        if self.title.trim().is_empty()
            || self.title.len() > 240
            || self.locale.len() > 64
            || !(layouts || self.pages().is_some())
            || self.control == self.treatment
            // A page arm never publishes itself; the winning page goes live through the reviewed release.
            || self.pages().is_some() && self.automation.apply
            || !(1..=720).contains(&self.duration_hours)
            || !(14..=90).contains(&self.settlement_days)
            || !(100..=5000).contains(&self.minimum_per_arm)
            || !(1..=1_000_000_000_000).contains(&self.outcome_cap_minor)
            || !self.cuped_theta.is_finite()
            || !(0.0..=1.0).contains(&self.cuped_theta)
            || self.automation.apply && !self.automation.finish
        {
            return Err(bad(
                "Invalid preregistration: two distinct layouts or two page arms (page:<slug>, no automatic apply), 1–720 hours, 14–90 settlement days, 100–5000 units per arm and bounded outcome required",
            ));
        }
        veyndo_pricing::types::currency::scale(&self.currency)
            .ok_or(bad("Unsupported experiment currency"))?;
        Ok(())
    }
}
pub fn interval(values: &[(usize, f64)], mature: bool, minimum: usize, theta: f64) -> Value {
    let mut n = [0usize; 2];
    let mut sums = [0.0; 2];
    for &(arm, x) in values {
        n[arm] += 1;
        sums[arm] += x;
    }
    let means = [
        if n[0] > 0 { sums[0] / n[0] as f64 } else { 0.0 },
        if n[1] > 0 { sums[1] / n[1] as f64 } else { 0.0 },
    ];
    let enough = n.iter().all(|n| *n >= minimum);
    // Union bound over two arm means, fixed final look, bounded Y-theta*X range <= 1+theta.
    let radius =
        |n: usize| (1.0 + theta) * ((4.0_f64 / 0.05).ln() / (2.0 * n.max(1) as f64)).sqrt();
    let delta = means[1] - means[0];
    let width = radius(n[0]) + radius(n[1]);
    json!({"unitsPerArm":n,"normalizedDelta":delta,"finalLook":mature,"minimumMet":enough,
        "interval95":if mature&&enough{json!([delta-width,delta+width])}else{Value::Null},
        "causalUpliftProven":veyndo_pricing::verified_kernel::experiment_result_admissible(mature, enough, delta-width>0.0),
        "method":"fixed-horizon randomized cart units; preregistered CUPED coefficient; Hoeffding union bound",
        "scope":"Net captured cash after completed refunds, capped before normalization; excludes simulation. Not contribution margin; buyer interference and unrecorded returns remain assumptions."})
}
#[cfg(test)]
mod tests {
    use super::{Design, interval};
    use serde_json::{Value, json};

    fn design() -> Value {
        json!({"title":"Listing layout","locale":"en-GB","channel":"default","control":"discovery","treatment":"comparison",
            "currency":"EUR","durationHours":24,"settlementDays":14,"minimumPerArm":100,"outcomeCapMinor":10000,"cupedTheta":0.5})
    }

    #[test]
    fn canaries_are_bounded_and_do_not_change_existing_experiment_arms() {
        let standard: Design = serde_json::from_value(design()).unwrap();
        assert_eq!(standard.arm([1, 0, 0, 0]), 1);
        assert_eq!(standard.arm([254, 255, 255, 255]), 0);
        assert!(json!(standard).get("canaryPercent").is_none());
        for percent in [0, 1, 5, 10, 25, 26, 50, 100] {
            let mut d = standard.clone();
            d.canary_percent = Some(percent);
            assert!(d.validate().is_err());
            d.control = "page:home".into();
            d.treatment = "page:home-b".into();
            if !matches!(percent, 1 | 5 | 10 | 25) {
                assert!(d.validate().is_err());
                continue;
            }
            d.validate().unwrap();
            let treated = (0..10000u64)
                .filter(|i| {
                    let draw = (((i * 2 + 1) << 31) / 10000) as u32;
                    d.arm(draw.to_be_bytes()) == 1
                })
                .count();
            assert_eq!(treated, usize::from(percent) * 100);
            assert_eq!(d.propensity(1), f64::from(percent) / 100.);
            assert_eq!(d.propensity(0) + d.propensity(1), 1.);
            d.automation = super::Automation {
                apply: true,
                finish: true,
            };
            assert!(d.validate().is_err());
        }
    }

    #[test]
    fn page_arms_compare_two_designer_pages_and_never_apply_themselves() {
        let with = |control: &str, treatment: &str, apply: bool| {
            let mut v = design();
            v["control"] = json!(control);
            v["treatment"] = json!(treatment);
            if apply {
                v["automation"] = json!({"finish":true,"apply":true});
            }
            serde_json::from_value::<Design>(v)
                .unwrap()
                .validate()
                .is_ok()
        };
        assert!(with("page:home", "page:home-b", false));
        let d: Design = serde_json::from_value({
            let mut v = design();
            v["control"] = json!("page:home");
            v["treatment"] = json!("page:home-b");
            v
        })
        .unwrap();
        assert_eq!(d.pages(), Some(("home", "home-b")));
        for (control, treatment, apply) in [
            ("page:home", "page:home-b", true),
            ("page:home", "page:home", false),
            ("page:home", "comparison", false),
            ("discovery", "page:home-b", false),
            ("page:Home", "page:home-b", false),
            ("page:global-footer", "page:home-b", false),
            ("page:", "page:home-b", false),
            ("page:../x", "page:home-b", false),
        ] {
            assert!(
                !with(control, treatment, apply),
                "{control} {treatment} {apply}"
            );
        }
    }

    #[test]
    fn a_preregistration_needs_distinct_layouts_and_bounded_parameters() {
        let valid = |v: Value| {
            serde_json::from_value::<Design>(v)
                .unwrap()
                .validate()
                .is_ok()
        };
        assert!(valid(design()));
        let mut automated = design();
        automated["automation"] = json!({"finish":true,"apply":true});
        assert!(valid(automated));
        for (key, value) in [
            ("title", json!("  ")),
            ("title", json!("x".repeat(241))),
            ("control", json!("comparison")),
            ("treatment", json!("carousel")),
            ("durationHours", json!(0)),
            ("durationHours", json!(721)),
            ("settlementDays", json!(13)),
            ("settlementDays", json!(91)),
            ("minimumPerArm", json!(99)),
            ("minimumPerArm", json!(5001)),
            ("outcomeCapMinor", json!(0)),
            ("cupedTheta", json!(1.5)),
            ("cupedTheta", json!(-0.1)),
            ("currency", json!("ZZZ")),
            ("automation", json!({"apply":true})),
        ] {
            let mut changed = design();
            changed[key] = value;
            assert!(!valid(changed), "{key}");
        }
    }

    #[test]
    fn cannot_claim_effect_before_settlement_or_with_tiny_sample() {
        let v = vec![(0, 0.0), (1, 1.0)];
        assert_eq!(interval(&v, false, 100, 0.0)["causalUpliftProven"], false);
        assert!(interval(&v, true, 100, 0.0)["interval95"].is_null());
    }
    #[test]
    fn final_randomized_separation_can_pass_conservative_bound() {
        let mut v = vec![(0, 0.0); 1000];
        v.extend(vec![(1, 1.0); 1000]);
        assert_eq!(interval(&v, true, 100, 0.0)["causalUpliftProven"], true);
        assert_eq!(interval(&v, false, 100, 0.0)["causalUpliftProven"], false);
    }
}
