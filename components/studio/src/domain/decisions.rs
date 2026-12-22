//! The decisions a person sends with an approval: which side stays at each place a proposal and a person both changed.
use serde_json::Value;
use veyndo_core::document_merge::Decisions;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_identity::person;

/// Reads the decisions of a request. Only a person in their own session decides between their work and a proposal;
/// an integration, an app or an agent waits for them.
pub fn decisions(h: &RequestContext, sent: &Value) -> Result<Decisions> {
    if sent.is_null() {
        return Ok(Decisions::new());
    }
    if !person(h) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Only a person decides between their own change and a proposal".into(),
        ));
    }
    serde_json::from_value(sent.clone()).map_err(|_| {
        bad("Decisions name the revision they were made on and mine or ai for each place")
    })
}

#[cfg(test)]
mod tests {
    use super::decisions;
    use serde_json::{Value, json};
    use veyndo_core::RequestContext;

    #[test]
    fn only_a_person_decides_and_every_decision_names_its_revision() {
        let sent = json!({"app":{"revision":4,"decisions":{"/slug":"mine"}}});
        let mut h = RequestContext::new();
        assert!(decisions(&h, &Value::Null).unwrap().is_empty());
        assert_eq!(decisions(&h, &sent).unwrap_err().0.as_u16(), 403);
        h.principal.personal_session = true;
        assert_eq!(decisions(&h, &sent).unwrap()["app"].revision, 4);
        let unbound = json!({"app":{"decisions":{"/slug":"mine"}}});
        assert_eq!(decisions(&h, &unbound).unwrap_err().0.as_u16(), 400);
    }
}
