//! The publisher signs a package on a machine of their own: the server gives the files away without a signature and never
//! sees the private key.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::io::Read;
use std::path::Path;
use veyndo_host::business_package::{
    Files, Package, SIGNATURE, Signature, message, signature_file,
};

const USAGE: &str = "Usage: veyndo --sign-package FOLDER KEY_ID < BASE64_SEED_FILE";

/// The files below a folder that belong to a package: `business.json`, `signature.json` and the JSON files one level
/// deeper. Everything else in a repository is no part of it.
fn read(folder: &Path) -> std::io::Result<Files> {
    fn json(path: &Path) -> bool {
        path.extension().is_some_and(|end| end == "json")
    }
    let mut files = Files::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_file() && json(&path) {
            files.insert(name, std::fs::read_to_string(&path)?);
        } else if path.is_dir() && !name.starts_with('.') {
            for entry in std::fs::read_dir(&path)? {
                let path = entry?.path();
                if path.is_file() && json(&path) {
                    let file = path
                        .file_name()
                        .map(|file| file.to_string_lossy().into_owned());
                    let text = std::fs::read_to_string(&path)?;
                    files.insert(format!("{name}/{}", file.unwrap_or_default()), text);
                }
            }
        }
    }
    Ok(files)
}

/// Signs the package in a folder with the seed on standard input and prints the public key. The seed is never printed.
pub(crate) fn sign() {
    let mut arguments = std::env::args().skip(2);
    let (folder, key_id) = arguments.next().zip(arguments.next()).expect(USAGE);
    let folder = Path::new(&folder);
    let mut files = read(folder).expect("Read the package folder");
    files.remove(SIGNATURE);
    let (package, _) = match Package::read(&files) {
        Ok(read) => read,
        Err(problem) => {
            eprintln!("No package: {} {}", problem.fault.name(), problem.file);
            std::process::exit(1);
        }
    };
    let mut secret = String::new();
    std::io::stdin()
        .take(100)
        .read_to_string(&mut secret)
        .expect("Read seed from stdin");
    let mut seed = STANDARD
        .decode(secret.trim())
        .expect("Base64 32-byte Ed25519 seed");
    secret.clear();
    let pair = Ed25519KeyPair::from_seed_unchecked(&seed).expect("32-byte Ed25519 seed");
    seed.fill(0);
    let digest = package.digest();
    let publisher = package.head.publisher.clone();
    let statement = message(&publisher, &key_id, &digest);
    let signature = Signature {
        signature: STANDARD.encode(pair.sign(&statement).as_ref()),
        publisher,
        key_id,
        digest: digest.clone(),
    };
    std::fs::write(folder.join(SIGNATURE), signature_file(&signature))
        .expect("Write the signature");
    println!(
        "{}",
        serde_json::json!({"digest": digest, "publisher": signature.publisher, "keyId": signature.key_id, "publicKey": STANDARD.encode(pair.public_key().as_ref())})
    );
}
