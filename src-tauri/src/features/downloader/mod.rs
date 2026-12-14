// Downloader: selection bar, queue, HTTP download and download manager.
mod download;
mod paths;
mod queue;

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, Url, WebviewWindow, Wry};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use self::download::{download_one, follow_redirect, Outcome};
use crate::shell;
use crate::shell::ilias::{download_url, is_ilias, is_login_flow, is_login_page, main_window_on, start_url};
use self::paths::{sanitize, FILE_MAX_BYTES};
use self::queue::{Job, Progress, Queue};

pub fn init() -> TauriPlugin<Wry> {
    Builder::new("downloader")
        .invoke_handler(tauri::generate_handler![enqueue, open_folder])
        .js_init_script(shell::js(&[
            include_str!("selectors.js"),
            include_str!("detect.js"),
            include_str!("inject.js"),
            include_str!("styles.js"),
            include_str!("manager.js"),
            include_str!("bar.js"),
            include_str!("downloader.js"),
        ]))
        .setup(|app, _| {
            app.manage(Downloads::new());
            Ok(())
        })
        .on_page_load(shell::on_loaded(|w, url| on_ilias_page_loaded(w.app_handle(), url)))
        .build()
}

const INVALID_REQUEST: &str = "Ungültige Anfrage";
const DIR_MISSING: &str = "Ordner nicht gefunden";
const TOO_FAST: &str = "Zu schnell";
const UNKNOWN_FOLDER: &str = "Unbekannter Ordner";
const OPEN_FAILED: &str = "Ordner konnte nicht geöffnet werden";
const PICKER_FAILED: &str = "Ordnerauswahl fehlgeschlagen";
const BAD_FOLDER: &str = "Ungültiger Ordner";

fn validate(ref_ids: &[u64], course: &str) -> Result<Vec<u64>, String> {
    if ref_ids.is_empty() || ref_ids.len() > 200 || ref_ids.contains(&0) || course.chars().count() > 300 {
        return Err(INVALID_REQUEST.into());
    }
    let mut out: Vec<u64> = Vec::new();
    for &id in ref_ids {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// Cookie header of the `main` window for `url`; empty on error. Values are never printed.
fn cookie_header(app: &AppHandle, url: &Url) -> String {
    app.get_webview_window("main")
        .and_then(|w| w.cookies_for_url(url.clone()).ok())
        .map(|cs| cs.iter().map(|c| { let (n, v) = c.name_value(); format!("{n}={v}") }).collect::<Vec<_>>().join("; "))
        .unwrap_or_default()
}

/// A panic while a lock was held must not take down every later use.
fn relock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Downloads {
    client: reqwest::Client,
    queue: Mutex<Queue>,
    last_push: Mutex<Instant>,
    /// Time of the last successful `open_folder`.
    last_open: Mutex<Option<Instant>>,
}

impl Downloads {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        relock(&self.queue)
    }

    pub fn new() -> Self {
        // A redirect that is not followed returns the 30x response; check_response rejects it (status != 200).
        let policy = reqwest::redirect::Policy::custom(|a| {
            if follow_redirect(a.url(), a.previous().len()) { a.follow() } else { a.stop() }
        });
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .redirect(policy)
            .referer(false)
            .https_only(true)
            .build()
            .expect("http client");
        Self { client, queue: Mutex::default(), last_push: Mutex::new(Instant::now()), last_open: Mutex::new(None) }
    }
}

/// Starts as many waiting jobs as the queue allows.
fn pump(app: &AppHandle) {
    loop {
        let next = app.state::<Downloads>().queue().next_job();
        let Some(job) = next else { return };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let outcome = guarded(download_job(app.clone(), job.clone())).await;
            let paused_now = app.state::<Downloads>().queue().finish(job, outcome);
            if paused_now
                && let Some(w) = app.get_webview_window("main")
                && !w.url().is_ok_and(|u| is_login_page(&u))
            {
                let _ = w.navigate(start_url());
            }
            push_progress(&app, true);
            pump(&app);
        });
    }
}

