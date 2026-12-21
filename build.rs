//! Content identifier for two checkouts reporting the same release number.
//! Independent of .git, timestamps, absolute paths and CRLF conversion.
use std::{fs, path::Path};

fn collect(path: &Path, names: &mut Vec<String>) {
    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            collect(&entry.path(), names);
        } else if kind.is_file() {
            let name = entry.path().to_str().unwrap().replace('\\', "/");
            if [
                ".rs",
                ".gd",
                ".wgsl",
                ".gdshader",
                ".ths",
                ".txt",
                ".json",
                ".js",
                ".html",
            ]
            .iter()
            .any(|ext| name.ends_with(ext))
            {
                names.push(name);
            }
        }
    }
}

fn main() {
    let mut names = vec!["build.rs".into(), "Cargo.toml".into(), "Cargo.lock".into()];
    for dir in [
        "src",
        "crates/geom/src",
        "crates/io/src",
        "crates/render/src",
    ] {
        println!("cargo:rerun-if-changed={dir}");
        collect(Path::new(dir), &mut names);
        if let Some(parent) = dir.strip_suffix("/src") {
            names.push(format!("{parent}/Cargo.toml"));
        }
    }
    names.sort();
    // FNV-1a is just a drift indicator. It is not a signature.
    let mut id = 0xcbf29ce484222325u64;
    for name in names {
        if !name.contains("src/") {
            println!("cargo:rerun-if-changed={name}");
        }
        let source = fs::read_to_string(&name).unwrap().replace("\r\n", "\n");
        for byte in name.bytes().chain([0]).chain(source.bytes()).chain([0]) {
            id = (id ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    println!("cargo:rustc-env=THEO_SOURCE_ID={id:016x}");
}
