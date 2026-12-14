// Auto-login: capture -> confirm -> keyring -> fill, plus the login screen.
mod credentials;
mod fill;

use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, Url, WebviewWindow, Wry};

use self::credentials::{checked, forget, load, store, Credentials};
use self::fill::fill_script;
use crate::shell;
use crate::shell::ilias::{is_ilias, is_login_flow, is_login_page, main_window_on};

pub fn init() -> TauriPlugin<Wry> {
    let script = shell::js(&[
        include_str!("login-screen.js"),
        include_str!("loginform.js"),
        include_str!("autologin.js"),
    ])
    .replace("ILION_LOGO_SVG", &serde_json::json!(include_str!("../../../../assets/logo.svg")).to_string());
    Builder::new("autologin")
        .invoke_handler(tauri::generate_handler![remember_login, confirm_login])
        .js_init_script(script)
        .setup(|app, _| {
            app.manage(start(app.clone()));
            Ok(())
        })
        // Every page goes to the login worker, so the main thread never waits on the keyring.
        .on_page_load(shell::on_loaded(|w, url| send(w.app_handle(), Msg::Page(url.clone(), Instant::now()))))
        .build()
}

#[derive(Debug, PartialEq)]
pub enum LoginAction {
    Fill,
    AskPassword,
    Nothing,
}

#[derive(Default)]
pub struct AutoLogin {
    last_attempt: Option<Instant>,
    pending: bool,
    stopped: bool,
    asked: bool,
}

impl AutoLogin {
    /// Must run for every finished page load: only a non-login page clears `pending` after a success.
    pub fn on_page_loaded(&mut self, url: &Url, has_credentials: bool, now: Instant) -> LoginAction {
        if !is_login_flow(url) {
            self.pending = false;
            return LoginAction::Nothing;
        }
        // A success that lands on an ilStartUpGUI page also counts as a failure (the password is then deleted):
        // deliberately the safe direction, never an extra attempt.
        if std::mem::take(&mut self.pending) {
            self.stopped = true;
        }
        let due = self.last_attempt.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(60));
        if is_login_page(url) && !self.stopped && has_credentials && due {
            self.last_attempt = Some(now);
            return LoginAction::Fill;
        }
        if (self.stopped || !has_credentials) && !self.asked {
            self.asked = true;
            return LoginAction::AskPassword;
        }
        LoginAction::Nothing
    }

    /// Call only once the fill really ran: a failed apply must not turn the next login page into a failed attempt.
    fn filled(&mut self) {
        self.pending = true;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// A capture is only valid this long: it must be confirmed by an authenticated page before.
const CAPTURE_TTL: Duration = Duration::from_secs(20);

/// No `Debug`: `Captured` carries the password.
pub enum Msg {
    Page(Url, Instant),
    Captured(Credentials, Instant),
    /// An authenticated, non-login ILIAS page reported itself.
    Confirm(Instant),
}

/// No `Debug`: `Fill` carries the password.
enum Effect {
    Fill(Credentials),
    ShowForm,
    Nothing,
}

/// Own thread: the keyring never blocks the main thread, and `AutoLogin` sees pages
/// and resets exactly in the order they were sent.
pub fn start(app: AppHandle) -> Sender<Msg> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        run(rx, load, store, forget, |effect| match effect {
            Effect::Fill(c) => app.get_webview_window("main").is_some_and(|w| {
                // A late keyring reply may arrive after the manual form was revealed.
                let (tx, rx) = mpsc::channel();
                w.eval_with_callback(fill_script(&c), move |result| { let _ = tx.send(result == "true"); }).is_ok()
                    && rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
            }),
            Effect::ShowForm => app.get_webview_window("main").is_some_and(|w| w.eval("window.Ilion?.autologin?.reveal?.()").is_ok()),
            Effect::Nothing => true,
        })
    });
    tx
}

