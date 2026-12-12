//! Portable source snapshots. Only operator supplied keys are authoritative.
//! A signature binds provenance. Compilation and admission remain with the host.
use super::{Failure, Outcome, Value, hash, json, read};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use clap::Subcommand;
use ring::signature::{ED25519, UnparsedPublicKey};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const FORMAT: &str = "veyndo.mirror/1";

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Write one deterministic public file from native signing results. Embedded keys are ignored
    Build {
        #[arg(long)]
        keys: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(required = true, num_args=1..=128)]
        signed: Vec<PathBuf>,
    },
    /// List verified sources. Pass - to read a snapshot on stdin
    Search {
        snapshot: PathBuf,
        #[arg(long)]
        keys: PathBuf,
        #[arg(long)]
        port: Option<String>,
        #[arg(long)]
        publisher: Option<String>,
    },
    /// Attach explicit source digests to an unsigned request. Does not grant approval
    Pull {
        snapshot: PathBuf,
        #[arg(long)]
        keys: PathBuf,
        #[arg(long)]
        request: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, required = true)]
        pin: Vec<String>,
    },
}

fn field<'a>(object: &'a Value, name: &str) -> Outcome<&'a str> {
    object[name]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| Failure::invalid("Missing mirror field"))
}

fn verify(bundle: &Value, keys: &Value) -> Outcome<Value> {
    let source = &bundle["source"];
    let meta = &bundle["metadata"];
    let lock = &bundle["lock"];
    let publisher = field(meta, "publisher")?;
    let key_id = field(meta, "keyId")?;
    let id = field(source, "id")?;
    let version = field(source, "version")?;
    let port = field(source, "port")?;
    if !id.starts_with(&format!("{publisher}_"))
        || !bundle.as_object().is_some_and(|o| o.len() == 6)
        || lock["compiler"] != "veyndo.examples/1"
        || lock["source"] != hash(source)
    {
        return Err(Failure::invalid(
            "Unexpected namespace, compiler, envelope or source hash",
        ));
    }
    let public = keys
        .get(publisher)
        .and_then(|v| v.get(key_id))
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::invalid("Unregistered or revoked publisher key"))?;
    let decode = |value: &str| {
        STANDARD
            .decode(value)
            .map_err(|_| Failure::invalid("Invalid signature encoding"))
    };
    let commitment = hash(&json!([
        meta,
        lock,
        field(bundle, "manifestSignature")?,
        field(bundle, "contractSignature")?
    ]));
    UnparsedPublicKey::new(&ED25519, decode(public)?)
        .verify(
            format!("veyndo.source/1\n{commitment}").as_bytes(),
            &decode(field(bundle, "signature")?)?,
        )
        .map_err(|_| Failure::invalid("Publisher signature mismatch"))?;
    Ok(
        json!({"pin":hash(bundle), "id":id, "version":version, "port":port, "publisher":publisher,
        "keyId":key_id,"keyFingerprint":hash(&json!(public)), "license":meta["license"],
        "host":meta["host"], "consumes":source["consumes"], "title":source["title"],
        "agentRead":source["agentRead"],"upgradeNotes":meta["upgradeNotes"]}),
    )
}

// An index is derived, never trusted. Refuse two claims to a single release.
fn catalogue(bundles: Vec<Value>, keys: &Value) -> Outcome<BTreeMap<String, (Value, Value)>> {
    if !(1..=128).contains(&bundles.len()) {
        return Err(Failure::invalid("Expected 1 to 128 signed sources"));
    }
    let mut releases = BTreeSet::new();
    let mut entries = BTreeMap::new();
    for bundle in bundles {
        let row = verify(&bundle, keys)?;
        let key = (
            field(&row, "id")?.to_owned(),
            field(&row, "version")?.to_owned(),
        );
        if !releases.insert(key) {
            return Err(Failure::invalid("Duplicate or conflicting package release"));
        }
        entries.insert(hash(&bundle), (row, bundle));
    }
    Ok(entries)
}

