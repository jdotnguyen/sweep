//! Validates every rule pack and embeds them in the binary. An invalid rule
//! fails the build with the pack, the rule and the problem.

#[path = "src/rules/model.rs"]
#[allow(dead_code)]
mod model;

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let rules_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rules");
    println!("cargo:rerun-if-changed={}", rules_dir.display());

    let mut files = Vec::new();
    collect(&rules_dir, &mut files);
    files.sort();

    let mut packs = Vec::new();
    let mut errors = Vec::new();
    for file in &files {
        println!("cargo:rerun-if-changed={}", file.display());
        let name = file.strip_prefix(&rules_dir).unwrap().to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(file).unwrap();
        match model::parse_pack(&text) {
            Ok(rules) => packs.push((name, rules)),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    errors.extend(model::validate(&packs));
    if !errors.is_empty() {
        for error in &errors {
            println!("cargo:warning=rules: {error}");
        }
        panic!("{} problem(s) in rules/ — see the warnings above", errors.len());
    }

    let mut out = String::from("pub static PACKS: &[(&str, &str)] = &[\n");
    for file in &files {
        let name = file.strip_prefix(&rules_dir).unwrap().to_string_lossy().replace('\\', "/");
        let abs = fs::canonicalize(file).unwrap();
        let abs = abs.to_string_lossy();
        let abs = abs.strip_prefix(r"\\?\").unwrap_or(&abs);
        out.push_str(&format!("    ({name:?}, include_str!({abs:?})),\n"));
    }
    out.push_str("];\n");
    let dest = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("packs.rs");
    fs::write(dest, out).unwrap();

    tauri_build::build()
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "yaml") {
            out.push(path);
        }
    }
}