fn run(
    msgs: impl IntoIterator<Item = Msg>,
    load: impl Fn() -> Option<Credentials>,
    store: impl Fn(&Credentials) -> Result<(), String>,
    forget: impl Fn(),
    mut apply: impl FnMut(Effect) -> bool,
) {
    let mut a = AutoLogin::default();
    // `captured`: login typed by the user, stored only once an authenticated page confirms it.
    // `own_fill`: our fill just ran, so a capture right after it is not the user's.
    let (mut captured, mut own_fill): (Option<(Credentials, Instant)>, bool) = (None, false);
    for msg in msgs {
        // A panic in one message must not kill the worker, or auto-login would stop silently.
        let handled = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let (url, now) = match msg {
                Msg::Captured(c, at) => {
                    captured = if std::mem::take(&mut own_fill) { None } else { Some((c, at)) };
                    return;
                }
                Msg::Confirm(now) => {
                    if let Some((c, _)) = captured.take().filter(|(_, at)| now.saturating_duration_since(*at) <= CAPTURE_TTL) {
                        match store(&c) {
                            Ok(()) => a.reset(),
                            Err(_) => eprintln!("Schlüsselbund nicht verfügbar: Anmeldung nicht gespeichert"),
                        }
                    }
                    return;
                }
                Msg::Page(url, now) => (url, now),
            };
            own_fill = false;
            // A login page (failed login) or an expired capture drops it; other pages leave it pending.
            if captured.as_ref().is_some_and(|(_, at)| is_login_flow(&url) || now.saturating_duration_since(*at) > CAPTURE_TTL) {
                captured = None;
            }
            let creds = if is_login_flow(&url) { load() } else { None };
            let action = a.on_page_loaded(&url, creds.is_some(), now);
            let fill = action == LoginAction::Fill;
            let fallback = if is_login_page(&url) { Effect::ShowForm } else { Effect::Nothing };
            let applied = apply(match (action, creds) {
                (LoginAction::Fill, Some(c)) => Effect::Fill(c),
                // AskPassword with stored credentials means the fill failed. Delete them, or every restart tries again.
                (LoginAction::AskPassword, Some(_)) => {
                    forget();
                    fallback
                }
                _ => fallback,
            });
            if fill && applied {
                a.filled();
                own_fill = true;
            }
        }));
        if handled.is_err() {
            eprintln!("Auto-Login: Fehler beim Verarbeiten einer Seite, Worker läuft weiter");
        }
    }
}

/// Sends to the login worker; if it is gone, say so once instead of failing silently.
pub fn send(app: &AppHandle, msg: Msg) {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    if app.state::<Sender<Msg>>().send(msg).is_err() && !REPORTED.swap(true, Ordering::Relaxed) {
        eprintln!("Auto-Login-Worker beendet: automatische Anmeldung bis zum Neustart aus");
    }
}

/// Only the real login page in the main window may hand over a login.
fn may_capture(url: &Url) -> bool {
    is_login_page(url)
}

/// Only an ILIAS page outside the login flow can vouch for a login.
fn may_confirm(url: &Url) -> bool {
    is_ilias(url) && !is_login_flow(url)
}

/// Does not store: the worker stores only after `confirm_login` from an authenticated page.
#[tauri::command]
pub async fn remember_login(window: WebviewWindow, user: String, password: String) -> Result<(), String> {
    main_window_on(&window, may_capture)?;
    let c = checked(user, password)?;
    send(window.app_handle(), Msg::Captured(c, Instant::now()));
    Ok(())
}

