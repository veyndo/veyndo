//! Release contracts for the typed in-process registry. Only trusted build adapters can supply code.
//! A project names a release and connects its ports. It cannot provide code, callbacks or privileges.
use crate::{Check, plan, tasks::TaskSpec};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub use crate::local::{Context, Installed, Registry};

/// One typed pure operation per release. Stateful capabilities stay on the authenticated server.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CapabilitySpec {
    pub id: String,
    pub version: String,
    pub description: String,
    pub input_schema: serde_json::Value,
    pub output_schema: serde_json::Value,
    #[serde(default)]
    pub units: BTreeSet<String>,
    #[serde(default)]
    pub consumes: BTreeMap<String, Port>,
    #[serde(default)]
    pub tasks: Vec<TaskSpec>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Port {
    pub version: String,
    pub optional: bool,
    /// Pin the input/output contract as well as the compatible capability version.
    pub schema_hash: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ModuleRelease {
    pub publisher: String,
    pub provider: String,
    pub capability: CapabilitySpec,
    pub artifact_digest: String,
}

pub(crate) fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.split('.').all(|segment| {
            segment.starts_with(|c: char| c.is_ascii_lowercase())
                && segment.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-')
                })
        })
}

pub(crate) fn sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl CapabilitySpec {
    pub fn schema_hash(&self) -> String {
        plan::digest(&(&self.input_schema, &self.output_schema))
    }
}

impl ModuleRelease {
    pub(crate) fn contract_digest(&self) -> String {
        let c = &self.capability;
        // Preserve the published format-1 checksums of the existing single-function adapter.
        if self.publisher == "embedded"
            && self.provider == c.id
            && c.units.is_empty()
            && c.tasks.is_empty()
            && c.consumes.is_empty()
        {
            return plan::digest(&serde_json::json!({"name":c.id,"version":c.version,
                "description":c.description,"inputSchema":c.input_schema,"outputSchema":c.output_schema}));
        }
        plan::digest(self)
    }

    pub fn artifact_digest(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    pub(crate) fn validate(&self) -> Check<()> {
        let c = &self.capability;
        if !identifier(&self.provider)
            || !identifier(&self.publisher)
            || !identifier(&c.id)
            || !c.id.contains('.')
            || Version::parse(&c.version).is_err()
            || c.description.trim().is_empty()
            || !c.input_schema.is_object()
            || !c.output_schema.is_object()
            || !sha256(&self.artifact_digest)
            || c.units
                .iter()
                .any(|u| u.trim() != u || u.is_empty() || u.len() > 64)
        {
            return Err(format!("invalid local contract {}", c.id));
        }
        for (port, requirement) in &c.consumes {
            if !identifier(port)
                || !port.contains('.')
                || VersionReq::parse(&requirement.version).is_err()
                || !sha256(&requirement.schema_hash)
            {
                return Err(format!("{} -> {port}: invalid port", self.provider));
            }
        }
        let mut ids = BTreeSet::new();
        for task in &c.tasks {
            task.validate()?;
            if !ids.insert(&task.id)
                || task.actions.iter().any(|action| {
                    action.operation != c.id
                        || action.contract.is_some()
                        || action.requires_approval
                        || !action.required_permissions.is_empty()
                })
            {
                return Err(format!("{}: invalid pure task {}", self.provider, task.id));
            }
        }
        Ok(())
    }
}
