//! The ACL, built at startup from `acl.rs`: the ILIAS page (main window, active instance host only) and the local picker window.
use tauri::ipc::CapabilityBuilder;

use super::instance::active;
use crate::acl::{PAGE_COMMANDS, PICKER_COMMANDS};

/// `autologin:allow-remember-login`, ...: one permission per row command, in the feature's own namespace.
fn permissions(table: &[(&str, &[&str])]) -> Vec<String> {
    table
        .iter()
        .flat_map(|(feature, cmds)| cmds.iter().map(move |c| format!("{feature}:allow-{}", c.replace('_', "-"))))
        .collect()
}

pub fn page_permissions() -> Vec<String> {
    permissions(PAGE_COMMANDS)
}

pub fn picker_permissions() -> Vec<String> {
    permissions(PICKER_COMMANDS)
}

/// The picker window: local pages only, never a remote URL.
pub fn picker_capability() -> CapabilityBuilder {
    let cap = CapabilityBuilder::new("picker-window").window(super::picker::LABEL).local(true);
    picker_permissions().into_iter().fold(cap, CapabilityBuilder::permission)
}

pub fn page_remote_url() -> String {
    format!("https://{}/*", active().host)
}

pub fn page_capability() -> CapabilityBuilder {
    let cap = CapabilityBuilder::new("ilias-page").window("main").local(false).remote(page_remote_url());
    page_permissions().into_iter().fold(cap, CapabilityBuilder::permission)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
    }

    fn files_below(dir: &Path) -> Vec<PathBuf> {
        let Ok(rd) = fs::read_dir(dir) else { return vec![] };
        rd.flat_map(|e| {
            let p = e.unwrap().path();
            if p.is_dir() { files_below(&p) } else { vec![p] }
        })
        .collect()
    }

    fn feature_sources(id: &str) -> String {
        let dir = root().join("src/features").join(id);
        files_below(&dir).iter().filter(|p| p.extension().is_some_and(|x| x == "rs")).map(|p| fs::read_to_string(p).unwrap()).collect()
    }

    #[test]
    fn rows_are_feature_folders_with_plain_names() {
        let mut seen = vec![];
        for (feature, cmds) in PAGE_COMMANDS {
            assert!(root().join("src/features").join(feature).is_dir(), "{feature} is not a feature folder");
            assert!(!["core", "tauri", "opener", "dialog", "ilion"].contains(feature));
            assert!(!seen.contains(feature), "duplicate row {feature}");
            seen.push(feature);
            assert!(!cmds.is_empty());
            for c in *cmds {
                assert!(!c.is_empty() && c.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{c}");
            }
        }
    }

    #[test]
    fn permissions_are_exactly_the_four_prefixed_commands() {
        assert_eq!(
            page_permissions(),
            ["autologin:allow-remember-login", "autologin:allow-confirm-login", "downloader:allow-enqueue", "downloader:allow-open-folder"]
        );
        assert!(page_permissions().iter().all(|p| !p.starts_with("core:") && !p.starts_with("opener:") && !p.starts_with("dialog:")));
    }

    #[test]
    fn picker_gets_exactly_choose_instance_and_the_page_never_does() {
        assert_eq!(picker_permissions(), ["picker:allow-choose-instance"]);
        assert!(picker_permissions().iter().all(|p| p.starts_with("picker:") && !p.starts_with("core:")));
        assert!(page_permissions().iter().all(|p| !picker_permissions().contains(p) && !p.starts_with("picker:")));
        assert_eq!(super::super::picker::LABEL, "picker");
        assert!(!PAGE_COMMANDS.iter().any(|(f, _)| *f == "picker"));
    }

    #[test]
    fn picker_command_starts_with_the_picker_guard() {
        let src = fs::read_to_string(root().join("src/shell/picker.rs")).unwrap();
        let at = src.find("generate_handler![").unwrap() + "generate_handler![".len();
        assert_eq!(&src[at..src[at..].find(']').unwrap() + at], PICKER_COMMANDS[0].1.join(", "));
        let from = src.find("fn choose_instance(").unwrap();
        let body = &src[from..];
        assert!(body[body.find('{').unwrap() + 1..].trim_start().starts_with("picker_call(&window,"));
    }

    #[test]
    fn capability_is_scoped_to_the_active_host_only() {
        assert_eq!(page_remote_url(), format!("https://{}/*", active().host));
        assert!(!page_remote_url()[8..].contains('*') || page_remote_url().ends_with("/*"));
        assert_eq!(page_remote_url().matches('*').count(), 1);
    }

    #[test]
    fn no_static_permission_or_capability_files() {
        assert!(files_below(&root().join("capabilities")).is_empty(), "capabilities/ must not hold files");
        assert!(files_below(&root().join("permissions")).is_empty(), "permissions/ must not hold files");
        let conf: serde_json::Value = serde_json::from_str(&fs::read_to_string(root().join("tauri.conf.json")).unwrap()).unwrap();
        assert!(conf["app"]["security"].get("capabilities").is_none());
    }

    #[test]
    fn features_never_add_capabilities() {
        for p in files_below(&root().join("src/features")).iter().filter(|p| p.extension().is_some_and(|x| x == "rs")) {
            let s = fs::read_to_string(p).unwrap();
            assert!(!s.contains("add_capability") && !s.contains("CapabilityBuilder"), "{}", p.display());
        }
    }

    #[test]
    fn handlers_match_the_table_and_start_with_the_guard() {
        for (feature, cmds) in PAGE_COMMANDS {
            let src = feature_sources(feature);
            let at = src.find("generate_handler![").expect("generate_handler") + "generate_handler![".len();
            let listed: Vec<&str> = src[at..src[at..].find(']').unwrap() + at].split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
            assert_eq!(&listed, cmds, "{feature}: generate_handler! and acl.rs differ");
            for cmd in *cmds {
                let from = src.find(&format!("fn {cmd}(")).unwrap_or_else(|| panic!("{cmd} missing"));
                let body = &src[from..];
                let first = body[body.find('{').unwrap() + 1..].trim_start();
                assert!(first.starts_with("main_window_on(&window,"), "{cmd}: first statement must be the main_window_on guard");
            }
        }
    }

    /// Resolves the runtime capability against the real compiled ACL (no window, mock runtime):
    /// an unknown permission id fails here instead of at startup.
    #[test]
    fn runtime_capability_resolves_against_the_compiled_acl() {
        use tauri::Manager;
        let app = tauri::test::mock_builder().build(crate::context::<tauri::test::MockRuntime>()).expect("mock app");
        app.add_capability(page_capability()).expect("all page permissions exist");
        app.add_capability(picker_capability()).expect("all picker permissions exist");
    }
}