#[tauri::command]
pub async fn confirm_login(window: WebviewWindow) -> Result<(), String> {
    main_window_on(&window, may_confirm)?;
    send(window.app_handle(), Msg::Confirm(Instant::now()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    use self::credentials::{creds, load_from, store_to};
    use crate::shell::ilias::ilias_url as u;

    fn s(n: u64) -> Duration { Duration::from_secs(n) }
    const LOGIN: &str = "login.php?client_id=uk&cmd=force_login&lang=de";
    const FAILED: &str = "ilias.php?baseClass=ilstartupgui&cmd=post&fallbackCmd=doStandardAuthentication&client_id=uk";
    const DASH: &str = "ilias.php?baseClass=ilDashboardGUI";


    #[test] fn fills_at_most_once_per_minute() {
        let (t, mut a) = (Instant::now(), AutoLogin::default());
        assert_eq!(a.on_page_loaded(&u(LOGIN), true, t), LoginAction::Fill);
        assert_eq!(a.on_page_loaded(&u(DASH), true, t + s(2)), LoginAction::Nothing);
        assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(30)), LoginAction::Nothing);
        assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(61)), LoginAction::Fill);
    }
    #[test] fn wrong_password_stops() {
        let (t, mut a) = (Instant::now(), AutoLogin::default());
        assert_eq!(a.on_page_loaded(&u(LOGIN), true, t), LoginAction::Fill);
        a.filled();
        assert_eq!(a.on_page_loaded(&u(FAILED), true, t + s(1)), LoginAction::AskPassword);
        assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(120)), LoginAction::Nothing);
        a.reset();
        assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(121)), LoginAction::Fill);
    }
    #[test] fn asks_once_without_credentials() {
        let (t, mut a) = (Instant::now(), AutoLogin::default());
        assert_eq!(a.on_page_loaded(&u(LOGIN), false, t), LoginAction::AskPassword);
        assert_eq!(a.on_page_loaded(&u(LOGIN), false, t + s(90)), LoginAction::Nothing);
    }
    #[test] fn ignores_other_hosts() {
        let evil: Url = "https://evil.example/ilias/login.php".parse().unwrap();
        assert_eq!(AutoLogin::default().on_page_loaded(&evil, true, Instant::now()), LoginAction::Nothing);
    }
    fn page(p: &str, t: Instant) -> Msg { Msg::Page(u(p), t) }
    fn capt(user: &str, password: &str, t: Instant) -> Msg { Msg::Captured(creds(user, password), t) }
    fn label(e: Effect) -> &'static str {
        match e { Effect::Fill(_) => "fill", Effect::Nothing | Effect::ShowForm => "-" }
    }

    /// In-memory keyring plus call counters; `drive` runs the worker loop against it.
    #[derive(Default)]
    struct Io {
        store: RefCell<Option<String>>,
        reads: Cell<u32>,
        writes: Cell<u32>,
        forgets: Cell<u32>,
        fail_store: bool,
    }
    impl Io {
        fn seeded() -> Self {
            let json = serde_json::to_string(&creds("testuser", "dummy-password-not-real")).unwrap();
            Io { store: RefCell::new(Some(json)), ..Default::default() }
        }
        /// Effects as short labels; an effect whose `apply` panics is not listed.
        fn drive(&self, msgs: impl IntoIterator<Item = Msg>, mut apply: impl FnMut(&'static str) -> bool) -> Vec<&'static str> {
            let mut got = vec![];
            let load = || {
                self.reads.set(self.reads.get() + 1);
                self.stored_creds()
            };
            let store = |c: &Credentials| {
                if self.fail_store {
                    return Err("x".to_string());
                }
                self.writes.set(self.writes.get() + 1);
                store_to(c, |json| -> Result<(), ()> { *self.store.borrow_mut() = Some(json.into()); Ok(()) })
            };
            let forget = || {
                self.forgets.set(self.forgets.get() + 1);
                self.store.borrow_mut().take();
            };
            run(msgs, load, store, forget, |e| {
                let l = label(e);
                let ok = apply(l);
                got.push(l);
                ok
            });
            got
        }
        fn run(&self, msgs: impl IntoIterator<Item = Msg>) -> Vec<&'static str> {
            self.drive(msgs, |_| true)
        }
        fn stored_creds(&self) -> Option<Credentials> {
            load_from(|| self.store.borrow().clone().ok_or(()))
        }
        fn stored(&self) -> Option<(String, String)> {
            self.stored_creds().map(|c| (c.user, c.password))
        }
    }

    #[test] fn failed_fill_forgets_credentials_across_restart() {
        let (t, io) = (Instant::now(), Io::seeded());
        assert_eq!(io.run([page(LOGIN, t), page(FAILED, t + s(1)), page(LOGIN, t + s(120))]), ["fill", "-", "-"]);
        assert!(io.store.borrow().is_none());
        // Restart (fresh state), same keyring: nothing stored, so no attempt.
        assert_eq!(io.run([page(LOGIN, t + s(200))]), ["-"]);
    }
    #[test] fn keyring_read_and_forget_only_when_needed() {
        let (t, io) = (Instant::now(), Io::default());
        assert_eq!(io.run([page(DASH, t)]), ["-"]);
        assert_eq!(io.reads.get(), 0, "Schlüsselbund außerhalb des Login-Ablaufs gelesen");
        assert_eq!(io.run([page(LOGIN, t), page(LOGIN, t + s(90))]), ["-", "-"]);
        assert_eq!(io.forgets.get(), 0, "forget ohne Fehlversuch");
    }
    #[test] fn successful_login_never_forgets() {
        let (t, io) = (Instant::now(), Io::seeded());
        assert_eq!(io.run([page(LOGIN, t), page(DASH, t + s(2)), page(LOGIN, t + s(120)), page(DASH, t + s(122))]), ["fill", "-", "fill", "-"]);
        assert_eq!((io.forgets.get(), io.writes.get()), (0, 0));
        assert!(io.store.borrow().is_some());
    }
    #[test] fn worker_survives_panic_in_one_message() {
        let (t, io) = (Instant::now(), Io::seeded());
        let mut first = true;
        let got = io.drive([page(LOGIN, t), page(LOGIN, t + s(61))], |_| {
            assert!(!std::mem::take(&mut first), "Testpanik im Worker");
            true
        });
        assert_eq!(got, ["fill"]);
    }
    /// A fill that never ran (panic or eval error) must not make the next login page a failed attempt.
    #[test] fn failed_apply_does_not_arm_failure_detection() {
        for panics in [true, false] {
            let (t, io) = (Instant::now(), Io::seeded());
            let (mut seen, mut first) = (vec![], true);
            io.drive([page(LOGIN, t), page(LOGIN, t + s(61))], |l| {
                seen.push(l);
                let first = std::mem::take(&mut first);
                assert!(!(first && panics), "Testpanik");
                !first
            });
            assert_eq!(seen, ["fill", "fill"], "panics={panics}");
            assert_eq!(io.forgets.get(), 0);
            assert!(io.store.borrow().is_some());
        }
    }
    #[test] fn worker_applies_messages_in_order() {
        let t = Instant::now();
        let (tx, rx) = mpsc::channel();
        let msgs = vec![page(LOGIN, t), capt("testuser", "dummy-1", t), page(DASH, t + s(1)), Msg::Confirm(t + s(2))];
        std::thread::spawn(move || msgs.into_iter().for_each(|m| tx.send(m).unwrap())).join().unwrap();
        let io = Io::default();
        io.run(rx);
        assert_eq!(io.writes.get(), 1);
        assert_eq!(io.stored(), Some(("testuser".into(), "dummy-1".into())));
    }
    #[test] fn confirmed_capture_stores_once_and_resets() {
        let (t, io) = (Instant::now(), Io::default());
        // After the reset the login page fills again (no stop state); a replayed Confirm stores nothing.
        let msgs = [page(LOGIN, t), capt("testuser", "dummy-1", t), Msg::Confirm(t + s(2)), page(DASH, t + s(2)), Msg::Confirm(t + s(3)), page(LOGIN, t + s(4))];
        let got = io.run(msgs);
        assert_eq!(io.writes.get(), 1);
        assert_eq!(io.stored(), Some(("testuser".into(), "dummy-1".into())));
        assert_eq!(got, ["-", "-", "fill"]);
    }
    #[test] fn page_without_confirmation_stores_nothing() {
        let (t, io) = (Instant::now(), Io::default());
        io.run([capt("testuser", "dummy-1", t), page(DASH, t + s(1)), page(DASH, t + s(5))]);
        assert_eq!(io.writes.get(), 0);
        assert!(io.store.borrow().is_none());
    }
    /// Number of stores after running `msgs` against an empty keyring.
    fn writes_after(msgs: impl IntoIterator<Item = Msg>) -> u32 {
        let io = Io::default();
        io.run(msgs);
        io.writes.get()
    }
    #[test] fn confirm_after_ttl_stores_nothing() {
        let t = Instant::now();
        assert_eq!(writes_after([capt("testuser", "dummy-1", t), Msg::Confirm(t + s(21))]), 0);
        // An expired capture is also dropped by a later page, so a late confirm cannot revive it.
        assert_eq!(writes_after([capt("testuser", "dummy-1", t), page(DASH, t + s(21)), Msg::Confirm(t + s(22))]), 0);
        assert_eq!(writes_after([capt("testuser", "dummy-1", t), Msg::Confirm(t + s(20))]), 1);
    }
    #[test] fn stale_capture_then_failure_page_is_discarded() {
        let t = Instant::now();
        let msgs = [page(LOGIN, t), capt("testuser", "dummy-1", t), page(FAILED, t + s(2)), page(DASH, t + s(3)), Msg::Confirm(t + s(4))];
        assert_eq!(writes_after(msgs), 0);
        // Even a plain login page (reload) while unconfirmed drops it.
        assert_eq!(writes_after([capt("testuser", "dummy-1", t), page(LOGIN, t + s(1)), Msg::Confirm(t + s(2))]), 0);
    }
    #[test] fn confirm_without_capture_does_nothing() {
        assert_eq!(writes_after([Msg::Confirm(Instant::now())]), 0);
    }
    #[test] fn second_capture_replaces_first() {
        let (t, io) = (Instant::now(), Io::default());
        io.run([capt("testuser", "dummy-1", t), capt("testuser", "dummy-2", t), Msg::Confirm(t)]);
        assert_eq!(io.writes.get(), 1);
        assert_eq!(io.stored(), Some(("testuser".into(), "dummy-2".into())));
    }
    #[test] fn capture_after_own_fill_is_ignored() {
        let (t, io) = (Instant::now(), Io::seeded());
        let got = io.run([page(LOGIN, t), capt("testuser", "other", t), Msg::Confirm(t), page(DASH, t + s(1))]);
        assert_eq!((got, io.writes.get()), (vec!["fill", "-"], 0));
        assert_eq!(io.stored(), Some(("testuser".into(), "dummy-password-not-real".into())));
        // The flag lasts only until the next page: a later manual login is captured.
        io.run([page(LOGIN, t), page(DASH, t + s(1)), capt("testuser", "new", t + s(2)), Msg::Confirm(t + s(3))]);
        assert_eq!(io.writes.get(), 1);
    }
    #[test] fn store_failure_is_survivable() {
        let (t, io) = (Instant::now(), Io { fail_store: true, ..Default::default() });
        assert_eq!(io.run([capt("testuser", "dummy-1", t), Msg::Confirm(t), page(DASH, t), page(LOGIN, t + s(1))]), ["-", "-"]);
    }
    #[test] fn capture_only_from_login_page() {
        assert!(may_capture(&u(LOGIN)));
        assert!(!may_capture(&u(DASH)));
        assert!(!may_capture(&u(FAILED)));
        assert!(!may_capture(&"https://evil.example/ilias/login.php".parse().unwrap()));
        assert!(!may_capture(&"http://www.ilias.uni-koeln.de/ilias/login.php".parse().unwrap()));
    }
}
