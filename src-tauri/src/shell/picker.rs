//! The local instance picker: window, data hand-over and the one command it may call.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{Menu, MenuItem, Submenu};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};

use super::instance;

pub const LABEL: &str = "picker";
const MENU_ID: &str = "switch-instance";
const REFUSED: &str = "Nicht erlaubt";

/// Config dir for the stored choice (`None` if the OS has none).
pub struct ConfigDir(pub Option<PathBuf>);

/// Lets the first top-level navigation (the initial load of `WebviewUrl::App`, a different origin under `tauri dev`) through, none after.
struct NavOnce(AtomicBool);

impl NavOnce {
    fn allow(&self) -> bool {
        !self.0.swap(true, Ordering::SeqCst)
    }
}

fn permitted(label: &str, id: &str, ids: &[&str]) -> bool {
    label == LABEL && ids.contains(&id)
}

/// Guard for `choose_instance`: only the picker window (which cannot leave its page, see `NavOnce`), and only an embedded id.
fn picker_call(window: &WebviewWindow, id: &str) -> Result<(), String> {
    let ids: Vec<&str> = instance::all()?.iter().map(|i| i.id.as_str()).collect();
    if permitted(window.label(), id, &ids) { Ok(()) } else { Err(REFUSED.into()) }
}

/// Saves the choice and restarts: ACL, navigation allow-list and keyring account are bound to the instance at startup.
#[tauri::command]
fn choose_instance(window: WebviewWindow, id: String) -> Result<(), String> {
    picker_call(&window, &id)?;
    let app = window.app_handle();
    let dir = app.state::<ConfigDir>().0.clone().ok_or("Kein Konfigurationsordner")?;
    instance::write_stored(&dir, &id).map_err(|_| "Auswahl konnte nicht gespeichert werden")?;
    app.restart()
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new(LABEL).invoke_handler(tauri::generate_handler![choose_instance]).build()
}

/// Opens the picker, or focuses it if it is already open.
pub fn open(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(w) = app.get_webview_window(LABEL) {
        w.unminimize()?;
        w.show()?;
        w.set_focus()?;
        return Ok(());
    }
    let list: Vec<_> = instance::all()?.iter().map(|i| serde_json::json!({ "id": i.id, "name": i.name, "host": i.host })).collect();
    let last = instance::current().map(|i| i.id.as_str());
    // Plain data literal read by picker.js; the page renders it as text only.
    let data = serde_json::json!({ "instances": list, "last": last });
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("picker.html".into()))
        .title("Ilion")
        .inner_size(720.0, 680.0)
        .resizable(true)
        .initialization_script(format!("globalThis.__ILION_PICKER__ = {data};"))
        .on_navigation({
            let once = NavOnce(AtomicBool::new(false));
            move |_| once.allow()
        })
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

/// App menu with "Instanz wechseln…"; the event is handled natively, the ILIAS page cannot trigger it.
pub fn install_menu(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let h = app.handle();
    let item = MenuItem::with_id(h, MENU_ID, "Instanz wechseln…", true, Some("CmdOrCtrl+Shift+I"))?;
    let menu = Menu::default(h)?;
    menu.append(&Submenu::with_items(h, "Instanz", true, &[&item])?)?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, e| {
        if e.id() == MENU_ID && open(app).is_err() {
            eprintln!("Instanzauswahl konnte nicht geöffnet werden");
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_is_allowed_exactly_once() {
        let n = NavOnce(AtomicBool::new(false));
        assert!(n.allow());
        assert!(!n.allow() && !n.allow());
    }

    #[test]
    fn guard_checks_label_and_id() {
        let ids = ["a", "b"];
        assert!(permitted("picker", "a", &ids));
        assert!(!permitted("main", "a", &ids), "wrong window");
        for bad in ["c", "", "A", "a ", "https://evil.example", "../a"] {
            assert!(!permitted("picker", bad, &ids), "{bad:?}");
        }
    }
}
