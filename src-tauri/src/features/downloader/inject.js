// Checkbox injection, master checkbox and the broken-detection banner. Insert names via textContent only.
(() => {
  const U = ((globalThis.Ilion = globalThis.Ilion || {}).downloader = globalThis.Ilion.downloader || {});
  const BROKEN = 'Ilion: Datei-Erkennung defekt – Muster in features/downloader/selectors.js prüfen';
  const el = (U.el = (doc, tag, props = {}) => Object.assign(doc.createElement(tag), props));
  /** The one show/hide switch of the UI: `hidden` is the state, `inert` drops focus and clicks at once while a collapsed node still fades out. */
  U.show = (node, on) => { node.hidden = !on; node.toggleAttribute('inert', !on); };
  const picks = (U.picks = (doc) => [...doc.querySelectorAll('.ilion-pick')]);
  const titles = (U.titles = new WeakMap()); // doc -> Map(refId -> title) for the manager list
  let lastClicked = null;

  U.scan = (doc) => {
    const rows = U.findFileRows(doc);
    let added = 0;
    if (!titles.has(doc)) titles.set(doc, new Map());
    for (const { row, refId, title } of rows) {
      titles.get(doc).set(refId, title);
      row.dataset.ilion = String(refId);
      if (row.querySelector(':scope > .ilion-pick')) continue;
      const box = el(doc, 'input', { type: 'checkbox', className: 'ilion-pick' });
      box.dataset.refId = String(refId);
      box.setAttribute('aria-label', `Datei auswählen: ${title}`);
      box.addEventListener('click', (e) => {
        e.stopPropagation();
        const all = picks(doc);
        const i = all.indexOf(lastClicked);
        if (e.shiftKey && i >= 0) {
          const j = all.indexOf(box);
          all.slice(Math.min(i, j), Math.max(i, j) + 1).forEach((b) => { b.checked = box.checked; });
        }
        lastClicked = box;
        U.refresh(doc);
      });
      row.insertBefore(box, row.firstChild);
      added++;
    }
    const first = doc.querySelector('.ilion-pick')?.parentElement;
    if (first) {
      let m = doc.getElementById('ilion-master');
      if (!m) {
        m = el(doc, 'input', { type: 'checkbox', id: 'ilion-master', className: 'ilion-pick-master' });
        m.setAttribute('aria-label', 'Alle Dateien auswählen');
        m.addEventListener('click', (e) => e.stopPropagation());
        el(doc, 'label', { className: 'ilion-master' }).append(m, el(doc, 'span'));
      }
      const label = m.parentElement;
      if (label.nextElementSibling !== first) first.before(label);
    }
    U.refresh(doc);
    let banner = doc.getElementById('ilion-broken');
    if (rows.length === 0 && doc.querySelector(U.SEL.fileIcon)) {
      if (!banner && doc.body) {
        banner = el(doc, 'div', { id: 'ilion-broken', textContent: BROKEN });
        banner.setAttribute('role', 'alert');
        doc.body.prepend(banner);
      }
    } else if (banner) banner.remove();
    return added;
  };
})();
