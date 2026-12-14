// Data only (no fns, no `//!`): build.rs include!s this file.
// The only commands the ILIAS page may call, per feature plugin. Changes need maintainer review.
pub const PAGE_COMMANDS: &[(&str, &[&str])] = &[
    ("autologin", &["remember_login", "confirm_login"]),
    ("downloader", &["enqueue", "open_folder"]),
];
// The only commands the local picker window (never the ILIAS page) may call, per shell plugin.
pub const PICKER_COMMANDS: &[(&str, &[&str])] = &[("picker", &["choose_instance"])];
