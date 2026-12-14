// Login capture (stored only after an authenticated page confirms it) and that confirmation.
if (location.host === Ilion.instance.host && window.top === window) {
  const AUTO_SUBMIT_MS = 5000; // our own fill submits within this window: not a user login
  const REMEMBER_TIMEOUT_MS = 1500; // never delay the login longer for the app
  const confirm = () => {
    // Authenticated page: lets the app trust a login it captured just before.
    if (!Ilion.isLoginFlow(location) && Ilion.autologin.hasLogoutLink(document)) {
      Ilion.invoke('plugin:autologin|confirm_login').catch(() => {});
    }
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', confirm, { once: true });
  else confirm();

  // Hands the typed login to the app before the page navigates away; the app stores it only after a successful login.
  let busy = false, pending = false;
  document.addEventListener('submit', (e) => {
    const form = e.target;
    const auto = Date.now() - (window.__ilionAuto || 0) < AUTO_SUBMIT_MS;
    window.__ilionAuto = 0;
    if (busy || auto || location.pathname !== Ilion.instance.loginPath || !form.matches('form[name=login_form]')) return;
    if (pending) return e.preventDefault();
    const login = Ilion.autologin.readLoginForm(form);
    if (!login) return;
    e.preventDefault();
    pending = true;
    const submitter = e.submitter;
    const resubmit = () => {
      pending = false;
      busy = true;
      try { form.requestSubmit(submitter); } catch { try { form.requestSubmit(); } catch { form.submit(); } } finally { busy = false; }
    };
    let timer;
    const timeout = new Promise((r) => { timer = setTimeout(r, REMEMBER_TIMEOUT_MS); });
    Promise.race([Ilion.invoke('plugin:autologin|remember_login', login), timeout])
      .catch(() => {})
      .finally(() => { clearTimeout(timer); resubmit(); });
  }, true);
}
