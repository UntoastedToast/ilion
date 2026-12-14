//! The ILIAS instance the app talks to: one JSON file per instance in `instances/`, embedded at build time.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Deserialize;

const DEFAULT_ID: &str = "uni-koeln";
const ENV: &str = "ILION_INSTANCE";
const FILES: &[&str] = include!(concat!(env!("OUT_DIR"), "/instances.rs"));

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub id: String,
    pub name: String,
    /// Plain hostname; the app only ever talks https to it.
    pub host: String,
    /// Starts and ends with `/`.
    pub base_path: String,
    pub client_id: String,
    /// Relative to `base_path`.
    pub login_path: String,
    /// Relative to `base_path`.
    pub startup_path: String,
    pub title_suffix: String,
}

impl Instance {
    pub fn login_path(&self) -> String {
        format!("{}{}", self.base_path, self.login_path)
    }

    pub fn startup_path(&self) -> String {
        format!("{}{}", self.base_path, self.startup_path)
    }

    /// What the page scripts get as `Ilion.instance` (no ids, no secrets).
    pub fn js_json(&self) -> String {
        serde_json::json!({
            "host": self.host,
            "base": self.base_path,
            "loginPath": self.login_path(),
            "startupPath": self.startup_path(),
            "titleSuffix": self.title_suffix,
        })
        .to_string()
    }
}

fn is_hostname(h: &str) -> bool {
    let label = |l: &str| {
        !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    h.len() <= 253 && h.contains('.') && h.split('.').all(label)
}

fn is_rel_path(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains("..") && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
}

fn is_token(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn validate(i: &Instance) -> Result<(), String> {
    let bad = |what: &str| Err(format!("Instanz {:?}: ungültiges Feld {what}", i.id));
    if !is_token(&i.id) || i.id.bytes().any(|b| b.is_ascii_uppercase() || b == b'_') {
        return bad("id");
    }
    if i.name.trim().is_empty() {
        return bad("name");
    }
    if !is_hostname(&i.host) {
        return bad("host");
    }
    let b = &i.base_path;
    if !(b.starts_with('/') && b.ends_with('/') && !b.contains("//") && !b.contains("..") && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c))) {
        return bad("basePath");
    }
    if !is_token(&i.client_id) {
        return bad("clientId");
    }
    if !is_rel_path(&i.login_path) {
        return bad("loginPath");
    }
    if !is_rel_path(&i.startup_path) {
        return bad("startupPath");
    }
    if i.title_suffix.trim().is_empty() || i.title_suffix.len() > 100 {
        return bad("titleSuffix");
    }
    Ok(())
}

fn parse_all(sources: &[&str]) -> Result<Vec<Instance>, String> {
    let mut all: Vec<Instance> = Vec::new();
    for src in sources {
        let i: Instance = serde_json::from_str(src).map_err(|e| format!("Instanzdatei ungültig: {e}"))?;
        validate(&i)?;
        if all.iter().any(|o| o.id == i.id) {
            return Err(format!("Instanz-ID {:?} doppelt", i.id));
        }
        all.push(i);
    }
    Ok(all)
}

/// Which instance to run: env id, else the stored id, else the only embedded one. `None` means: show the picker.
fn decide(ids: &[&str], env: Option<&str>, stored: Option<&str>) -> Result<Option<String>, String> {
    if let Some(id) = env {
        return if ids.contains(&id) { Ok(Some(id.into())) } else { Err(format!("Unbekannte ILIAS-Instanz {id:?} ({ENV}); Dateien liegen in instances/")) };
    }
    Ok(match (stored.filter(|s| ids.contains(s)), ids) {
        (Some(s), _) => Some(s.into()),
        (None, [only]) => Some((*only).into()),
        _ => None,
    })
}

/// The stored choice: one line holding exactly an embedded id; anything else counts as no choice.
fn parse_stored(text: &str, ids: &[&str]) -> Option<String> {
    let id = text.trim();
    ids.contains(&id).then(|| id.to_string())
}

const STORE: &str = "instance";

/// Same directory as Tauri's `app_config_dir()`; needed before the app exists.
pub fn config_dir(identifier: &str) -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join(identifier))
}

fn read_stored(dir: &Path, ids: &[&str]) -> Option<String> {
    parse_stored(&std::fs::read_to_string(dir.join(STORE)).ok()?, ids)
}

/// Written only by the picker command, after it checked the id.
pub fn write_stored(dir: &Path, id: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{STORE}.tmp"));
    std::fs::write(&tmp, format!("{id}\n"))?;
    std::fs::rename(tmp, dir.join(STORE))
}

static ALL: OnceLock<Vec<Instance>> = OnceLock::new();
static ACTIVE: OnceLock<&'static Instance> = OnceLock::new();

/// Every embedded instance (validated).
pub fn all() -> Result<&'static [Instance], String> {
    if ALL.get().is_none() {
        let _ = ALL.set(parse_all(FILES)?);
    }
    Ok(ALL.get().expect("just set"))
}

/// Picks the instance once (see `decide`). `Ok(None)`: no choice yet, show the picker. An unknown env id is an error.
pub fn init(config_dir: Option<&Path>) -> Result<Option<&'static Instance>, String> {
    if ACTIVE.get().is_none() {
        let all = all()?;
        let ids: Vec<&str> = all.iter().map(|i| i.id.as_str()).collect();
        // Tests always use the default instance.
        let env = if cfg!(test) { Some(DEFAULT_ID.to_string()) } else { std::env::var(ENV).ok() };
        let stored = config_dir.and_then(|d| read_stored(d, &ids));
        if let Some(id) = decide(&ids, env.as_deref(), stored.as_deref())? {
            let _ = ACTIVE.set(all.iter().find(|i| i.id == id).expect("id checked"));
        }
    }
    Ok(ACTIVE.get().copied())
}

