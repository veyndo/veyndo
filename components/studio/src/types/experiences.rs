//! Immutable rendered content and the precise change an operator reviews.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_core::{Result, bad, hash};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Artifact {
    pub profile_id: String,
    pub artifact_digest: String,
    pub model_digest: String,
    pub html: String,
    pub metadata: Value,
}

impl Artifact {
    pub fn check(&self) -> Result<()> {
        if self.html.trim().is_empty()
            || self.html.len() > 1_048_576
            || hash(&self.html) != self.artifact_digest
        {
            return Err(bad("Invalid experience artifact or digest"));
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub profile_id: String,
    pub revision: String,
    pub artifact_digest: String,
    pub expected_active_digest: Option<String>,
    pub generation: i64,
    pub environment: String,
    pub rollback: bool,
    pub diff_digest: String,
}

impl Review {
    /// Include the generation to invalidate stale approvals even across A → B → A.
    pub fn new(
        tenant: &str,
        revision: &str,
        art: &Artifact,
        previous: Option<(i64, String)>,
        rollback: bool,
    ) -> Self {
        let (generation, expected_active_digest) =
            previous.map_or((1, None), |(n, d)| (n + 1, Some(d)));
        let environment = "storefront".to_owned();
        let mut metadata = art.metadata.clone();
        metadata.sort_all_objects();
        let diff_digest = hash(
            &serde_json::json!([
                "experience-change/v1",
                tenant,
                environment,
                art.profile_id,
                revision,
                generation,
                expected_active_digest,
                art.artifact_digest,
                art.model_digest,
                metadata,
                rollback
            ])
            .to_string(),
        );
        Self {
            profile_id: art.profile_id.clone(),
            revision: revision.to_owned(),
            artifact_digest: art.artifact_digest.clone(),
            expected_active_digest,
            generation,
            environment,
            rollback,
            diff_digest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Artifact, Review};
    use serde_json::json;
    use veyndo_core::hash;
    #[test]
    fn publish_exact_preview_digest() {
        let mut art = Artifact {
            profile_id: "shop".into(),
            artifact_digest: hash("html"),
            model_digest: "model".into(),
            html: "html".into(),
            metadata: json!({"source":"ok"}),
        };
        art.check().unwrap();
        let change = |tenant: &str, generation: i64, rollback: bool| {
            Review::new(
                tenant,
                "r",
                &art,
                Some((generation, "old".into())),
                rollback,
            )
            .diff_digest
        };
        let digest = change("a", 1, false);
        assert_ne!(digest, change("b", 1, false));
        assert_ne!(digest, change("a", 3, false));
        assert_ne!(digest, change("a", 1, true));
        art.html.push('!');
        assert!(art.check().is_err());
    }
}
