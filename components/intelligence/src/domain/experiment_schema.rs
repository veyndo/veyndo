//! The input schemas of the goal and experiment operations. The goal's schema also tells a model what every part of a merchant's sentence means.
use serde_json::{Value, json};

/// The input schema of an operation; none for an unknown name.
pub fn schema(name: &str) -> Option<Value> {
    let text = json!({"type":"string"});
    let yes = json!({"type":"boolean"});
    let (props, required) = match name {
        "knowledge.goals" | "knowledge.experiments" => (json!({}), json!([])),
        "knowledge.goal.create" => (
            json!({"id":{"type":"string","description":"A UUID you choose, so that a repeated request states the goal once; leave it out otherwise"},"goal":goal(),"approve":yes}),
            json!(["goal"]),
        ),
        "knowledge.experiment.suggest" => (json!({"goalId":text}), json!([])),
        "knowledge.experiment.create" => (
            json!({"design":{"type":"object"},"goalId":text,"approve":yes}),
            json!([]),
        ),
        "knowledge.experiment.report" => (json!({"id":text}), json!([])),
        "knowledge.goal.close" | "knowledge.experiment.stop" | "knowledge.experiment.finish" => (
            json!({"id":text,"revision":{"type":"integer"},"approve":yes}),
            json!([]),
        ),
        // A step of a goal may need the approval of another person.
        "knowledge.experiment.start" | "knowledge.experiment.publish" => (
            json!({"id":text,"revision":{"type":"integer"},"approve":yes,"approvalDigest":text}),
            json!([]),
        ),
        _ => return None,
    };
    Some(
        json!({"type":"object","properties":props,"required":required,"additionalProperties":false}),
    )
}

/// A goal as a merchant or a model states it; the shop fills in the channel, the currency and the step it leaves out.
fn goal() -> Value {
    let share = |what: &str| json!({"type":"integer","minimum":0,"maximum":10000,"description":format!("{what}, in basis points: 8 percent is 800")});
    let minor = |what: &str| json!({"type":"integer","minimum":1,"description":format!("{what}, in minor units: 500 euros are 50000")});
    json!({
        "type":"object",
        "description":"What the shop should reach with controlled layout experiments, what must not get worse, what may be risked and until when. Ask for a limit, an amount or a date the merchant did not state; never invent one.",
        "properties":{
            "title":{"type":"string","minLength":1,"maxLength":600,"description":"The goal in the merchant's own words"},
            "channel":{"type":"string","description":"The sales channel; leave out for the current one"},
            "measure":{"type":"string","enum":["netRevenue","paidOrders"],"description":"netRevenue: payments minus refunds per visitor. paidOrders: visitors with a paid order"},
            "limits":{
                "type":"object",
                "description":"At least one limit. A run that breaks one stops by itself",
                "properties":{
                    "refundRateMaxBps":share("The highest refunded share of the captured amount"),
                    "failedCheckoutsMaxBps":share("The highest share of orders whose payment failed"),
                    "marginMinBps":share("The lowest margin after unit costs; needs unit costs in the price guardrails"),
                    "minimumOrders":{"type":"integer","minimum":5,"maximum":1000,"description":"A share is judged from this many orders on; 20 if left out"},
                },
                "additionalProperties":false,
            },
            "budget":{
                "type":"object",
                "description":"What the merchant is ready to risk",
                "properties":{
                    "totalMinor":minor("Everything the goal may put at stake"),
                    "stepMinor":minor("What one start or one publication reserves, and what a tested layout may fall short; half of the total if left out"),
                    "currency":{"type":"string","minLength":3,"maxLength":3,"description":"Leave out for the shop's currency"},
                },
                "required":["totalMinor"],
                "additionalProperties":false,
            },
            "deadline":{"type":"string","minLength":10,"maxLength":10,"description":"The last day as YYYY-MM-DD. A run needs one to four weeks and at least 14 more days for refunds"},
            "watchDays":{"type":"integer","minimum":1,"maximum":30,"description":"How long a published layout is watched; 7 if left out"},
        },
        "required":["title","limits","budget","deadline"],
        "additionalProperties":false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::goal::Goal;

    #[test]
    fn every_operation_has_a_closed_schema() {
        for name in [
            "knowledge.goals",
            "knowledge.goal.create",
            "knowledge.goal.close",
            "knowledge.experiments",
            "knowledge.experiment.suggest",
            "knowledge.experiment.create",
            "knowledge.experiment.start",
            "knowledge.experiment.stop",
            "knowledge.experiment.finish",
            "knowledge.experiment.publish",
            "knowledge.experiment.report",
        ] {
            assert_eq!(schema(name).unwrap()["additionalProperties"], false);
        }
        assert!(schema("knowledge.experiment.other").is_none());
    }

    #[test]
    fn the_schema_of_a_goal_names_exactly_its_fields() {
        let goal: Goal = serde_json::from_value(json!({"title":"t","channel":"c","limits":{"refundRateMaxBps":1,"failedCheckoutsMaxBps":1,"marginMinBps":1},
            "budget":{"totalMinor":2,"stepMinor":1,"currency":"EUR"},"deadline":"2027-01-01"})).unwrap();
        let (saved, declared) = (json!(goal), super::goal());
        let keys = |v: &Value| {
            v.as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(keys(&saved), keys(&declared["properties"]));
        for part in ["limits", "budget"] {
            assert_eq!(
                keys(&saved[part]),
                keys(&declared["properties"][part]["properties"]),
                "{part}"
            );
        }
    }
}