/// The running instance, `None` while the picker is shown at first start.
pub fn current() -> Option<&'static Instance> {
    ACTIVE.get().copied()
}

pub fn active() -> &'static Instance {
    init(None).unwrap_or_else(|e| panic!("{e}")).expect("no active instance")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(over: &[(&str, &str)]) -> String {
        let mut v = serde_json::json!({
            "id": "x", "name": "X", "host": "ilias.example.org", "basePath": "/", "clientId": "c",
            "loginPath": "login.php", "startupPath": "ilias.php", "titleSuffix": ": X"
        });
        for (k, val) in over {
            v[k] = serde_json::json!(val);
        }
        v.to_string()
    }
    fn err(over: &[(&str, &str)]) -> bool {
        parse_all(&[&file(over)]).is_err()
    }

    #[test]
    fn every_shipped_file_is_valid_and_ids_are_unique() {
        let all = parse_all(FILES).unwrap();
        assert!(all.iter().any(|i| i.id == DEFAULT_ID));
    }

    #[test]
    fn shipped_files_match_the_folder() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../instances");
        let n = std::fs::read_dir(dir).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "json")).count();
        assert_eq!(n, FILES.len());
    }

    #[test]
    fn valid_sample_parses() {
        assert!(!err(&[]));
        assert!(!err(&[("basePath", "/ilias/")]));
    }

    #[test]
    fn rejects_hostile_hosts() {
        for h in ["", "localhost", "*.example.org", "https://a.example.org", "a.example.org/ilias", "u@a.example.org", "a.example.org:8443",
                  "A.example.org", "-a.example.org", "a..example.org", "a.example.org.", "a b.example.org", "[::1]", "127.0.0.1/x"] {
            assert!(err(&[("host", h)]), "{h}");
        }
    }

    #[test]
    fn rejects_bad_paths_ids_and_unknown_fields() {
        for p in ["", "ilias/", "/ilias", "//", "/a//b/", "/../", "/a b/", "/a?x/"] {
            assert!(err(&[("basePath", p)]), "{p}");
        }
        for p in ["", "/login.php", "../login.php", "login.php?x=1", "a b"] {
            assert!(err(&[("loginPath", p)]), "{p}");
            assert!(err(&[("startupPath", p)]), "{p}");
        }
        for id in ["", "A", "a b", "a/b", "a_b"] {
            assert!(err(&[("id", id)]), "{id}");
        }
        assert!(err(&[("clientId", "a b")]));
        assert!(parse_all(&[&file(&[]).replace("}", ", \"extra\": 1}")]).is_err());
        assert!(parse_all(&[&file(&[]), &file(&[])]).is_err(), "duplicate id");
    }

    #[test]
    fn precedence_env_then_stored_then_picker() {
        let two = ["a", "b"];
        let d = |ids: &[&str], env, stored| decide(ids, env, stored).unwrap();
        assert_eq!(d(&two, Some("a"), Some("b")).as_deref(), Some("a"));
        assert_eq!(d(&two, None, Some("b")).as_deref(), Some("b"));
        assert_eq!(d(&two, None, None), None);
        assert_eq!(d(&two, None, Some("zzz")), None, "unknown stored id is no choice");
        assert_eq!(d(&["a"], None, None).as_deref(), Some("a"));
        assert_eq!(d(&["a"], None, Some("zzz")).as_deref(), Some("a"));
        assert!(decide(&two, Some("nope"), Some("a")).unwrap_err().contains("Unbekannte"));
        assert!(decide(&["a"], Some(""), None).is_err());
    }

    #[test]
    fn stored_id_parsing() {
        let ids = ["uni-koeln", "x"];
        assert_eq!(parse_stored("x\n", &ids).as_deref(), Some("x"));
        assert_eq!(parse_stored(" x \r\n", &ids).as_deref(), Some("x"));
        for bad in ["", "\n", "y", "x\ny", "x x", "../x", "X", "x\0"] {
            assert_eq!(parse_stored(bad, &ids), None, "{bad:?}");
        }
    }

    #[test]
    fn stored_file_roundtrip_in_a_tempdir() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("app.test");
        let ids = ["a", "b"];
        assert_eq!(read_stored(&sub, &ids), None, "missing file");
        write_stored(&sub, "b").unwrap();
        assert_eq!(read_stored(&sub, &ids).as_deref(), Some("b"));
        write_stored(&sub, "a").unwrap();
        assert_eq!(read_stored(&sub, &ids).as_deref(), Some("a"));
        assert_eq!(std::fs::read_to_string(sub.join(STORE)).unwrap(), "a\n");
        assert_eq!(read_stored(&sub, &["b"]), None, "stored id no longer embedded");
    }

    #[test]
    fn derived_paths_and_js_json() {
        let i = active();
        assert_eq!(i.login_path(), "/ilias/login.php");
        assert_eq!(i.startup_path(), "/ilias/ilias.php");
        let v: serde_json::Value = serde_json::from_str(&i.js_json()).unwrap();
        assert_eq!(v["host"], "www.ilias.uni-koeln.de");
        assert!(v.get("clientId").is_none() && v.get("id").is_none());
    }
}
