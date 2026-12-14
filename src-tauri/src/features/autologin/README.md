# Auto-login

Log in once through the normal ILIAS form. Ilion keeps the credentials in your OS keyring and signs you in again after a restart or when the session runs out.

- The login form is read in the page; the credentials go to Rust only. They are stored after you reach a page that shows a logout link, and a capture expires after 20 seconds.
- The stored login is tried once per minute at most. If it fails, it is deleted and you log in by hand again.
- Credentials are kept per ILIAS instance and are never logged or handed back to the page.
- While Ilion signs you in, a short "Anmeldung läuft …" screen covers the form. If nothing happens within 5 seconds, the form is shown.

**Linux** needs a Secret Service such as gnome-keyring or KWallet; without one there is no auto-login. **macOS** asks once for keychain access.

Commands the page may call: `remember_login`, `confirm_login` (see `src-tauri/src/acl.rs`). Code: `credentials.rs` (keyring), `fill.rs` (the form-fill script), `loginform.js` and `autologin.js` (page side).
