//! Version-pinned agreements that survive business-model upgrades and gate retirement of superseded providers (N06).
use crate::Check;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Immutable version binding frozen when an agreement is signed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgreementBinding {
    pub agreement_id: String,
    pub model_id: String,
    pub model_version: String,
    pub compiled_digest: String,
    /// Exact provider versions bound when the agreement was concluded.
    pub providers: BTreeMap<String, String>,
    pub open_obligations: u64,
}

impl AgreementBinding {
    pub fn is_open(&self) -> bool {
        self.open_obligations > 0
    }
}

/// Tracks active versioned agreements so model upgrades affect new agreements without breaking open ones.
#[derive(Default)]
pub struct AgreementLedger {
    agreements: BTreeMap<String, AgreementBinding>,
}

impl AgreementLedger {
    pub fn bind(&mut self, binding: AgreementBinding) -> Check<()> {
        if binding.agreement_id.trim().is_empty() || binding.compiled_digest.is_empty() {
            return Err("agreement requires non-empty id and compiled digest".into());
        }
        if self.agreements.contains_key(&binding.agreement_id) {
            return Err(format!("duplicate agreement {}", binding.agreement_id));
        }
        self.agreements
            .insert(binding.agreement_id.clone(), binding);
        Ok(())
    }

    pub fn settle_obligation(&mut self, agreement_id: &str) -> Check<u64> {
        let entry = self
            .agreements
            .get_mut(agreement_id)
            .ok_or_else(|| format!("unknown agreement {agreement_id}"))?;
        if entry.open_obligations == 0 {
            return Err(format!("agreement {agreement_id} has no open obligations"));
        }
        entry.open_obligations -= 1;
        Ok(entry.open_obligations)
    }

    pub fn get(&self, agreement_id: &str) -> Option<&AgreementBinding> {
        self.agreements.get(agreement_id)
    }

    /// A superseded provider version may only be retired once zero open agreements still pin it.
    pub fn can_retire_provider(&self, provider: &str, version: &str) -> Check<()> {
        let blocking: Vec<&str> = self
            .agreements
            .values()
            .filter(|a| {
                a.is_open() && a.providers.get(provider).map(String::as_str) == Some(version)
            })
            .map(|a| a.agreement_id.as_str())
            .collect();
        if !blocking.is_empty() {
            return Err(format!(
                "cannot retire {provider}@{version}: pinned by open agreements {}",
                blocking.join(", ")
            ));
        }
        Ok(())
    }
}

/// CLI entrypoint for `--agreement-retire-check LEDGER_JSON PROVIDER VERSION`.
pub fn run(args: Vec<String>) -> Check<String> {
    let [file, provider, version] = args.as_slice() else {
        return Err("usage: --agreement-retire-check LEDGER_JSON PROVIDER VERSION".into());
    };
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let bindings: Vec<AgreementBinding> =
        serde_json::from_slice(&bytes).map_err(|e| format!("{file}: {e}"))?;
    let mut ledger = AgreementLedger::default();
    for binding in bindings {
        ledger.bind(binding)?;
    }
    ledger.can_retire_provider(provider, version)?;
    serde_json::to_string_pretty(&serde_json::json!({
        "retirable": true,
        "provider": provider,
        "version": version,
    }))
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_upgrade_leaves_old_agreement_pinned_until_final_obligation_closes() {
        let mut ledger = AgreementLedger::default();
        ledger
            .bind(AgreementBinding {
                agreement_id: "agr-old".into(),
                model_id: "fleet".into(),
                model_version: "1.0.0".into(),
                compiled_digest: "d1".into(),
                providers: BTreeMap::from([("pricing".into(), "1.0.0".into())]),
                open_obligations: 1,
            })
            .unwrap();
        ledger
            .bind(AgreementBinding {
                agreement_id: "agr-new".into(),
                model_id: "fleet".into(),
                model_version: "2.0.0".into(),
                compiled_digest: "d2".into(),
                providers: BTreeMap::from([("pricing".into(), "2.0.0".into())]),
                open_obligations: 1,
            })
            .unwrap();

        assert_eq!(ledger.get("agr-old").unwrap().model_version, "1.0.0");
        assert_eq!(ledger.get("agr-new").unwrap().model_version, "2.0.0");
        assert!(ledger.can_retire_provider("pricing", "1.0.0").is_err());

        ledger.settle_obligation("agr-old").unwrap();
        assert!(ledger.can_retire_provider("pricing", "1.0.0").is_ok());
        assert!(ledger.can_retire_provider("pricing", "2.0.0").is_err());
    }
}
