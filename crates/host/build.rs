//! Package declarative business profiles with the host without an application-side model switch.
use std::{env, fs, path::PathBuf};
fn main() {
    package("tasks");
    package("profiles");
}
fn package(folder: &str) {
    println!("cargo:rerun-if-changed={folder}");
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|file| file.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    let mut source = String::from("&[");
    for file in files {
        let id = file.file_stem().unwrap().to_str().unwrap();
        let data = fs::read_to_string(&file).unwrap();
        source.push_str(&format!("({id:?}, {data:?}),\n"));
    }
    source.push(']');
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(format!("{folder}.rs")),
        source,
    )
    .unwrap();
}
