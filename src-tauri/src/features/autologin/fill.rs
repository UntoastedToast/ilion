use super::credentials::Credentials;
use crate::shell::instance::active;

/// Values appear only as one serde_json literal; the template contains no backticks.
pub fn fill_script(c: &Credentials) -> String {
    let creds = serde_json::to_string(c).expect("two strings serialize");
    let (host, login_path) = (active().host.as_str(), active().login_path());
    format!(
        r#"(function (c) {{
  if (location.protocol !== "https:" || location.host !== "{host}" || location.pathname !== "{login_path}") return;
  var form = document.querySelector("form[name=login_form]");
  if (!window.Ilion?.autologin?.reveal) return;
  var f = form && Ilion.autologin.loginFields?.(form);
  if (!f) return Ilion.autologin.reveal();
  var user = f.user, pw = f.pw;
  user.value = c.user;
  pw.value = c.password;
  user.dispatchEvent(new Event("input", {{ bubbles: true }}));
  pw.dispatchEvent(new Event("input", {{ bubbles: true }}));
  window.__ilionAuto = Date.now();
  var submit = form.querySelector("[type=submit]") || form.querySelector("button:not([type])");
  if (submit) form.requestSubmit(submit); else form.submit();
  return true;
}})({creds});"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::credentials::creds;

    // Dummy values only: never real credentials in tests.
    const HOSTILE: &str = "q\"b\\s'</script>\nNL${x}`bt`\u{2028}";

    /// Script = fixed code + exactly one JSON literal; hostile values only change that literal.
    #[test] fn values_cannot_break_out() {
        let shape = |c: &Credentials| fill_script(c).replacen(&serde_json::to_string(c).unwrap(), "TOKEN", 1);
        let benign = creds("u", "p");
        let js = fill_script(&benign);
        assert!(!js.contains('`'), "keine Template-Literale im Gerüst");
        assert!(js.contains("login_form") && js.contains("www.ilias.uni-koeln.de") && js.contains("/ilias/login.php"));
        // An explicit submit button wins over an earlier <button> without type (e.g. "show password").
        assert!(js.contains(r#"form.querySelector("[type=submit]") || form.querySelector("button:not([type])")"#));
        for c in [creds("u", HOSTILE), creds(HOSTILE, "p"), creds(HOSTILE, HOSTILE)] {
            let js = fill_script(&c);
            assert!(js.contains(&serde_json::to_string(&c.password).unwrap()));
            assert_eq!(shape(&c), shape(&benign));
            assert!(!js.contains("\nNL") && !js.contains("q\"b"));
            let back: Credentials = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
            assert!(back.user == c.user && back.password == c.password);
        }
    }
    #[test] fn marks_auto_submit() {
        let js = fill_script(&creds("u", "p"));
        assert!(js.contains("requestSubmit(submit)") && js.contains("window.__ilionAuto = Date.now();"));
    }
}
