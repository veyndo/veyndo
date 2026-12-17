//! Packaged servers load their own verified web assets independently of the caller's working directory.
use super::{COMPILED, PROJECT, plan};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WebManifest {
    lock_sha256: String,
    studio: Vec<String>,
    files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DigestField {
    lock_sha256: String,
}

fn inventory(base: &Path, dir: &Path, files: &mut BTreeMap<String, String>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            inventory(base, &path, files)?;
        } else if kind.is_file() {
            let name = path
                .strip_prefix(base)
                .unwrap()
                .to_str()
                .expect("Invalid asset path")
                .replace('\\', "/");
            let mut hash = Sha256::new();
            std::io::copy(&mut fs::File::open(&path)?, &mut hash)?;
            files.insert(name, format!("{:x}", hash.finalize()));
        } else {
            return Err(std::io::Error::other("Expected a regular web asset"));
        }
    }
    Ok(())
}

fn resolve(base: &Path) -> PathBuf {
    let manifest = base.join("ui.json");
    let lock = base.join("project.lock.json");
    if !manifest.try_exists().expect("Cannot inspect web manifest")
        && !lock.try_exists().expect("Cannot inspect project lock")
    {
        return PathBuf::from("frontend/dist");
    }
    let ui: WebManifest =
        serde_json::from_slice(&fs::read(manifest).expect("Missing web manifest"))
            .expect("Invalid web manifest");
    let bytes = fs::read(lock).expect("Missing packaged project lock");
    let frozen = serde_json::from_slice(&bytes).expect("Invalid packaged project lock");
    let checked =
        plan::verified(&PROJECT.0, frozen).expect("Packaged project differs from this build");
    let digest: DigestField = serde_json::from_slice(&bytes).expect("Missing project digest");
    assert_eq!(
        ui.lock_sha256, digest.lock_sha256,
        "UI and project locks differ"
    );
    let studio: BTreeSet<_> = COMPILED
        .values()
        .flat_map(|m| m.studio.iter().cloned())
        .collect();
    assert!(
        COMPILED
            .keys()
            .all(|n| checked.selected.modules.contains(n))
            && studio.into_iter().eq(ui.studio),
        "Studio selection differs from this build"
    );
    let dist = base.join("frontend/dist");
    let mut files = BTreeMap::new();
    inventory(&dist, &dist, &mut files).expect("Cannot inspect web assets");
    assert!(
        files.contains_key("index.html") && files == ui.files,
        "Web assets disagree with the project manifest"
    );
    dist
}

pub(crate) fn web_root() -> &'static Path {
    static ROOT: LazyLock<PathBuf> = LazyLock::new(|| {
        let exe = std::env::current_exe().expect("Cannot locate server");
        resolve(exe.parent().expect("Missing application directory"))
    });
    &ROOT
}
