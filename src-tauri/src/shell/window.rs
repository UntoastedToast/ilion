
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

use super::notice::{self, Kind};
use super::ilias;

#[derive(Debug, PartialEq)]
enum LinkKind {
    Ilias,
    External,
    Other,
}

fn link_kind(url: &Url) -> LinkKind {
    if ilias::is_ilias(url) {
        LinkKind::Ilias
    } else if matches!(url.scheme(), "http" | "https" | "mailto") {
        LinkKind::External
    } else {
        LinkKind::Other
    }
}

/// Notice parts for an external link: only the host as detail, never path or query.
fn link_notice(url: &Url, opened: bool) -> (&'static str, &str, Kind) {
    let (text, kind) = if opened { ("Link wird im Standardbrowser geöffnet", Kind::Ok) } else { ("Link konnte nicht geöffnet werden", Kind::Warn) };
    (text, url.host_str().unwrap_or_default(), kind)
}

fn open_external(app: &AppHandle, url: &Url) {
    let opened = app.opener().open_url(url.as_str(), None::<&str>).is_ok();
    // Log neither the URL nor the error: both may contain personal data.
    if !opened {
        eprintln!("externer Link konnte nicht geöffnet werden");
    }
    if let Some(w) = app.get_webview_window("main") {
        let (text, detail, kind) = link_notice(url, opened);
        notice::show(&w, text, detail, kind);
    }
}

pub fn create(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(ilias::start_url()))
        .title("Ilion")
        .inner_size(1280.0, 900.0)
        .on_navigation({
            let handle = handle.clone();
            move |url| {
                match link_kind(url) {
                    LinkKind::Ilias => true,
                    LinkKind::External => {
                        open_external(&handle, url);
                        false
                    }
                    LinkKind::Other => url.as_str() == "about:blank",
                }
            }
        })
        .on_new_window(move |url, _| {
            match link_kind(&url) {
                LinkKind::Ilias => {
                    if let Some(w) = handle.get_webview_window("main") {
                        let _ = w.navigate(url);
                    }
                }
                LinkKind::External => open_external(&handle, &url),
                LinkKind::Other => {}
            }
            NewWindowResponse::Deny
        })
        .build()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_notice_carries_only_the_host() {
        let n = |u: &str, ok| {
            let url: Url = u.parse().unwrap();
            let (text, detail, kind) = link_notice(&url, ok);
            (text, detail.to_string(), kind)
        };
        assert_eq!(n("https://example.org:8443/a/b?token=1#x", true), ("Link wird im Standardbrowser geöffnet", "example.org".into(), Kind::Ok));
        assert_eq!(n("https://example.org/p?q=secret", false), ("Link konnte nicht geöffnet werden", "example.org".into(), Kind::Warn));
        assert_eq!(n("mailto:a@example.org", true).1, "");
        assert_eq!(n("https://xn--bcher-kva.example/", true).1, "xn--bcher-kva.example");
    }

    #[test]
    fn link_kinds() {
        let k = |s: &str| link_kind(&s.parse().unwrap());
        assert_eq!(link_kind(&ilias::ilias_url("goto.php/crs/1")), LinkKind::Ilias);
        for u in ["http://www.ilias.uni-koeln.de/", "https://example.org/", "mailto:a@b.de"] {
            assert_eq!(k(u), LinkKind::External, "{u}");
        }
        for u in ["javascript:alert(1)", "file:///etc/passwd", "blob:https://example.org/x", "about:blank", "data:text/html,x"] {
            assert_eq!(k(u), LinkKind::Other, "{u}");
        }
    }
}
