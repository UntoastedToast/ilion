if (location.host === Ilion.instance.host && window.top === window) {
  // shortcut: links in iframes, form target=_blank and <base target=_blank> are not handled, add if ILIAS uses them.
  // WebKitGTK raises no new-window or navigation event for target=_blank clicks; reroute them through the navigation policy.
  document.addEventListener('click', event => {
    if (event.defaultPrevented || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    const link = event.target.closest?.('a[href][target="_blank" i]');
    if (!link || link.hasAttribute('download')) return;
    if (link.protocol !== 'http:' && link.protocol !== 'https:') return;
    event.preventDefault();
    location.assign(link.href);
  });
}
