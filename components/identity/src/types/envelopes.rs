//! Stable typed authentication envelopes; field validation remains in the shared credential owner.
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    pub email: String,
    pub password: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Register {
    pub email: String,
    pub name: String,
    pub password: String,
    pub workspace_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_name: Option<String>,
    /// The language the owner signs up in; the shop starts in it where new shops have it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// Built-in business models the shop starts with, by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub business_models: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Integration {
    pub name: String,
    pub permissions: Vec<String>,
    pub expires_in_days: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub non_expiring: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_budget: Option<veyndo_cognition::inference::budget::Budget>,
}
#[cfg(test)]
mod tests {
    use super::{Integration, Login, Register};

    #[test]
    fn credentials_have_a_known_shape() {
        assert!(serde_json::from_str::<Login>(r#"{"email":7,"password":false}"#).is_err());
        assert!(
            serde_json::from_str::<Login>(
                r#"{"email":"a@b.c","password":"long password","role":"owner"}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<Register>(
                r#"{"email":"a@b.c","name":"A","password":"long password","workspaceId":"example"}"#
            )
            .is_ok()
        );
        let opening = serde_json::from_str::<Register>(
            r#"{"email":"a@b.c","name":"A","password":"long password","workspaceId":"example","locale":"de-DE","businessModels":["rental"]}"#,
        )
        .unwrap();
        assert_eq!(opening.locale.as_deref(), Some("de-DE"));
        assert_eq!(opening.business_models, Some(vec!["rental".to_owned()]));
        assert!(
            serde_json::from_str::<Integration>(
                r#"{"name":"key","permissions":"owner","expiresInDays":1}"#
            )
            .is_err()
        );
    }
}
