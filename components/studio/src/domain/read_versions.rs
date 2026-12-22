//! Which version of an app record or a definition a model worked from: the lowest revision its planning context or its
//! own reads showed it. The server recorded both, so a proposal is bound to what the model saw, not to what is saved
//! by now, and what the model was never shown has no starting version.
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_platform::domain::planning::AppChange;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{Result, bad};

/// What the server showed a model before it proposed: installed app records and the results of its reads.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Shown {
    #[serde(deserialize_with = "lenient")]
    app_context: Vec<AppRecords>,
    #[serde(deserialize_with = "lenient")]
    tool_trace: Vec<Read>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct AppRecords {
    app: String,
    records: Value,
}
/// One read of the recorded trace, as the read rounds write it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Read {
    tool: String,
    #[serde(deserialize_with = "lenient")]
    input: ReadInput,
    result: Value,
}
/// The app the generic app read was asked for.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ReadInput {
    #[serde(deserialize_with = "lenient")]
    app: Option<String>,
}
impl Read {
    /// Whether the read returned records of this app: by a tool of the app or by the generic app read.
    fn of(&self, app: &str) -> bool {
        let own = self
            .tool
            .strip_prefix("app.")
            .and_then(|t| t.split_once('.'));
        own.is_some_and(|(name, _)| name == app)
            || self.tool == APP_READ && self.input.app.as_deref() == Some(app)
    }
}
/// The native read of any installed app and the one of every rule, flow, promotion and channel.
const APP_READ: &str = "merchant.apps.read";
const DEFINITIONS: &str = "automation.list";
/// The definition a proposed save names.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Definition {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}
/// A record as reads show it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Record {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}

impl Shown {
    fn revision(&self, app: &str, id: &str) -> Option<i64> {
        let context = self.app_context.iter().filter(|c| c.app == app);
        let reads = self.tool_trace.iter().filter(|r| r.of(app));
        context
            .map(|c| &c.records)
            .chain(reads.map(|r| &r.result))
            .filter_map(|shown| lowest(shown, id))
            .min()
    }
    /// Names in the arguments of a proposed save the version the model worked from; its own claim does not count.
    pub fn bind(&self, app: &str, arguments_json: &str) -> Result<String> {
        let Ok(mut args) = serde_json::from_str::<Value>(arguments_json) else {
            return Ok(arguments_json.into());
        };
        if !args.is_object() {
            return Ok(arguments_json.into());
        }
        let id = view::<Record>(&args).id.unwrap_or_default();
        merge(&mut args, json!({ "revision": self.revision(app, &id) }))?;
        Ok(args.to_string())
    }
    pub fn bind_change(&self, change: &mut AppChange) -> Result<()> {
        change.arguments_json = self.bind(&change.app, &change.arguments_json)?;
        Ok(())
    }
    /// The same for a proposed save of a rule, flow, promotion or channel. A new definition has revision 0; a change
    /// to one the model never read is refused.
    pub fn bind_definition(&self, arguments_json: &str) -> Result<String> {
        let Ok(mut args) = serde_json::from_str::<Value>(arguments_json) else {
            return Ok(arguments_json.into());
        };
        let named = view::<Definition>(&args);
        let (kind, id) = (named.kind.unwrap_or_default(), named.id.unwrap_or_default());
        let reads = self.tool_trace.iter().filter(|r| r.tool == DEFINITIONS);
        let shown = reads
            .filter_map(|r| lowest(r.result.get(&kind)?, &id))
            .min();
        match shown {
            Some(revision) => merge(&mut args, json!({ "revision": revision }))?,
            None if named.revision.is_some_and(|revision| revision > 0) => {
                return Err(bad(format!(
                    "The {kind} definition {id} was not read; read it with automation.list before proposing a change"
                )));
            }
            None => {}
        }
        Ok(args.to_string())
    }
}
fn lowest(shown: &Value, id: &str) -> Option<i64> {
    let nested = match shown {
        Value::Object(members) => members.values().filter_map(|v| lowest(v, id)).min(),
        Value::Array(items) => items.iter().filter_map(|v| lowest(v, id)).min(),
        _ => return None,
    };
    let record = view::<Record>(shown);
    let own = record.revision.filter(|_| record.id.as_deref() == Some(id));
    own.into_iter().chain(nested).min()
}

#[cfg(test)]
mod tests {
    use super::Shown;
    use serde_json::{Value, json};
    use veyndo_core::document::view;

    #[test]
    fn a_save_is_bound_to_the_earliest_version_the_model_was_shown() {
        let shown: Shown = view(&json!({
            "appContext":[
                {"app":"site_builder","records":[{"entity":"pages","records":{"elements":[{"id":"home","revision":5},{"id":"about","revision":2}]}}]},
                {"app":"notes","records":[{"entity":"notes","records":{"elements":[{"id":"home","revision":1}]}}]}],
            "toolTrace":[
                {"tool":"app.site_builder.editor_pages","input":{},"result":{"elements":[{"id":"home","revision":6},{"id":"terms","revision":3}]}},
                {"tool":"merchant.apps.read","input":{"app":"site_builder","action":"editor_pages"},"result":{"elements":[{"id":"imprint","revision":4}]}},
                {"tool":"merchant.apps.read","input":{"app":"notes","action":"list"},"result":{"elements":[{"id":"imprint","revision":1}]}},
                {"tool":"app.site_builder_two.pages","input":{},"result":{"elements":[{"id":"terms","revision":2}]}},
                {"tool":"automation.list","input":{},"result":{"flows":[{"id":"terms","revision":1}]}}]}));
        let bound = |id: &str, claimed: Value| {
            let args = json!({"id":id,"revision":claimed,"fields":{}}).to_string();
            let args = shown.bind("site_builder", &args).unwrap();
            serde_json::from_str::<Value>(&args).unwrap()["revision"].clone()
        };
        assert_eq!(bound("home", json!(6)), 5);
        assert_eq!(bound("about", Value::Null), 2);
        assert_eq!(bound("terms", json!(1)), 3);
        assert_eq!(bound("imprint", json!(9)), 4);
        // A record the model never saw has no starting version; its claim is not evidence.
        assert_eq!(bound("new", json!(9)), Value::Null);
        assert_eq!(shown.bind("site_builder", "{").unwrap(), "{");
    }
    #[test]
    fn a_definition_is_bound_to_the_earliest_version_the_model_read() {
        let shown: Shown = view(&json!({"toolTrace":[
            {"tool":"automation.list","input":{},"result":{"flows":[{"id":"welcome","revision":4,"data":{}}],
                "rules":[{"id":"welcome","revision":2,"data":{}}],"promotions":{"omitted":true}}},
            {"tool":"automation.list","input":{},"result":{"flows":[{"id":"welcome","revision":5,"data":{}}]}}]}));
        let bound = |kind: &str, id: &str, claimed: i64| {
            let args = json!({"kind":kind,"id":id,"revision":claimed,"data":{}}).to_string();
            let args = shown.bind_definition(&args)?;
            veyndo_core::Result::Ok(
                serde_json::from_str::<Value>(&args).unwrap()["revision"].clone(),
            )
        };
        assert_eq!(bound("flows", "welcome", 5).unwrap(), 4);
        assert_eq!(bound("rules", "welcome", 5).unwrap(), 2);
        // A new definition is named as one; a change to what the model never read has no starting version.
        assert_eq!(bound("flows", "new", 0).unwrap(), 0);
        for (kind, id) in [("flows", "other"), ("promotions", "spring")] {
            assert_eq!(bound(kind, id, 3).unwrap_err().0.as_u16(), 400);
        }
    }
}
