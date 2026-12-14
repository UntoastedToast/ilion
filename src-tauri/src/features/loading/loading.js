if (location.host === Ilion.instance.host && window.top === window) {
  let timer, bar;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // ILIAS can replace the content without a WebView navigation.
  const changes = new MutationObserver(records => {
    const main = document.querySelector('main, [role="main"], #ilContentContainer') || document.body;
    for (const record of records) {
      if (!record.addedNodes.length) continue;
      if (main.contains(record.target) || [...record.addedNodes].some(node => node.contains(main))) return stop();
    }
  });

  function remove() {
    changes.disconnect();
    clearTimeout(timer);
    bar?.remove();
    bar = null;
  }

  function stop() {
    changes.disconnect();
    if (!bar) return;
    clearTimeout(timer);
    bar.style.transition = reduced ? 'none' : 'transform 130ms, opacity 180ms 180ms';
    bar.style.transform = 'scaleX(1)';
    if (!reduced) bar.style.opacity = '0';
    timer = setTimeout(remove, 360);
  }

  function start() {
    if (!document.documentElement) return;
    remove();
    bar = document.createElement('div');
    bar.setAttribute('role', 'progressbar');
    bar.setAttribute('aria-label', 'Seite wird geladen');
    bar.style.cssText = 'position:fixed;top:0;left:0;width:100%;height:4px;z-index:2147483647;pointer-events:none;background:#008dcc;box-shadow:0 1px 3px #00395566;transform-origin:left;transform:scaleX(.3)';
    document.documentElement.append(bar);
    // Commit the initial width even when the page finishes before the first paint.
    void bar.offsetWidth;
    if (!reduced) {
      bar.style.transition = 'transform 6s cubic-bezier(.1,.7,.2,1)';
      bar.style.transform = 'scaleX(.92)';
    }
    // Cancelled navigations and attachment responses can leave the old document open.
    timer = setTimeout(remove, 30000);
  }

  document.addEventListener('click', event => {
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    const link = event.target.closest?.('a[href]:not([download])');
    if (!link || link.origin !== location.origin || Ilion.refIdFromHref(link.href) !== null) return;
    if (link.pathname === location.pathname && link.search === location.search) return;
    start();
    changes.observe(document.body, { childList: true, subtree: true });
  }, true);

  Ilion.loading = { start, stop };
  window.addEventListener('pagehide', remove);
  if (document.documentElement) start();
  else document.addEventListener('DOMContentLoaded', start, { once: true });
}