fn snapshot(path: &Path) -> Outcome<Vec<Value>> {
    let mut document = if path == Path::new("-") {
        let mut bytes = vec![];
        std::io::stdin()
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .map_err(|_| Failure::invalid("Cannot read snapshot"))?;
        if bytes.len() > 1_048_576 {
            return Err(Failure::invalid("Snapshot exceeds 1 MiB"));
        }
        serde_json::from_slice(&bytes).map_err(|_| Failure::invalid("Expected JSON snapshot"))?
    } else {
        read(path)?
    };
    if document["format"] != FORMAT || !document.as_object().is_some_and(|o| o.len() == 2) {
        return Err(Failure::invalid("Expected veyndo.mirror/1"));
    }
    document["bundles"]
        .as_array_mut()
        .map(std::mem::take)
        .ok_or_else(|| Failure::invalid("Expected signed bundles"))
}

fn save(path: &Path, value: &Value, limit: usize) -> Outcome {
    let bytes = value.to_string();
    if bytes.len() > limit {
        return Err(Failure::invalid("Output exceeds protocol size limit"));
    }
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|_| Failure::invalid("Choose a new output file"))?;
    if file
        .write_all(bytes.as_bytes())
        .and_then(|_| file.sync_all())
        .is_err()
    {
        let _ = std::fs::remove_file(path);
        return Err(Failure::invalid("Cannot write output file"));
    }
    Ok(())
}

fn attach(request: &mut Value, selected: Vec<Value>, keys: &Value) -> Outcome {
    if request["format"] != 4 || request.get("ticket").is_some() || !request["checks"].is_array() {
        return Err(Failure::invalid(
            "Expected a format 4 request with independent checks and no review ticket",
        ));
    }
    let mut mirror = request.get("mirror").cloned().unwrap_or(json!([]));
    let bundles = mirror
        .as_array_mut()
        .ok_or_else(|| Failure::invalid("Expected a mirror array"))?;
    bundles.extend(selected);
    if bundles.len() > 12 {
        return Err(Failure::invalid("At most twelve mirror entries"));
    }
    let modules = request["modules"]
        .as_array_mut()
        .ok_or_else(|| Failure::invalid("Expected a modules array"))?;
    let mut ids = BTreeSet::new();
    let mut ports = BTreeSet::new();
    if modules.len() > 8 {
        return Err(Failure::invalid("At most eight modules"));
    }
    for module in modules.iter() {
        if !ids.insert(field(module, "id")?.to_owned())
            || !ports.insert(field(module, "port")?.to_owned())
        {
            return Err(Failure::invalid("Duplicate module or port in request"));
        }
    }
    let mut pinned = BTreeSet::new();
    let mut ordered = vec![];
    for (_, (_, bundle)) in catalogue(std::mem::take(bundles), keys)? {
        let source = &bundle["source"];
        let id = field(source, "id")?;
        if !pinned.insert(id.to_owned()) {
            return Err(Failure::invalid(
                "Only one release per module can be pinned",
            ));
        }
        if let Some(m) = modules.iter().find(|m| m["id"] == id) {
            let mut normalized = m.clone();
            for (name, default) in [
                ("agentRead", json!(false)),
                ("immutable", json!([])),
                ("consumes", json!([])),
            ] {
                if normalized.get(name).is_none() {
                    normalized[name] = default;
                }
            }
            if &normalized != source {
                return Err(Failure::invalid(
                    "Pinned source would replace a different module",
                ));
            }
        } else {
            if !ports.insert(field(source, "port")?.to_owned()) || modules.len() >= 8 {
                return Err(Failure::invalid("Port collision or module limit exceeded"));
            }
            modules.push(source.clone());
        }
        ordered.push(bundle);
    }
    // Pin order cannot depend on how many independent mirrors delivered these
    // releases. Preserve locally authored modules in their original positions.
    let mut canonical = ordered.iter();
    for module in modules.iter_mut() {
        if pinned.contains(field(module, "id")?) {
            let bundle = canonical
                .next()
                .ok_or_else(|| Failure::invalid("Invalid pin set"))?;
            *module = bundle["source"].clone();
        }
    }
    request["mirror"] = Value::Array(ordered);
    Ok(())
}

