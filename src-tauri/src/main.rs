// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acl;
mod features;
mod shell;

// The one place that expands the context: a second expansion in tests clashes on macOS (Info.plist symbol).
fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

fn main() {
    let context = context::<tauri::Wry>();
    let dir = shell::instance::config_dir(&context.config().identifier);
    // `None`: nothing chosen yet, the app only shows the picker.
    let running = match shell::instance::init(dir.as_deref()) {
        Ok(i) => i.is_some(),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let mut app = tauri::Builder::default().manage(shell::picker::ConfigDir(dir)).plugin(shell::picker::plugin());
    if running {
        // Order matters: init scripts and page-load hooks run in this order.
        app = app.plugin(shell::init());
        for feature in features::plugins() {
            app = app.plugin(feature);
        }
        app = app
            // Rust-only plugins: the page gets no permissions for them. opener: shell (external links) and downloader (open folder).
            .plugin(tauri_plugin_opener::init())
            // dialog: downloader (folder picker).
            .plugin(tauri_plugin_dialog::init());
    }
    app.setup(shell::start).run(context).expect("error while running tauri application");
}
