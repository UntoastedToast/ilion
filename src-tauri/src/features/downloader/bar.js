// Selection bar: master checkbox, status line, progress text and U.start.
(() => {
  const U = ((globalThis.Ilion = globalThis.Ilion || {}).downloader = globalThis.Ilion.downloader || {});

  const MAX_ENQUEUE = 200; // Rust rejects more than 200 ref_ids per enqueue
  const ENQUEUE_ERR = 'Fehler beim Einreihen';
  const { el, picks, show } = U;
  const mgrs = new WeakMap(); // doc -> download manager

  // One place that derives all selection-dependent UI (master box, bar, status colors).
  const refresh = (U.refresh = (doc) => {
    const boxes = picks(doc);
    const total = boxes.length;
    const n = boxes.filter((b) => b.checked).length;
    const all = total > 0 && n === total;
    const m = doc.getElementById('ilion-master');
    if (m) {
      m.checked = all;
      m.indeterminate = n > 0 && !all;
      m.parentElement.lastChild.textContent = `Alle auswählen (${total === 1 ? '1 Datei' : `${total} Dateien`})`;
    }
    const bar = doc.getElementById('ilion-bar');
    if (!bar) return;
    show(bar, n > 0 || doc.getElementById('ilion-status').textContent !== '');
    const btn = doc.getElementById('ilion-load');
    show(btn, n > 0);
    btn.textContent = n === 1 ? '1 Datei laden' : `${n} Dateien laden`;
    const count = doc.getElementById('ilion-count');
    show(count, n > 0);
    count.textContent = `${n} ausgewählt`;
    doc.getElementById('ilion-all').textContent = all ? 'Auswahl aufheben' : 'Alle auswählen';
  });
  const setAll = (doc, on) => { picks(doc).forEach((b) => { b.checked = on; }); refresh(doc); };
  const toggleAll = (doc) => setAll(doc, picks(doc).some((b) => !b.checked));
  /** The only writer of the status line; kind is 'ok' | 'warn' | 'login' and drives the bar colors. */
  const setStatus = (doc, text, kind = 'ok') => {
    doc.getElementById('ilion-status').textContent = text;
    doc.getElementById('ilion-bar').dataset.kind = kind;
    refresh(doc);
  };

  U.progress = (p, doc = document) => {
    progressText(p, doc);
    mgrs.get(doc)?.update(p);
  };
  const progressText = (p, doc) => {
    if (!doc.getElementById('ilion-bar')) return;
    const { total, done, failed, paused, received, expected } = p;
    if (!total) return;
    if (paused) { setStatus(doc, 'Anmeldung nötig – Downloads warten', 'login'); return; }
    let t = `${done}/${total} geladen`;
    if (failed > 0) t += ` · ${failed} fehlgeschlagen`;
    if (done + failed === total) t = `Fertig: ${t}`;
    else if (expected > 0) t += ` · ${U.pct(received, expected)} %`;
    setStatus(doc, t);
  };

  U.start = (doc, bridge, pageUrl) => {
    if (!doc.body) { doc.addEventListener('DOMContentLoaded', () => U.start(doc, bridge, pageUrl), { once: true }); return; }
    const root = doc.documentElement;
    if (root.dataset.ilionStarted) return;
    root.dataset.ilionStarted = '1';

    if (!doc.getElementById('ilion-style')) (doc.head || root).append(el(doc, 'style', { id: 'ilion-style', textContent: U.CSS }));
    const bar = el(doc, 'div', { id: 'ilion-bar', className: 'ilion-fx' });
    bar.setAttribute('role', 'region');
    bar.setAttribute('aria-label', 'Ilion Downloads');
    const btn = el(doc, 'button', { id: 'ilion-load', type: 'button', className: 'ilion-fx ilion-w' });
    const status = el(doc, 'span', { id: 'ilion-status' });
    status.setAttribute('aria-live', 'polite');
    const all = el(doc, 'button', { id: 'ilion-all', type: 'button' });
    const close = el(doc, 'button', { id: 'ilion-close', type: 'button' });
    close.setAttribute('aria-label', 'Schließen');
    show(bar, false);
    bar.dataset.kind = 'ok';
    const mgr = U.manager(doc, bridge);
    mgrs.set(doc, mgr);
    bar.append(el(doc, 'span', { id: 'ilion-count', className: 'ilion-fx ilion-w' }), all, btn, el(doc, 'span', { id: 'ilion-spacer' }), status,
      mgr.nodes.open, mgr.nodes.details, close, mgr.nodes.fold);
    doc.body.append(bar);

    refresh(doc);
    doc.addEventListener('change', (e) => {
      if (e.target.id === 'ilion-master') setAll(doc, e.target.checked);
      else if (e.target.classList?.contains('ilion-pick')) refresh(doc);
    });
    all.addEventListener('click', () => toggleAll(doc));
    close.addEventListener('click', () => {
      mgr.dismiss();
      if (!mgr.busy()) setStatus(doc, '');
      setAll(doc, false);
    });
    doc.addEventListener('keydown', (e) => {
      const t = e.target;
      const typing = t.isContentEditable || t.matches?.('textarea,select,input:not([type=checkbox])');
      if (e.key === 'Escape' && !bar.hidden && !typing) setAll(doc, false);
    });

    // Sends the ids in chunks of MAX_ENQUEUE and reports failed chunks in the status line.
    const enqueueChunks = (ids, course) => {
      const chunks = Math.ceil(ids.length / MAX_ENQUEUE);
      const results = [];
      try {
        for (let i = 0; i < ids.length; i += MAX_ENQUEUE)
          results.push(Promise.resolve(bridge.enqueue(ids.slice(i, i + MAX_ENQUEUE), course)).then(() => true, () => false));
      } catch { /* chunks not started count as failed */ }
      Promise.all(results).then((oks) => {
        const bad = chunks - oks.filter(Boolean).length;
        if (!bad) { if (status.textContent.startsWith(ENQUEUE_ERR)) setStatus(doc, ''); return; }
        setStatus(doc, chunks > 1 && bad < chunks ? `${ENQUEUE_ERR} (${bad} von ${chunks} Blöcken)` : ENQUEUE_ERR, 'warn');
      });
    };
    btn.addEventListener('click', () => {
      const ids = picks(doc).filter((b) => b.checked).map((b) => Number(b.dataset.refId));
      if (!ids.length) return;
      const course = U.courseName(doc, pageUrl);
      setAll(doc, false);
      enqueueChunks(ids, course);
    });

    U.scan(doc);
    let timer;
    new MutationObserver(() => {
      clearTimeout(timer);
      timer = setTimeout(() => U.scan(doc), 200);
    }).observe(doc.body, { childList: true, subtree: true });
  };
})();
