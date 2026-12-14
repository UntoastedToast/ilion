// Keep the form rendered for loginFields, but out of the tab order until the worker decides.
if (window.top === window && location.host === Ilion.instance.host && location.pathname === Ilion.instance.loginPath) {
  const screen = document.createElement('div');
  screen.setAttribute('role', 'status');
  screen.style.cssText = 'position:fixed;inset:0;z-index:2147483646;background:#eef4f7;display:grid;place-content:center;justify-items:center;gap:16px;color:#395766;font:16px/1.5 system-ui,sans-serif';
  const logo = document.createElement('img');
  logo.alt = 'ILIAS';
  logo.width = logo.height = 96;
  logo.src = 'data:image/svg+xml,' + encodeURIComponent(ILION_LOGO_SVG);
  screen.append(logo, 'Anmeldung läuft …');

  const observer = new MutationObserver(show);
  function show() {
    if (!document.body) return;
    observer.disconnect();
    document.body.inert = true;
    document.documentElement.append(screen);
    Ilion.loading?.start?.();
  }

  function reveal() {
    observer.disconnect();
    clearTimeout(timeout);
    if (screen.isConnected) {
      document.body.inert = false;
      screen.remove();
    }
    Ilion.loading?.stop?.();
    Ilion.autologin.reveal = null;
  }

  (Ilion.autologin = Ilion.autologin || {}).reveal = reveal;
  const timeout = setTimeout(reveal, 5000);
  window.addEventListener('pagehide', reveal, { once: true });
  observer.observe(document, { childList: true, subtree: true });
  show();
}
