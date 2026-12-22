//! What a merchant asked a simulated business to be: business, roles, how roles decide and the limits of the run.
use crate::domain::actors::roles::{Business, Role};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use veyndo_core::{Error, Result, StatusCode, bad};

/// The most steps of one run.
const MOST_STEPS: usize = 120;

/// How the roles of a run decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mind {
    /// Fixed rules with a start value; no model is asked.
    Rules,
    /// A model chooses from the options of the role.
    Model,
}

/// The input schema of a simulated business.
pub fn schema() -> Value {
    let names = |names: &[&str]| json!({"type":"string","enum":names});
    let roles = Role::ALL.map(Role::name);
    let businesses = Business::ALL.map(Business::name);
    json!({"type":"object","required":["requestId","title","business","roles","decision","seed","stepLimit","seconds"],"additionalProperties":false,"properties":{
        "requestId":{"type":"string","minLength":1,"maxLength":40},"title":{"type":"string","minLength":1,"maxLength":100},
        "business":names(&businesses),"roles":{"type":"array","minItems":2,"maxItems":4,"items":names(&roles)},
        "decision":names(&["rules","model"]),"seed":{"type":"integer","minimum":0,"maximum":4_294_967_295_u32},
        "stepLimit":{"type":"integer","minimum":1,"maximum":MOST_STEPS},"seconds":{"type":"integer","minimum":5,"maximum":1800},
        "aiCallLimit":{"type":"integer","minimum":1,"maximum":MOST_STEPS},"instruction":{"type":"string","minLength":1,"maxLength":2000},
        "inference":{"type":"object","properties":{"provider":{"type":"string","enum":["platform","ollama","openai","anthropic"]},"model":{"type":["string","null"],"maxLength":128}},"required":["provider"],"additionalProperties":false}}})
}

/// What there is to choose: every business with its roles, and whether the caller holds the rights a role gets.
pub fn offers(holds: impl Fn(&str) -> bool) -> Value {
    let role = |business: Business, role: Role| {
        json!({"name":role.name(),"required":business.required().contains(&role),
            "allowed":role.rights().unwrap_or(&[]).iter().all(|right| holds(right))})
    };
    let business = |business: Business| json!({"name":business.name(),"roles":business.roles().map(|one| role(business, one))});
    json!(Business::ALL.map(business))
}

/// The wish as the caller sends it, already checked against the schema.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wish {
    /// The name of the run.
    pub request_id: String,
    /// The title in lists.
    pub title: String,
    /// The business.
    pub business: Business,
    /// Who takes part.
    pub roles: Vec<Role>,
    /// How the roles decide.
    pub decision: Mind,
    /// The start value.
    pub seed: u64,
    /// The most steps.
    pub step_limit: usize,
    /// The most seconds.
    pub seconds: u32,
    /// The most model calls.
    #[serde(default)]
    pub ai_call_limit: Option<u32>,
    /// What a model should pay attention to.
    #[serde(default)]
    pub instruction: Option<String>,
    /// The model to ask; the shop's own choice when it is missing.
    #[serde(default)]
    pub inference: Option<Value>,
}

impl Wish {
    /// Refuses wishes that contradict themselves, and puts the roles in the order of the business.
    pub fn admitted(mut self) -> Result<Self> {
        let known = self.business.roles();
        if let Some(stranger) = self.roles.iter().find(|role| !known.contains(role)) {
            return Err(bad(format!(
                "The role {} does not take part in a {} business",
                stranger.name(),
                self.business.name()
            )));
        }
        if let Some(missing) = self
            .business
            .required()
            .iter()
            .find(|role| !self.roles.contains(role))
        {
            return Err(bad(format!(
                "A {} business needs the role {}",
                self.business.name(),
                missing.name()
            )));
        }
        let chosen = known
            .into_iter()
            .filter(|role| self.roles.contains(role))
            .collect::<Vec<_>>();
        if chosen.len() != self.roles.len() {
            return Err(bad("Every role takes part once"));
        }
        self.roles = chosen;
        match self.decision {
            Mind::Model if self.ai_call_limit.is_none() => {
                Err(bad("A simulation with a model needs aiCallLimit"))
            }
            Mind::Rules
                if self.ai_call_limit.is_some()
                    || self.instruction.is_some()
                    || self.inference.is_some() =>
            {
                Err(bad("Fixed rules take neither an instruction nor a model"))
            }
            _ => Ok(self),
        }
    }

    /// Refuses roles with a right the caller does not hold.
    pub fn granted(&self, holds: impl Fn(&str) -> bool) -> Result<()> {
        for role in &self.roles {
            if let Some(right) = role
                .rights()
                .unwrap_or(&[])
                .iter()
                .find(|right| !holds(right))
            {
                return Err(Error(
                    StatusCode::FORBIDDEN,
                    format!(
                        "The role {} needs the right {right}, which you do not hold",
                        role.name()
                    ),
                ));
            }
        }
        Ok(())
    }
}