/// Own task, so a panic counts as `Failed` instead of never freeing the `active` slot.
async fn guarded(download: impl Future<Output = Outcome> + Send + 'static) -> Outcome {
    tauri::async_runtime::spawn(download).await.unwrap_or_else(|_| {
        eprintln!("Download-Task abgestürzt");
        Outcome::Failed
    })
}

async fn download_job(app: AppHandle, job: Job) -> Outcome {
    let dl = app.state::<Downloads>();
    let id = job.ref_id;
    // Read cookies inside the task: cookies_for_url deadlocks on the Windows main thread.
    let cookies = cookie_header(&app, &download_url(id));
    let on_progress = |got, total| {
        dl.queue().report(id, got, total);
        push_progress(&app, false);
    };
    download_one(&dl.client, &cookies, id, &job.dir, &on_progress).await
}

/// Throttles to 250 ms unless `force` and never emits an empty state (`total == 0`).
/// Holds `last` across snapshot and emit, so an older state can never follow a newer one.
fn emit_progress(last: &Mutex<Instant>, force: bool, snapshot: impl FnOnce() -> Progress, emit: impl FnOnce(&Progress)) {
    // An Instant has no invariant: keep going after a panic instead of failing every page load.
    let mut last = relock(last);
    if !force && last.elapsed() < Duration::from_millis(250) {
        return;
    }
    let p = snapshot();
    if p.total == 0 {
        return;
    }
    *last = Instant::now();
    emit(&p);
}

/// Never call on the main thread: there eval runs at once and could overtake older evals still queued
/// from workers; off the main thread all evals share one FIFO queue, in snapshot order.
fn push_progress(app: &AppHandle, force: bool) {
    let dl = app.state::<Downloads>();
    emit_progress(&dl.last_push, force, || dl.queue().snapshot(), |p| {
        if let (Some(w), Ok(json)) = (app.get_webview_window("main"), serde_json::to_string(p)) {
            let _ = w.eval(format!("window.Ilion?.downloader?.progress?.({json})"));
        }
    });
}

pub fn on_ilias_page_loaded(app: &AppHandle, url: &Url) {
    if is_ilias(url) && !is_login_flow(url) {
        let resumed = app.state::<Downloads>().queue().resume();
        if resumed {
            pump(app);
        }
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { push_progress(&app, true) });
}


const OPEN_MIN_GAP: Duration = Duration::from_secs(1);

fn too_fast(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|t| now.saturating_duration_since(t) < OPEN_MIN_GAP)
}

fn ensure_dir(dir: &Path) -> Result<(), String> {
    if dir.is_dir() { Ok(()) } else { Err(DIR_MISSING.into()) }
}

/// The page passes only a batch id; the directory comes from the queue (chosen in the native picker).
#[tauri::command]
pub async fn open_folder(window: WebviewWindow, batch: u32) -> Result<(), String> {
    main_window_on(&window, is_ilias)?;
    let app = window.app_handle();
    let dl = app.state::<Downloads>();
    if too_fast(*relock(&dl.last_open), Instant::now()) {
        return Err(TOO_FAST.into());
    }
    let dir = dl.queue().folder(batch).ok_or(UNKNOWN_FOLDER)?;
    ensure_dir(&dir)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|_| OPEN_FAILED.to_string())?;
    *relock(&dl.last_open) = Some(Instant::now());
    Ok(())
}

