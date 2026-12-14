//! Generated conformance driver; invokes the same production policy functions as the commerce server.
use super::Request;
use serde_json::{Value, json};
use veyndo::verified_kernel::*;
pub(super) fn eval(request: &Request) -> Result<Value, String> {
    let args = &request.args;
    let n = |key: &str| args[key].as_u64().ok_or_else(|| format!("Invalid {key}"));
    let b = |key: &str| args[key].as_bool().ok_or_else(|| format!("Invalid {key}"));
    match request.function.as_deref() {
        Some("planning_request_admissible") => Ok(json!(planning_request_admissible(
            b("read_only")?,
            b("planning_post")?
        ))),
        Some("agent_preview_admissible") => Ok(json!(agent_preview_admissible(
            b("active")?,
            b("private_preview")?,
            b("personal")?,
            b("same_owner")?,
            b("current")?
        ))),
        Some("decision_admissible") => Ok(json!(decision_admissible(
            b("context")?,
            b("versions")?,
            b("identical")?,
            b("complete")?,
            b("satisfied")?
        ))),
        Some("delegation_admissible") => Ok(json!(delegation_admissible(
            b("contained")?,
            n("ceiling")?,
            n("reserved")?,
            n("requested")?
        ))),
        _ => Err("Unknown policy".into()),
    }
}
