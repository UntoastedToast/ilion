pub mod autologin;
pub mod downloader;
pub mod loading;

use tauri::{plugin::TauriPlugin, Wry};

/// One entry per feature, in script load order.
pub fn plugins() -> Vec<TauriPlugin<Wry>> {
    vec![loading::init(), autologin::init(), downloader::init()]
}

#[cfg(test)]
mod tests {
    use tauri::plugin::Plugin;

    #[test]
    fn plugins_load_in_order() {
        let names: Vec<_> = super::plugins().iter().map(|p| p.name()).collect();
        assert_eq!(names, ["loading", "autologin", "downloader"]);
    }
}
