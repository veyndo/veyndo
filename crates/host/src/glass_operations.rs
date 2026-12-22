//! Operations a Glass experience must offer. The server derives them from the model; the sources declare them and the browser check finds them on the page.
use crate::Check;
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

/// The mandatory operations of one surface. `verbs` are the agreement verbs that the modules behind the model's capabilities declare.
/// Buyer surfaces get the purchase part, the admin surface everything the model needs.
pub fn required_operations<'a>(
    surface: &str,
    verbs: impl IntoIterator<Item = &'a str>,
    has_obligations: bool,
) -> Vec<String> {
    let admin = surface == "admin";
    let mut required: BTreeSet<&str> = verbs
        .into_iter()
        .filter(|verb| admin || PURCHASE_PATH.contains(verb))
        .collect();
    // An agreement is committed from a quote.
    if required.contains("commit_agreement") {
        required.insert("request_quote");
    }
    if has_obligations {
        required.extend(if admin {
            &["submit_attestation"][..]
        } else {
            &["request_quote", "commit_agreement"][..]
        });
    }
    required.into_iter().map(str::to_owned).collect()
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
        let retail = ["discover_offers", "request_quote", "submit_attestation"];
        assert_eq!(
            required_operations("storefront", retail, true),
            ["commit_agreement", "discover_offers", "request_quote"]
        );
        assert_eq!(
            required_operations("embed", ["reserve_allocation"], false),
            ["reserve_allocation"]
        );
        assert_eq!(
            required_operations("admin", ["close_billing_period"], true),
            ["close_billing_period", "submit_attestation"]
        );
        assert!(required_operations("storefront", ["submit_attestation"], false).is_empty());
        assert_eq!(
            required_operations("admin", ["commit_agreement"], false),
            ["commit_agreement", "request_quote"]
        );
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
