use std::path::{Path, PathBuf};

use percent_encoding::percent_decode_str;
use tauri::Url;
use tokio::io::AsyncWriteExt;

use crate::shell::ilias::{download_url, is_ilias, is_login_page};
use super::paths::{reserve_unique, sanitize, trim_edges, FILE_MAX_BYTES};

#[derive(Debug, PartialEq)]
enum Verdict {
    Save,
    NeedsLogin,
    Reject,
}

fn check_response(status: u16, final_url: &Url, content_type: Option<&str>, disposition: Option<&str>) -> Verdict {
    if !is_ilias(final_url) {
        return Verdict::Reject;
    }
    if is_login_page(final_url) {
        return Verdict::NeedsLogin;
    }
    let starts = |v: Option<&str>, p: &str| v.is_some_and(|v| v.trim_start().to_ascii_lowercase().starts_with(p));
    let is_file = starts(disposition, "attachment") || starts(disposition, "inline");
    if status == 200 && is_file && !starts(content_type, "text/html") {
        Verdict::Save
    } else {
        Verdict::Reject
    }
}

fn filename_from_disposition(value: &str) -> Option<String> {
    // Split at `;` outside quotes; quotes are dropped, `\` escapes inside them.
    let (mut parts, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' if quoted => cur.extend(chars.next()),
            ';' if !quoted => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    let param = |key: &str| {
        parts.iter().skip(1).find_map(|p| {
            let (k, v) = p.split_once('=')?;
            k.trim().eq_ignore_ascii_case(key).then(|| v.trim().to_string())
        })
    };
    // Empty after the trimming sanitize does: the caller falls back to `ilias-<ref_id>`.
    let usable = |n: &String| !trim_edges(n).is_empty();
    let extended = param("filename*").and_then(|v| {
        // charset'lang'value. shortcut: UTF-8 only, other charsets fall back to filename=; add one if ILIAS sends it.
        let mut it = v.splitn(3, '\'');
        let (charset, _lang, enc) = (it.next()?, it.next()?, it.next()?);
        charset.eq_ignore_ascii_case("utf-8").then(|| percent_decode_str(enc).decode_utf8_lossy().into_owned())
    });
    extended.filter(usable).or_else(|| param("filename").filter(usable))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Saved,
    NeedsLogin,
    Failed,
}

fn part_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

fn discard(path: &Path) {
    let _ = std::fs::remove_file(part_path(path));
    let _ = std::fs::remove_file(path);
}

/// Writes to `<path>.part` (create_new) and renames it to `path` at the end. A foreign `.part` stays
/// untouched: only what this run created is deleted, plus the reservation.
struct PartWriter<'a> {
    path: &'a Path,
    /// `None` once `close` ran; if still set on drop (cancelled or panicked task), the writer cleans up.
    file: Option<tokio::fs::File>,
}

impl Drop for PartWriter<'_> {
    fn drop(&mut self) {
        if self.file.take().is_some() {
            discard(self.path);
        }
    }
}

impl<'a> PartWriter<'a> {
    async fn open(path: &'a Path) -> Option<Self> {
        let opened = tokio::fs::OpenOptions::new().write(true).create_new(true).open(part_path(path)).await;
        match opened {
            Ok(file) => Some(Self { path, file: Some(file) }),
            Err(_) => {
                let _ = std::fs::remove_file(path);
                None
            }
        }
    }
    async fn write(&mut self, chunk: &[u8]) -> bool {
        match self.file.as_mut() {
            Some(f) => f.write_all(chunk).await.is_ok(),
            None => false,
        }
    }
    /// Closes the handle before rename/remove; Windows refuses both while the file is open.
    async fn close(mut self) -> (&'a Path, bool) {
        let Some(mut file) = self.file.take() else { return (self.path, false) };
        let flushed = file.flush().await.is_ok();
        drop(file.into_std().await);
        (self.path, flushed)
    }
    async fn finish(self) -> Outcome {
        let (path, flushed) = self.close().await;
        if flushed && tokio::fs::rename(part_path(path), path).await.is_ok() {
            return Outcome::Saved;
        }
        discard(path);
        Outcome::Failed
    }
    async fn abort(self) -> Outcome {
        discard(self.close().await.0);
        Outcome::Failed
    }
}

