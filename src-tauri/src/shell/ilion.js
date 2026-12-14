// Shell API every feature script may use: instance-aware URL knowledge and the IPC bridge.
(() => {
  const U = (globalThis.Ilion = globalThis.Ilion || {});
  const { host, base, loginPath, startupPath } = U.instance;

  /** The one motion language of the injected UI: tokens plus the reduced-motion gate (motion rules go through `only`). */
  U.motion = {
    dur: '.18s',
    ease: 'cubic-bezier(.2,0,0,1)',
    only: (css) => `@media (prefers-reduced-motion:no-preference){${css}}`,
  };

  U.isLoginPage = ({ pathname }) => pathname === loginPath;

  U.isLoginFlow = ({ pathname, search }) => pathname === loginPath
    || (pathname === startupPath && /(^|[?&])baseClass=ilstartupgui(&|$)/i.test(search));

  // Unverified against logged-in pages. Selectors follow PFERD (https://github.com/Garmelon/PFERD, PFERD/crawl/ilias/kit_ilias_html.py). Adapt markup changes here only.
  const FILE = {
    fileHref: [
      /^[^?]*\/goto\.php\/file\/(\d+)(?![0-9a-z])/i,
      /[?&]target=file_(\d+)(?![0-9a-z])/i,
      /^[^?]*\/goto_[^\/?#]*_file_(\d+)(?![0-9a-z])/i,
    ],
    cmdClass: /[?&]cmdclass=([^&#]*)/i,
    fileHint: /[?&]cmdclass=ilobjfilegui(?![0-9a-z])/i,
    sendfile: /[?&]cmd=sendfile(?![0-9a-z])/i,
    refIdParam: /[?&]ref_id=(\d+)(?![0-9a-z_])/i,
  };

  U.refIdFromHref = (href) => {
    let url;
    try { url = new URL(href, `https://${host}${base}`); } catch { return null; }
    if (url.host !== host) return null;
    const { fileHref, cmdClass, fileHint, sendfile, refIdParam } = FILE;
    const s = url.pathname + url.search;
    const id = (m) => { const n = m && Number(m[1]); return n > 0 && Number.isSafeInteger(n) ? n : null; };
    for (const re of fileHref) { const m = re.exec(s); if (m) return id(m); }
    // cmd=sendfile counts only without a cmdClass or with the file GUI.
    const hinted = cmdClass.test(s) ? fileHint.test(s) : sendfile.test(s);
    return hinted ? id(refIdParam.exec(s)) : null;
  };

  /** A Promise, never a synchronous throw. */
  U.invoke = (cmd, args) => new Promise((resolve) => resolve(window.__TAURI__.core.invoke(cmd, args)));
})();