/// A queued run as its worker reads it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// The name of the run.
    pub group: String,
    /// The title in lists.
    pub title: String,
    /// The business.
    pub business: Business,
    /// Who takes part, in the order of the business.
    pub roles: Vec<Role>,
    /// How the roles decide.
    pub decision: Mind,
    /// The start value.
    pub seed: u64,
    /// The most steps.
    pub step_limit: usize,
    /// The most seconds.
    pub seconds: u32,
    /// The most model calls; zero for fixed rules.
    pub ai_call_limit: u32,
    /// What a model should pay attention to.
    pub instruction: Option<String>,
    /// The model the merchant chose; null for the shop's own choice.
    pub inference: Value,
    /// The sales channel.
    pub channel: String,
    /// The language of the simulated people.
    pub locale: String,
    /// The currency code.
    pub currency: String,
    /// The number of decimal places of the currency.
    pub scale: u8,
    /// The digest of what the merchant asked for.
    pub input_digest: String,
}

/// The part of a stored run request that names its scenario.
#[derive(Deserialize)]
struct Saved {
    scenario: Plan,
}

impl Plan {
    /// The plan a run request carries.
    pub fn saved(request: &Value) -> Result<Self> {
        Saved::deserialize(request)
            .map(|saved| saved.scenario)
            .map_err(|_| bad("Invalid simulation request"))
    }

    /// The time that is left after so many milliseconds.
    pub fn left(&self, spent_ms: u64) -> Duration {
        Duration::from_millis((u64::from(self.seconds) * 1000).saturating_sub(spent_ms))
    }

    /// Whether a model decides for the roles.
    pub fn by_model(&self) -> bool {
        self.decision == Mind::Model
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_core::model_contract::validate_native;

    fn wish(business: &str, roles: &[&str], more: &Value) -> Result<Wish> {
        let mut value = json!({"requestId":"r","title":"t","business":business,"roles":roles,"decision":"rules","seed":1,"stepLimit":10,"seconds":60});
        for (key, field) in more.as_object().unwrap() {
            value[key] = field.clone();
        }
        validate_native(&schema(), &value)?;
        Wish::deserialize(&value).unwrap().admitted()
    }

    #[test]
    fn a_wish_names_roles_of_its_business_once_and_somebody_who_sells_and_buys() {
        let four = wish(
            "rental",
            &["accounting", "customer", "employee", "merchant"],
            &json!({}),
        )
        .unwrap();
        assert_eq!(four.roles, Business::Rental.roles());
        for refused in [
            wish("rental", &["merchant", "customer", "partner"], &json!({})),
            wish("rental", &["merchant", "employee"], &json!({})),
            wish("supply", &["merchant", "customer"], &json!({})),
            wish("rental", &["merchant", "customer", "customer"], &json!({})),
            wish("rental", &["merchant", "customer", "qa_agent"], &json!({})),
            wish("bank", &["merchant", "customer"], &json!({})),
        ] {
            assert_eq!(refused.unwrap_err().0, StatusCode::BAD_REQUEST);
        }
    }

    #[test]
    fn a_model_needs_a_call_limit_and_rules_have_none() {
        let two = ["merchant", "customer"];
        assert!(wish("rental", &two, &json!({"decision":"model"})).is_err());
        assert!(wish("rental", &two, &json!({"decision":"model","aiCallLimit":3})).is_ok());
        assert!(wish("rental", &two, &json!({"aiCallLimit":3})).is_err());
        assert!(wish("rental", &two, &json!({"instruction":"hurry"})).is_err());
        assert!(wish("rental", &two, &json!({"inference":{"provider":"openai"}})).is_err());
        for limit in [
            json!({"stepLimit":0}),
            json!({"stepLimit":121}),
            json!({"seconds":1801}),
        ] {
            assert!(wish("rental", &two, &limit).is_err(), "{limit}");
        }
    }

    #[test]
    fn nobody_hands_on_a_right_they_do_not_hold() {
        let four = wish(
            "marketplace",
            &["merchant", "customer", "partner", "accounting"],
            &json!({}),
        )
        .unwrap();
        assert!(four.granted(|_| true).is_ok());
        let refused = four
            .granted(|right| right != "payments.manage")
            .unwrap_err();
        assert_eq!(refused.0, StatusCode::FORBIDDEN);
        assert!(refused.1.contains("accounting") && refused.1.contains("payments.manage"));
        let offers = offers(|right| right != "payments.manage");
        let roles = offers[1]["roles"].as_array().unwrap();
        assert_eq!(offers[1]["name"], "marketplace");
        for role in roles {
            assert_eq!(role["allowed"], role["name"] != "accounting", "{role}");
        }
        assert_eq!(
            roles.iter().filter(|role| role["required"] == true).count(),
            2
        );
    }
}
