use tauri::Url;

use super::instance::active;

pub fn start_url() -> Url {
    let i = active();
    format!("https://{}{}?client_id={}&cmd=force_login&lang=de", i.host, i.login_path(), i.client_id)
        .parse()
        .expect("valid url")
}

pub fn is_ilias(url: &Url) -> bool {
    url.scheme() == "https" && url.host_str() == Some(active().host.as_str())
}

pub fn is_login_page(url: &Url) -> bool {
    is_ilias(url) && url.path() == active().login_path()
}

/// The login page, or the page a failed login lands on.
pub fn is_login_flow(url: &Url) -> bool {
    is_login_page(url)
        || (is_ilias(url)
            && url.path() == active().startup_path()
            && url
                .query_pairs()
                .any(|(k, v)| k == "baseClass" && v.eq_ignore_ascii_case("ilstartupgui")))
}

const REFUSED: &str = "Nicht erlaubt";

fn permitted(label: &str, url: Option<&Url>, pred: fn(&Url) -> bool) -> bool {
    label == "main" && url.is_some_and(pred)
}

/// Guard for commands the page may call: only the main window, and only while it shows a page accepted by `pred`.
pub fn main_window_on(window: &tauri::WebviewWindow, pred: fn(&Url) -> bool) -> Result<(), String> {
    if permitted(window.label(), window.url().ok().as_ref(), pred) { Ok(()) } else { Err(REFUSED.into()) }
}

pub fn download_url(ref_id: u64) -> Url {
    let i = active();
    format!("https://{}{}goto.php/file/{ref_id}/download", i.host, i.base_path)
        .parse()
        .expect("valid url")
}

/// Test helper: a URL below `https://www.ilias.uni-koeln.de/ilias/`.
#[cfg(test)]
pub(crate) fn ilias_url(path: &str) -> Url {
    let i = active();
    format!("https://{}{}{path}", i.host, i.base_path).parse().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ilias_host_only() {
        assert!(is_ilias(&ilias_url("goto.php/crs/1")));
        assert!(!is_ilias(&"http://www.ilias.uni-koeln.de/ilias/".parse::<Url>().unwrap()));
        assert!(!is_ilias(&"https://www.ilias.uni-koeln.de.evil.example/".parse::<Url>().unwrap()));
        assert!(!is_ilias(&"https://ilias.uni-koeln.de/ilias/".parse::<Url>().unwrap()));
    }

    #[test]
    fn login_pages() {
        assert!(is_login_page(&ilias_url("login.php?target=file_5_download&cmd=force_login&lang=de")));
        assert!(!is_login_page(&ilias_url("ilias.php?baseClass=ilstartupgui&cmd=post")));
        assert!(is_login_flow(&ilias_url("ilias.php?baseClass=ilStartUpGUI&cmd=post&fallbackCmd=doStandardAuthentication&client_id=uk")));
        assert!(!is_login_flow(&ilias_url("ilias.php?baseClass=ilrepositorygui&ref_id=1")));
    }

    #[test]
    fn only_main_window_on_accepted_page() {
        let (page, other) = (ilias_url("login.php"), "https://evil.example/".parse::<Url>().unwrap());
        assert!(permitted("main", Some(&page), is_ilias));
        assert!(!permitted("other", Some(&page), is_ilias));
        assert!(!permitted("main", Some(&other), is_ilias));
        assert!(!permitted("main", None, is_ilias));
    }

    #[test]
    fn start_url_is_login_page() {
        assert!(is_login_page(&start_url()));
    }

    #[test]
    fn download_url_is_permalink() {
        assert_eq!(download_url(42).as_str(), "https://www.ilias.uni-koeln.de/ilias/goto.php/file/42/download");
    }
}
