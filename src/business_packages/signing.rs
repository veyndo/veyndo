//! The publisher signs a package on a machine of their own: the server gives the files away without a signature and never
//! sees the private key.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::io::Read;
use std::path::Path;
use veyndo_host::business_package::{
    Files, HEAD, Package, SIGNATURE, Signature, folders, message, signature_file,
};

const USAGE: &str = "Usage: veyndo --sign-package FOLDER KEY_ID < BASE64_SEED_FILE";

/// The files of the package in a folder: its head and everything in the folders of units. Everything else in a repository
/// is no part of it.
fn read(folder: &Path) -> std::io::Result<Files> {
    let mut files = Files::new();
    let head = folder.join(HEAD);
    if head.is_file() {
        files.insert(HEAD.into(), std::fs::read_to_string(head)?);
    }
    for units in folders() {
        let place = folder.join(units);
        if !place.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(place)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') {
                files.insert(
                    format!("{units}/{name}"),
                    std::fs::read_to_string(entry.path())?,
                );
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
    let files = read(folder).expect("Read the package folder");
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
    let statement = message(package.head.format, &publisher, &key_id, &digest);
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