pub(super) fn run(action: Command) -> Outcome<Value> {
    match action {
        Command::Build {
            keys,
            output,
            signed,
        } => {
            let mut input = vec![];
            let mut size = 0usize;
            for file in signed {
                let mut signer = read(&file)?;
                let bundle = signer
                    .get_mut("bundle")
                    .map(Value::take)
                    .ok_or_else(|| Failure::invalid("Expected a native signing result"))?;
                size += bundle.to_string().len();
                if size > 1_048_576 {
                    return Err(Failure::invalid(
                        "Split large catalogues into smaller snapshots",
                    ));
                }
                input.push(bundle);
            }
            let entries = catalogue(input, &read(&keys)?)?;
            let bundles: Vec<_> = entries.into_values().map(|(_, bundle)| bundle).collect();
            let document = json!({"format":FORMAT,"bundles":bundles});
            save(&output, &document, 1_048_576)?;
            Ok(json!({"snapshot":hash(&document),"count":bundles.len(),"published":false}))
        }
        Command::Search {
            snapshot: path,
            keys,
            port,
            publisher,
        } => {
            let entries = catalogue(snapshot(&path)?, &read(&keys)?)?;
            let rows: Vec<_> = entries
                .into_values()
                .map(|(row, _)| row)
                .filter(|row| {
                    port.as_ref().is_none_or(|v| row["port"] == v.as_str())
                        && publisher
                            .as_ref()
                            .is_none_or(|v| row["publisher"] == v.as_str())
                })
                .collect();
            Ok(json!({"sources":rows,"provenanceChecked":true,"admissionChecked":false}))
        }
        Command::Pull {
            snapshot: path,
            keys,
            request,
            output,
            pin,
        } => {
            let keys = read(&keys)?;
            let mut entries = catalogue(snapshot(&path)?, &keys)?;
            let mut selected = vec![];
            for digest in &pin {
                let (_, bundle) = entries
                    .remove(digest)
                    .ok_or_else(|| Failure::invalid("Duplicate or unavailable source pin"))?;
                selected.push(bundle);
            }
            let mut document = read(&request)?;
            attach(&mut document, selected, &keys)?;
            save(&output, &document, 262_144)?;
            Ok(
                json!({"request":hash(&document),"selected":pin,"installed":false,"admissionChecked":false}),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn vector() -> (Value, Value) {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[23; 32]).unwrap();
        let keys = json!({"alpha":{"one":STANDARD.encode(pair.public_key().as_ref())}});
        let source = json!({"id":"alpha_work","port":"work","version":"1.0.0","consumes":[],"immutable":[],"agentRead":false});
        let metadata = json!({"publisher":"alpha","keyId":"one"});
        let lock = json!({"compiler":"veyndo.examples/1","source":hash(&source)});
        let commitment = hash(&json!([metadata, lock, "m", "c"]));
        let signature = pair.sign(format!("veyndo.source/1\n{commitment}").as_bytes());
        let bundle = json!({"metadata":metadata,"source":source,"lock":lock,
            "signature":STANDARD.encode(signature.as_ref()),"manifestSignature":"m","contractSignature":"c"});
        (bundle, keys)
    }

    #[test]
    fn source_rehash_cannot_replace_the_publishers_signature() {
        let (mut bundle, keys) = vector();
        assert!(verify(&bundle, &keys).is_ok());
        bundle["source"]["agentRead"] = json!(true);
        bundle["lock"]["source"] = json!(hash(&bundle["source"]));
        assert!(verify(&bundle, &keys).is_err());
    }
    #[test]
    fn ignore_embedded_authority_and_reject_a_revoked_release() {
        let (bundle, keys) = vector();
        assert!(verify(&bundle, &json!({})).is_err());
        assert!(catalogue(vec![bundle.clone(), bundle.clone()], &keys).is_err());
        let mut bundle = bundle;
        bundle["publisherKeys"] = keys.clone();
        assert!(verify(&bundle, &keys).is_err());
    }
    #[test]
    fn hydrate_defaults_without_overwriting_local_changes_or_ticket() {
        let (bundle, keys) = vector();
        let draft = json!({"format":4,"modules":[{"id":"alpha_work","port":"work","version":"1.0.0"}],"checks":[]});
        for (field, value) in [
            ("port", json!("different")),
            ("agentRead", json!(true)),
            ("id", json!("other")),
        ] {
            let mut changed = draft.clone();
            changed["modules"][0][field] = value;
            assert!(attach(&mut changed, vec![bundle.clone()], &keys).is_err());
        }
        let mut sealed = draft.clone();
        sealed["ticket"] = json!("review");
        assert!(attach(&mut sealed, vec![bundle.clone()], &keys).is_err());
        let mut accepted = draft;
        attach(&mut accepted, vec![bundle.clone()], &keys).unwrap();
        assert_eq!(accepted["modules"][0], bundle["source"]);
        assert_eq!(accepted["mirror"][0], bundle);
    }
}
