use std::{env, fs, path::Path};

include!("src/acl.rs");

/// Lists `instances/*.json` as `include_str!` entries, so a new instance is just a new file.
fn embed_instances() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../instances");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(&dir).expect("instances/").map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    let items: String = files.iter().map(|p| format!("include_str!({:?}),\n", p.canonicalize().unwrap())).collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("instances.rs"), format!("&[\n{items}]")).unwrap();
}

fn main() {
    embed_instances();
    println!("cargo:rerun-if-changed=src/acl.rs");
    // One inlined plugin per feature (and one for the picker): its commands get `<feature>:allow-<command>` permissions.
    let mut attributes = tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[]));
    for (feature, commands) in PAGE_COMMANDS.iter().chain(PICKER_COMMANDS) {
        attributes = attributes.plugin(feature, tauri_build::InlinedPlugin::new().commands(commands));
    }
    tauri_build::try_build(attributes).expect("tauri build");
}
