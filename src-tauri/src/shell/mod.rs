pub mod capability;
pub mod ilias;
pub mod instance;
pub mod notice;
pub mod picker;
pub mod window;

use tauri::plugin::{Builder, TauriPlugin};
use tauri::webview::PageLoadPayload;
use tauri::webview::PageLoadEvent;
use tauri::{Url, Webview, Wry};

/// Setup hook: grants the picker window and (with an active instance) the page their commands before any window exists,
/// then creates the window. The only place that adds a capability.
pub fn start(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::Manager;
    app.add_capability(capability::picker_capability())?;
    if instance::current().is_none() {
        return picker::open(app.handle());
    }
    debug_assert_eq!(app.path().app_config_dir().ok(), app.state::<picker::ConfigDir>().0.clone());
    app.add_capability(capability::page_capability())?;
    picker::install_menu(app)?;
    window::create(app)
}

/// Joins feature scripts. Tauri wraps each plugin script in `(function () { … })();`,
/// so the trailing newline keeps a last `//` comment from swallowing the closing brace.
pub fn js(parts: &[&str]) -> String {
    parts.join("\n;\n") + "\n"
}

/// Plugin "ilion" ("core" is reserved): defines `window.Ilion` and runs the notice and link-handler scripts.
/// Must be registered first: plugin scripts run in registration order.
pub fn init() -> TauriPlugin<Wry> {
    // The page scripts learn the active instance only from this literal.
    let prelude = format!("globalThis.Ilion = {{ instance: {} }};", instance::active().js_json());
    Builder::new("ilion").js_init_script(js(&[&prelude, include_str!("ilion.js"), include_str!("notice.js"), include_str!("links.js")])).build()
}

/// Page-load hook for the main window, only once a page finished loading.
pub fn on_loaded(f: fn(&Webview, &Url)) -> impl FnMut(&Webview, &PageLoadPayload<'_>) + Send + 'static {
    move |w, p| {
        if w.label() == "main" && p.event() == PageLoadEvent::Finished {
            f(w, p.url());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn js_joins_with_semicolon_lines_and_ends_with_newline() {
        assert_eq!(super::js(&["a()", "// b"]), "a()\n;\n// b\n");
    }
}
