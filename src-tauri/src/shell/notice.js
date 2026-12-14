// Ilion.notice(text, { detail, kind }): one short, self-closing message at the top centre,
// below the downloads bar when that is open.
(() => {
  const U = globalThis.Ilion;
  if (window.top !== window) return;
  const SHOW_MS = 5000;
  const ICONS = {
    ok: 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5',
    warn: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.5v5.5M12 16.5h.01',
  };
  const CSS = `
#ilion-notice{position:fixed;left:0;right:0;top:max(12px,env(safe-area-inset-top));z-index:100000;display:flex;justify-content:center;padding:0 16px;pointer-events:none;font:inherit}
#ilion-notice>div{pointer-events:auto;box-sizing:border-box;display:flex;align-items:center;gap:14px;max-width:min(480px,100%);padding:16px 22px 16px 18px;background:#003f5a;color:#fff;border-left:5px solid #42bce3;border-radius:3px;box-shadow:0 6px 20px rgba(0,35,55,.32);line-height:1.35}
#ilion-notice>[data-kind=warn]{background:#862525;border-left-color:#ffaba5}
#ilion-notice svg{flex:none;width:26px;height:26px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
#ilion-notice span{min-width:0}
#ilion-notice b{display:block;font-size:16px;font-weight:600}
#ilion-notice small{display:block;margin-top:2px;font-size:14px;opacity:.88;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
@media (prefers-reduced-motion:no-preference){#ilion-notice>div{animation:ilion-notice-in .2s ease-out}@keyframes ilion-notice-in{from{opacity:0;transform:translateY(-16px)}to{opacity:1;transform:none}}}`;
  let timer;

  /** kind is 'ok' | 'warn'; detail is an optional second line. Text goes in via textContent only. */
  U.notice = (text, { detail = '', kind = 'ok' } = {}) => {
    const doc = document;
    if (!doc.body) return;
    let region = doc.getElementById('ilion-notice');
    if (!region) {
      const style = doc.createElement('style');
      style.id = 'ilion-notice-style';
      style.textContent = CSS;
      (doc.head || doc.documentElement).append(style);
      // The live region exists before its first message so screen readers announce it.
      region = Object.assign(doc.createElement('div'), { id: 'ilion-notice' });
      region.setAttribute('role', 'status');
      region.setAttribute('aria-live', 'polite');
      doc.body.append(region);
    }
    // Placed once at show time; the bar can grow later (up to 40vh) without moving the notice.
    const bar = doc.getElementById('ilion-bar');
    region.style.top = bar ? `${bar.getBoundingClientRect().bottom + 12}px` : '';
    const box = doc.createElement('div');
    box.dataset.kind = kind;
    const icon = doc.createElementNS('http://www.w3.org/2000/svg', 'svg');
    icon.setAttribute('viewBox', '0 0 24 24');
    icon.setAttribute('aria-hidden', 'true');
    const path = doc.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('d', ICONS[kind] || ICONS.ok);
    icon.append(path);
    const body = doc.createElement('span');
    const line = doc.createElement('b');
    line.textContent = text;
    body.append(line);
    box.append(icon, body);
    if (detail) {
      const small = doc.createElement('small');
      small.textContent = detail;
      body.append(small);
    }
    const hide = () => { box.remove(); };
    const arm = () => { clearTimeout(timer); timer = setTimeout(hide, SHOW_MS); };
    box.addEventListener('mouseenter', () => clearTimeout(timer));
    box.addEventListener('mouseleave', arm);
    region.replaceChildren(box);
    arm();
  };
})();