pub async fn download_one(
    client: &reqwest::Client,
    cookie_header: &str,
    ref_id: u64,
    dir: &Path,
    on_progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
) -> Outcome {
    let Ok(mut resp) = client.get(download_url(ref_id)).header("Cookie", cookie_header).send().await else {
        return Outcome::Failed;
    };
    let h = |name: &str| resp.headers().get(name).map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
    let (ctype, disp) = (h("content-type"), h("content-disposition"));
    match check_response(resp.status().as_u16(), resp.url(), ctype.as_deref(), disp.as_deref()) {
        Verdict::NeedsLogin => return Outcome::NeedsLogin,
        Verdict::Reject => return Outcome::Failed,
        Verdict::Save => {}
    }
    let raw = disp.as_deref().and_then(filename_from_disposition).unwrap_or_else(|| format!("ilias-{ref_id}"));
    let Ok(path) = reserve_unique(dir, &sanitize(&raw, FILE_MAX_BYTES)) else {
        return Outcome::Failed;
    };
    let total = resp.content_length();
    let Some(mut w) = PartWriter::open(&path).await else {
        return Outcome::Failed;
    };
    let mut got = 0u64;
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) if w.write(&chunk).await => {
                got += chunk.len() as u64;
                on_progress(got, total);
            }
            Ok(None) => return w.finish().await,
            _ => return w.abort().await,
        }
    }
}


