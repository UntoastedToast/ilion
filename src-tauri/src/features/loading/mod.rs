// Loading: top progress bar while ILIAS pages load.
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Wry;

use crate::shell;
use crate::shell::ilias::{is_ilias, is_login_page};

pub fn init() -> TauriPlugin<Wry> {
    Builder::new("loading")
        .js_init_script(shell::js(&[include_str!("loading.js")]))
        // Observer only: the window policy already decided; this never widens navigation.
        .on_navigation(|w, url| {
            if is_ilias(url) {
                let _ = w.eval("window.Ilion?.loading?.start?.()");
            }
            true
        })
        // On the login page the login screen stops the bar itself.
        .on_page_load(shell::on_loaded(|w, url| {
            if !is_login_page(url) {
                let _ = w.eval("window.Ilion?.loading?.stop?.()");
            }
        }))
        .build()
}
