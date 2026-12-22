//! Operations a Glass experience must offer. The server derives them from the model; the sources declare them and the browser check finds them on the page.
use crate::Check;
use crate::action_space::task_spec_for_capability;
use crate::tasks::SurfaceChannel;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The file in which every experience declares the operations its page offers.
pub const OPERATIONS_FILE: &str = "src/operations.json";
/// What a buyer needs from the first look to a binding agreement.
const PURCHASE_PATH: [&str; 4] = [
    "discover_offers",
    "reserve_allocation",
    "request_quote",
    "commit_agreement",
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredOperation {
    pub operation: String,
}

/// The mandatory operations of one surface. Buyer surfaces get the purchase part, the admin surface everything the model needs.
pub fn required_operations<'a>(
    surface: &str,
    capabilities: impl IntoIterator<Item = &'a str>,
    has_obligations: bool,
) -> Vec<String> {
    let admin = surface == "admin";
    let channel = match surface {
        "admin" => SurfaceChannel::Admin,
        "embed" => SurfaceChannel::Embed,
        _ => SurfaceChannel::Storefront,
    };
    let mut required: BTreeSet<String> = capabilities
        .into_iter()
        .map(task_spec_for_capability)
        .filter(|task| task.channels.contains(&channel))
        .flat_map(|task| task.actions)
        .filter_map(|action| {
            action
                .operation
                .strip_prefix("commerce.eis.")
                .map(str::to_string)
        })
        // Inspecting the action space is what the page itself does, not something a person operates.
        .filter(|verb| verb != "inspect_action_space")
        .filter(|verb| admin || PURCHASE_PATH.contains(&verb.as_str()))
        .collect();
    if has_obligations {
        let agreement: &[&str] = if admin {
            &["submit_attestation"]
        } else {
            &["request_quote", "commit_agreement"]
        };
        required.extend(agreement.iter().map(|verb| (*verb).to_string()));
    }
    required.into_iter().collect()
}

/// The declaration a generated page carries.
pub fn declaration(required: &[String]) -> Check<String> {
    let declared: Vec<_> = required
        .iter()
        .map(|operation| DeclaredOperation {
            operation: operation.clone(),
        })
        .collect();
    serde_json::to_string(&declared).map_err(|e| e.to_string())
}

/// The operations the sources declare.
pub fn declared_operations(sources: &BTreeMap<String, String>) -> Check<Vec<String>> {
    let raw = sources.get(OPERATIONS_FILE).ok_or_else(|| {
        format!("{OPERATIONS_FILE} is missing: declare the operations the page offers")
    })?;
    serde_json::from_str::<Vec<DeclaredOperation>>(raw)
        .map(|list| list.into_iter().map(|d| d.operation).collect())
        .map_err(|e| format!("{OPERATIONS_FILE} is invalid: {e}"))
}

/// Refuses sources that leave out an operation the model needs on this surface.
pub fn check_required_operations(
    sources: &BTreeMap<String, String>,
    required: &[String],
) -> Check<()> {
    let declared = declared_operations(sources)?;
    match required.iter().find(|r| !declared.contains(r)) {
        Some(missing) => Err(format!(
            "the experience omits the mandatory operation '{missing}' of its business model"
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{OPERATIONS_FILE, check_required_operations, declaration, required_operations};
    use std::collections::BTreeMap;

    #[test]
    fn the_model_decides_what_a_surface_must_offer() {
        let retail = ["catalog.read", "pricing.quote", "orders.manage"];
        assert_eq!(
            required_operations("storefront", retail, true),
            ["commit_agreement", "discover_offers", "request_quote"]
        );
        assert_eq!(
            required_operations("embed", ["pricing.allocate"], false),
            ["reserve_allocation"]
        );
        assert_eq!(
            required_operations("admin", ["orders.manage", "metering.usage"], true),
            ["close_billing_period", "submit_attestation"]
        );
        assert!(required_operations("admin", ["unheard.of"], false).is_empty());
    }

    #[test]
    fn an_operation_named_only_in_the_code_is_not_declared() {
        let required = vec!["commit_agreement".to_string()];
        let mut sources = BTreeMap::from([(
            "src/App.tsx".to_string(),
            "// commit_agreement comes later".to_string(),
        )]);
        assert!(check_required_operations(&sources, &required).is_err());
        sources.insert(OPERATIONS_FILE.into(), "[]".into());
        let refused = check_required_operations(&sources, &required).unwrap_err();
        assert!(refused.contains("commit_agreement"), "{refused}");
        sources.insert(OPERATIONS_FILE.into(), declaration(&required).unwrap());
        check_required_operations(&sources, &required).unwrap();
    }
}
