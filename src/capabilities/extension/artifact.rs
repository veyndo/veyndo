//! Reproducible registry bundles. The existing app distribution signature and
//! contract signature remain mandatory. A third signature binds source and provenance.
use super::{Contract, Manifest, Module, Result, Value, bad, digest, json, package_contract};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use veyndo_app_model::distribution::Distribution;
use veyndo_app_platform::domain::{build_admission, distribution, manifest_validation};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Metadata {
    publisher: String,
    key_id: String,
    license: String,
    host: String,
    upgrade_notes: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Bundle {
    metadata: Metadata,
    source: Module,
    lock: Value,
    manifest_signature: String,
    contract_signature: String,
    signature: String,
}

pub(super) struct Artifact {
    pub manifest: Manifest,
    pub contract: Contract,
    pub source: Value,
    pub origin: Value,
}

impl Artifact {
    pub fn build(module: &Module) -> Result<Self> {
        if !veyndo_core::localized::valid_locale_key(&module.locale) {
            return Err(bad("Invalid language"));
        }
        let (source, manifest, contract) = module.compile().map_err(bad)?;
        let manifest: Manifest =
            serde_json::from_value(manifest).map_err(|_| bad("Invalid inferred manifest"))?;
        let contract =
            serde_json::from_value(contract).map_err(|_| bad("Invalid port contract"))?;
        build_admission::main_language(
            &manifest,
            &json!({(&module.locale):module.intent}),
            &module.locale,
        )?;
        let result = Self {
            manifest,
            contract,
            source,
            origin: json!({"kind":"generated"}),
        };
        result.validate(&json!({}))?;
        Ok(result)
    }
    fn validate(&self, keys: &Value) -> Result<()> {
        manifest_validation::validate(&self.manifest, keys)?;
        package_contract::validate(&self.manifest, &self.contract, keys)
    }
    fn lock(&self, module: &Module) -> Value {
        json!({"compiler":"veyndo.examples/1","source":digest(&json!(module)),"workspace":digest(&self.source),
            "manifest":digest(&json!(self.manifest)),"contract":digest(&json!(self.contract))})
    }
    fn distribution(&mut self, metadata: &Metadata, signature: String) {
        self.manifest.distribution = Some(Distribution {
            publisher: metadata.publisher.clone(),
            key_id: metadata.key_id.clone(),
            channel: "stable".into(),
            signature,
            dependencies: vec![],
        });
    }
}

impl Bundle {
    fn message(&self) -> Vec<u8> {
        format!(
            "veyndo.source/1\n{}",
            digest(&json!([
                self.metadata,
                self.lock,
                self.manifest_signature,
                self.contract_signature
            ]))
        )
        .into_bytes()
    }

    pub fn verify(&self, keys: &Value) -> Result<Artifact> {
        let meta = &self.metadata;
        if meta.license.trim().is_empty()
            || meta.license.len() > 100
            || meta.upgrade_notes.len() > 2048
            || !semver::VersionReq::parse(&meta.host).is_ok_and(|r| {
                r.matches(&semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap())
            })
        {
            return Err(bad("Registry license, notes or host compatibility invalid"));
        }
        let public = keys
            .get(&meta.publisher)
            .and_then(|v| v.get(&meta.key_id))
            .and_then(Value::as_str)
            .ok_or(bad("Unregistered or revoked publisher key"))?;
        let decode = |s: &str| {
            STANDARD
                .decode(s)
                .map_err(|_| bad("Invalid registry signature encoding"))
        };
        UnparsedPublicKey::new(&ED25519, decode(public)?)
            .verify(&self.message(), &decode(&self.signature)?)
            .map_err(|_| bad("Source provenance signature mismatch"))?;
        let mut built = Artifact::build(&self.source)?;
        if self.lock != built.lock(&self.source) {
            return Err(bad("Registry source did not reproduce the signed lock"));
        }
        built.distribution(meta, self.manifest_signature.clone());
        built.contract.signature = Some(self.contract_signature.clone());
        built.validate(keys)?;
        built.origin = json!({"kind":"registry","metadata":meta,"lock":self.lock,"keyFingerprint":digest(&json!(public))});
        Ok(built)
    }
}

fn seal(source: Module, metadata: Metadata, pair: &Ed25519KeyPair) -> Result<(Bundle, Value)> {
    let mut built = Artifact::build(&source)?;
    let lock = built.lock(&source);
    let keys = json!({(&metadata.publisher):{(&metadata.key_id):STANDARD.encode(pair.public_key().as_ref())}});
    built.distribution(&metadata, String::new());
    let sign = |bytes: &[u8]| STANDARD.encode(pair.sign(bytes).as_ref());
    let manifest_signature = sign(&distribution::message(&built.manifest));
    built.distribution(&metadata, manifest_signature.clone());
    let contract_signature = sign(&package_contract::message(&built.manifest, &built.contract));
    let mut bundle = Bundle {
        metadata,
        source,
        lock,
        manifest_signature,
        contract_signature,
        signature: String::new(),
    };
    bundle.signature = sign(&bundle.message());
    bundle.verify(&keys)?;
    Ok((bundle, keys))
}

pub(crate) fn sign(source: Value, metadata: Value) -> Result<Value> {
    use std::io::Read;
    let mut encoded = String::new();
    std::io::stdin()
        .take(100)
        .read_to_string(&mut encoded)
        .map_err(|_| bad("Read signing seed on stdin"))?;
    let mut seed = STANDARD
        .decode(encoded.trim())
        .map_err(|_| bad("Expected base64 Ed25519 seed on stdin"))?;
    let pair = Ed25519KeyPair::from_seed_unchecked(&seed);
    seed.fill(0);
    let (bundle, keys) = seal(
        serde_json::from_value(source).map_err(|_| bad("Expected one module"))?,
        serde_json::from_value(metadata).map_err(|_| bad("Expected package metadata"))?,
        &pair.map_err(|_| bad("Expected 32 byte signing seed"))?,
    )?;
    Ok(json!({"bundle":bundle,"publisherKeys":keys}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn publisher_and_provenance_must_survive_an_independent_rebuild() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let module = super::super::planner_tests::source()["modules"][0].clone();
        let metadata = json!({"publisher":"collective","keyId":"first","license":"MIT","host":">=0.1.0, <2.0.0","upgradeNotes":"First version"});
        let (mut bundle, keys) = seal(
            serde_json::from_value(module).unwrap(),
            serde_json::from_value(metadata).unwrap(),
            &pair,
        )
        .unwrap();
        assert!(bundle.verify(&json!({})).is_err());
        assert!(bundle.verify(&keys).is_ok());
        bundle.source.agent_read = !bundle.source.agent_read;
        assert!(bundle.verify(&keys).is_err());
        bundle.source.agent_read = !bundle.source.agent_read;
        bundle.metadata.license = "another".into();
        assert!(bundle.verify(&keys).is_err());
    }
}
