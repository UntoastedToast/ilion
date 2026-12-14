use tauri::{Runtime, WebviewWindow};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ok,
    Warn,
}

/// The eval string for `Ilion.notice`: every value goes in as a JSON string, never as raw text.
fn js(text: &str, detail: &str, kind: Kind) -> String {
    let json = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let kind = match kind {
        Kind::Ok => "ok",
        Kind::Warn => "warn",
    };
    format!("window.Ilion?.notice?.({}, {{ detail: {}, kind: {} }})", json(text), json(detail), json(kind))
}

/// Shows the in-page notice in `window`. `detail` is plain text (e.g. a host), never HTML.
pub fn show<R: Runtime>(window: &WebviewWindow<R>, text: &str, detail: &str, kind: Kind) {
    let _ = window.eval(js(text, detail, kind));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_passes_values_as_json_strings() {
        assert_eq!(js("Hi", "example.org", Kind::Ok), r#"window.Ilion?.notice?.("Hi", { detail: "example.org", kind: "ok" })"#);
        assert!(js("x", "", Kind::Warn).contains(r#"detail: "", kind: "warn""#));
        let json = |s: &str| serde_json::to_string(s).unwrap();
        for evil in ["a\"b", "a\\b", "</script><b>", "ä\u{2028}ö😀"] {
            let out = js(evil, evil, Kind::Ok);
            assert!(out.contains(&json(evil)));
            assert!(!out.contains('\n'));
            let back: String = serde_json::from_str(&json(evil)).unwrap();
            assert_eq!(back, evil);
        }
    }
}