/// The page never supplies a path: the target folder comes only from the native picker.
#[tauri::command]
pub async fn enqueue(window: WebviewWindow, ref_ids: Vec<u64>, course: String) -> Result<(), String> {
    main_window_on(&window, is_ilias)?;
    let app = window.app_handle().clone();
    let ids = validate(&ref_ids, &course)?;
    let course = if course.trim().is_empty() { String::new() } else { format!(" – {}", sanitize(&course, FILE_MAX_BYTES)) };
    let start = app.path().download_dir().ok();
    let picker_app = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = picker_app.dialog().file().set_title(format!("Speichern in …{course}"));
        if let Some(d) = start {
            dialog = dialog.set_directory(d);
        }
        dialog.blocking_pick_folder()
    })
    .await
    .map_err(|_| PICKER_FAILED)?;
    let dir = match picked {
        Some(p) => Some(p.into_path().map_err(|_| BAD_FOLDER)?),
        None => None,
    };
    // Cancelled picker: nothing is queued.
    if let Some(dir) = dir {
        app.state::<Downloads>().queue().push(&ids, dir);
        pump(&app);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::AssertUnwindSafe;
    use std::path::PathBuf;
    #[test] fn validate_limits() {
        assert!(validate(&[], "K").is_err());
        assert!(validate(&[0], "K").is_err());
        assert!(validate(&(1..=201).collect::<Vec<_>>(), "K").is_err());
        assert!(validate(&[1], &"x".repeat(301)).is_err());
        assert_eq!(validate(&[3, 1, 3], "K").unwrap(), vec![3, 1]);
    }
    #[test] fn poisoned_queue_stays_usable() {
        let dl = Downloads::new();
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| { let _g = dl.queue(); panic!("poison"); }));
        dl.queue().push(&[1], PathBuf::from("d"));
        assert_eq!(dl.queue().next_job().map(|j| j.ref_id), Some(1));
    }
    #[test] fn ensure_dir_checks_existence() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x");
        assert!(ensure_dir(d.path()).is_ok());
        assert_eq!(ensure_dir(&p), Err("Ordner nicht gefunden".into()));
        std::fs::create_dir(&p).unwrap();
        assert!(ensure_dir(&p).is_ok());
        std::fs::remove_dir(&p).unwrap();
        assert!(ensure_dir(&p).is_err());
    }
    #[test] fn open_folder_rate_guard() {
        let t = Instant::now();
        assert!(!too_fast(None, t));
        assert!(too_fast(Some(t), t + Duration::from_millis(999)));
        assert!(!too_fast(Some(t), t + Duration::from_secs(1)));
    }
    #[test] fn progress_push_throttles_and_skips_empty() {
        let last = Mutex::new(Instant::now());
        let p = |total| move || Progress { total, ..Default::default() };
        let mut got = vec![];
        emit_progress(&last, true, p(0), |s| got.push(s.total)); // never "0/0", not even when forced
        emit_progress(&last, false, p(1), |s| got.push(s.total)); // < 250 ms: throttled
        emit_progress(&last, true, p(2), |s| got.push(s.total)); // forced (job finished): always
        assert_eq!(got, [2]);
    }
    /// Snapshot and emit under the same guard.
    #[test] fn progress_push_holds_guard_across_snapshot_and_emit() {
        let last = Mutex::new(Instant::now());
        let mut emitted = false;
        let snapshot = || { assert!(last.try_lock().is_err()); Progress { total: 1, ..Default::default() } };
        emit_progress(&last, true, snapshot, |_| { assert!(last.try_lock().is_err()); emitted = true; });
        assert!(emitted && last.try_lock().is_ok());
    }
    async fn boom() -> Outcome { panic!("Testpanik in download_one") }
    #[tokio::test] async fn panicking_download_fails_and_frees_slot() {
        let mut q = Queue::default(); q.push(&[1, 2, 3, 4], PathBuf::from("d"));
        let a: Vec<_> = (0..3).map(|_| q.next_job().unwrap()).collect();
        assert_eq!(q.next_job(), None);
        let outcome = guarded(boom()).await;
        assert_eq!(outcome, Outcome::Failed);
        q.finish(a[0].clone(), outcome);
        assert_eq!(q.next_job().map(|j| j.ref_id), Some(4));
        assert_eq!((q.snapshot().failed, q.snapshot().total), (1, 4));
    }
}