/// `previous` includes the start URL, so the first redirect sees 1.
pub fn follow_redirect(next: &Url, previous: usize) -> bool {
    previous <= 5 && is_ilias(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ilias::ilias_url;
    const SEND: &str = "ilias.php?baseClass=ilrepositorygui&cmd=sendfile&ref_id=5";
    #[test] fn rejects_login_page() {
        let login = ilias_url("login.php?target=file_5_download&cmd=force_login&lang=de");
        assert_eq!(check_response(200, &login, Some("text/html; charset=UTF-8"), None), Verdict::NeedsLogin);
    }
    #[test] fn saves_only_real_files() {
        let s = ilias_url(SEND);
        assert_eq!(check_response(200, &s, Some("application/pdf"), Some("attachment; filename=\"a.pdf\"")), Verdict::Save);
        assert_eq!(check_response(200, &s, Some("application/pdf"), Some("inline; filename=\"a.pdf\"")), Verdict::Save);
        assert_eq!(check_response(200, &s, Some("text/html"), Some("attachment; filename=\"a.html\"")), Verdict::Reject);
        assert_eq!(check_response(200, &s, Some("application/pdf"), None), Verdict::Reject);
        assert_eq!(check_response(403, &s, Some("application/pdf"), Some("attachment")), Verdict::Reject);
        assert_eq!(check_response(200, &"https://evil.example/a.pdf".parse().unwrap(), Some("application/pdf"), Some("attachment")), Verdict::Reject);
    }
    #[test] fn filename_variants() {
        assert_eq!(filename_from_disposition("attachment; filename=\"Blatt 1.pdf\""), Some("Blatt 1.pdf".into()));
        assert_eq!(filename_from_disposition("attachment; filename*=UTF-8''%C3%9Cbung%201.pdf"), Some("Übung 1.pdf".into()));
        assert_eq!(filename_from_disposition("attachment; filename=\"x.pdf\"; filename*=UTF-8''y.pdf"), Some("y.pdf".into()));
        assert_eq!(filename_from_disposition("attachment"), None);
    }
    #[test] fn filename_semicolon_in_quotes() {
        assert_eq!(filename_from_disposition("attachment; filename=\"a;b.pdf\""), Some("a;b.pdf".into()));
        assert_eq!(filename_from_disposition("attachment; filename=\"a;b.pdf\"; size=3"), Some("a;b.pdf".into()));
        assert_eq!(filename_from_disposition("attachment; filename=\"a\\\"b.pdf\""), Some("a\"b.pdf".into()));
    }
    #[test] fn filename_star_with_language() {
        assert_eq!(filename_from_disposition("attachment; filename*=UTF-8'de'%C3%9Cbung.pdf"), Some("Übung.pdf".into()));
        assert_eq!(filename_from_disposition("attachment; filename=\"x.pdf\"; filename*=ISO-8859-1''%DCbung.pdf"), Some("x.pdf".into()));
    }
    #[test] fn empty_filename_falls_back() {
        assert_eq!(filename_from_disposition("attachment; filename=\"\""), None);
        assert_eq!(filename_from_disposition("attachment; filename= . "), None);
        assert_eq!(filename_from_disposition("attachment; filename*=UTF-8''"), None);
        assert_eq!(filename_from_disposition("attachment; filename=\"a.pdf\"; filename*=UTF-8''"), Some("a.pdf".into()));
    }
    #[test] fn redirects_only_within_ilias() {
        let i = ilias_url("login.php");
        assert!(follow_redirect(&i, 1) && follow_redirect(&i, 5));
        assert!(!follow_redirect(&i, 6), "höchstens 5 Weiterleitungen");
        assert!(!follow_redirect(&"http://www.ilias.uni-koeln.de/ilias/login.php".parse().unwrap(), 1));
        assert!(!follow_redirect(&"https://evil.example/ilias/login.php".parse().unwrap(), 1));
        assert!(!follow_redirect(&"https://www.ilias.uni-koeln.de.evil.example/".parse().unwrap(), 1));
    }
    async fn run(path: &Path, chunks: &[&[u8]], fail: bool) -> Outcome {
        let Some(mut w) = PartWriter::open(path).await else { return Outcome::Failed };
        for c in chunks {
            assert!(w.write(c).await);
        }
        if fail { w.abort().await } else { w.finish().await }
    }
    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }

    #[tokio::test] async fn write_part_normal_path() {
        let d = tempfile::tempdir().unwrap();
        let p = reserve_unique(d.path(), "a.pdf").unwrap();
        assert_eq!(run(&p, &[b"ab", b"cd"], false).await, Outcome::Saved);
        assert_eq!(names(d.path()), ["a.pdf"]);
        assert_eq!(std::fs::read(&p).unwrap(), b"abcd");
    }
    #[tokio::test] async fn write_part_error_cleans_own_files() {
        let d = tempfile::tempdir().unwrap();
        let p = reserve_unique(d.path(), "a.pdf").unwrap();
        assert_eq!(run(&p, &[b"ab"], true).await, Outcome::Failed);
        assert!(names(d.path()).is_empty());
    }
    #[tokio::test] async fn write_part_keeps_foreign_part() {
        let d = tempfile::tempdir().unwrap();
        let foreign = d.path().join("a.pdf.part");
        std::fs::write(&foreign, b"fremd").unwrap();
        let p = reserve_unique(d.path(), "a.pdf").unwrap();
        assert_eq!(run(&p, &[b"x"], false).await, Outcome::Failed);
        assert_eq!(names(d.path()), ["a.pdf.part"]);
        assert_eq!(std::fs::read(&foreign).unwrap(), b"fremd");
    }
    #[tokio::test] async fn write_part_keeps_readonly_foreign_part() {
        let d = tempfile::tempdir().unwrap();
        let foreign = d.path().join("a.pdf.part");
        std::fs::write(&foreign, b"fremd").unwrap();
        let mut perm = std::fs::metadata(&foreign).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&foreign, perm).unwrap();
        let p = reserve_unique(d.path(), "a.pdf").unwrap();
        assert_eq!(run(&p, &[], false).await, Outcome::Failed);
        assert_eq!(std::fs::read(&foreign).unwrap(), b"fremd");
        assert_eq!(names(d.path()), ["a.pdf.part"]);
    }
    #[tokio::test] async fn dropped_uncommitted_writer_removes_own_files_only() {
        let d = tempfile::tempdir().unwrap();
        let other = d.path().join("b.pdf");
        std::fs::write(&other, b"bleibt").unwrap();
        let p = reserve_unique(d.path(), "a.pdf").unwrap();
        let mut w = PartWriter::open(&p).await.unwrap();
        assert!(w.write(b"x").await);
        drop(w);
        assert_eq!(names(d.path()), ["b.pdf"]);
    }
    #[tokio::test] async fn dropped_committed_writer_keeps_file() {
        let d = tempfile::tempdir().unwrap();
        let p = reserve_unique(d.path(), "a.pdf").unwrap();
        assert_eq!(run(&p, &[b"ab"], false).await, Outcome::Saved);
        assert_eq!(std::fs::read(&p).unwrap(), b"ab");
    }
    #[test] fn discard_removes_reservation_and_part() {
        let d = tempfile::tempdir().unwrap();
        let p = reserve_unique(d.path(), "a.pdf").unwrap();
        std::fs::write(part_path(&p), b"x").unwrap();
        discard(&p);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
        discard(&p); // idempotent
    }
}
