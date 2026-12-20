//! Machine-readable project template catalog shared by CLI and project assistant (K04).
use crate::Check;
use crate::profile::BusinessModelProfile;
use serde::{Deserialize, Serialize};

/// One selectable project starter template in the shared catalog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateEntry {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub start_command: String,
    pub profile_id: Option<String>,
    pub min_host_version: String,
}

/// Complete template catalog serialized for CLI (`--templates`) and UI wizards alike.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateCatalog {
    pub format: u32,
    pub templates: Vec<TemplateEntry>,
}

const EMBEDDED_CATALOG: &str = include_str!("../../../templates/projects.json");

impl TemplateCatalog {
    pub fn load_embedded() -> Check<Self> {
        let catalog: Self = serde_json::from_str(EMBEDDED_CATALOG)
            .map_err(|e| format!("templates/projects.json: {e}"))?;
        if catalog.format != 1 || catalog.templates.is_empty() {
            return Err("templates/projects.json: invalid format or empty catalog".into());
        }
        Ok(catalog)
    }

    pub fn find(&self, id: &str) -> Option<&TemplateEntry> {
        self.templates.iter().find(|t| t.id == id)
    }

    /// Resolve a catalog template's built-in profile if it is backed by a business-model profile.
    pub fn resolve_profile(&self, id: &str) -> Option<BusinessModelProfile> {
        let entry = self.find(id)?;
        let pid = entry.profile_id.as_deref()?;
        BusinessModelProfile::builtin(pid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_template_catalog_covers_empty_full_and_all_six_core_profiles() {
        let catalog = TemplateCatalog::load_embedded().unwrap();
        for id in [
            "empty",
            "full",
            "physical-goods",
            "digital-access",
            "rental",
            "subscription",
            "usage-billing",
            "combined-messdienst",
        ] {
            let entry = catalog.find(id).expect(id);
            assert!(entry.start_command.contains(id));
            if let Some(pid) = &entry.profile_id {
                assert!(
                    BusinessModelProfile::builtin(pid).is_some(),
                    "missing builtin profile for {pid}"
                );
            }
        }
    }
}
