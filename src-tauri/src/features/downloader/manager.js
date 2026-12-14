// Download manager: job list per batch under the bar row.
(() => {
  const U = ((globalThis.Ilion = globalThis.Ilion || {}).downloader = globalThis.Ilion.downloader || {});

  const { el, titles, show } = U;
  const AUTO_MIN_MS = 5000;
  const pct = U.pct = (received, expected) => Math.min(100, Math.floor((100 * received) / expected));
  const STATE = { queued: ['wartet'], active: ['', 'ilion-active'], done: ['fertig', 'ilion-fin'], failed: ['Fehler', 'ilion-bad'] }; // [text, row class]
  const stateText = (j) => (j.state === 'active'
    ? (j.expected > 0 ? `lädt ${pct(j.received, j.expected)} %` : 'lädt')
    : STATE[j.state]?.[0] || '');
  /** List of jobs per batch under the bar row: expanded while running, collapses 5 s after the end. */
  U.manager = (doc, bridge) => {
    const fold = el(doc, 'div', { id: 'ilion-fold', className: 'ilion-fx' }); // animates the height, the panel scrolls
    const panel = el(doc, 'div', { id: 'ilion-panel', className: 'ilion-fx' });
    fold.append(panel);
    show(fold, false); show(panel, false);
    panel.setAttribute('role', 'region');
    panel.setAttribute('aria-label', 'Downloads');
    const details = el(doc, 'button', { id: 'ilion-details', type: 'button', textContent: 'Downloads', className: 'ilion-fx ilion-w' });
    show(details, false);
    details.setAttribute('aria-expanded', 'false');
    details.setAttribute('aria-controls', 'ilion-panel');
    const open = el(doc, 'button', { id: 'ilion-open', type: 'button', textContent: 'Ordner öffnen', className: 'ilion-fx ilion-w' });
    show(open, false);
    const m = { jobs: [], batches: [], paused: false, expanded: false, seen: null, dismissed: new Set(), timer: 0 };
    const groups = new Map(); // batch id -> { sec, btn, list, rows }
    const running = () => m.jobs.some((j) => j.state === 'queued' || j.state === 'active');
    m.busy = () => !m.paused && running();
    const openFolder = (id) => {
      try { Promise.resolve(bridge.openFolder(id)).catch(() => {}); } catch { /* no folder button without bridge support */ }
    };
    const arm = () => {
      clearTimeout(m.timer);
      if (running() || !m.expanded) return;
      m.timer = setTimeout(() => { m.expanded = false; render(); }, AUTO_MIN_MS);
    };
    const newGroup = (id) => {
      const btn = el(doc, 'button', { type: 'button', className: 'ilion-folder ilion-fx ilion-h' });
      btn.addEventListener('click', () => openFolder(id));
      const list = el(doc, 'ul', { className: 'ilion-jobs' });
      const sec = el(doc, 'div', { className: 'ilion-batch' });
      sec.append(btn, list);
      return { sec, btn, list, rows: [] };
    };
    const newRow = () => {
      const t = el(doc, 'span', { className: 'ilion-t' }), s = el(doc, 'span', { className: 'ilion-s' });
      const i = el(doc, 'i'), l = el(doc, 'span', { className: 'ilion-l ilion-fx ilion-h' });
      l.setAttribute('aria-hidden', 'true');
      l.append(i);
      const li = el(doc, 'li', { className: 'ilion-job' });
      li.append(t, s, l);
      return { li, t, s, l, i };
    };
    // Updates in place: rebuilding on every progress push would drop keyboard focus and hover.
    const render = () => {
      const jobs = m.jobs.filter((j) => !m.dismissed.has(j.batch));
      const ids = [...new Set(jobs.map((j) => j.batch))].sort((a, b) => b - a);
      const folders = new Map(m.batches.map((b) => [b.id, b.folder]));
      for (const [id, g] of groups) if (!ids.includes(id)) { g.sec.remove(); groups.delete(id); }
      ids.forEach((id, k) => {
        let g = groups.get(id);
        if (!g) groups.set(id, (g = newGroup(id)));
        if (panel.children[k] !== g.sec) panel.insertBefore(g.sec, panel.children[k] || null);
        const f = folders.get(id);
        show(g.btn, f !== undefined);
        g.btn.textContent = f ? `Ordner öffnen: ${f}` : 'Ordner öffnen';
        const mine = jobs.filter((j) => j.batch === id);
        while (g.rows.length > mine.length) g.rows.pop().li.remove();
        mine.forEach((j, n) => {
          let r = g.rows[n];
          if (!r) { r = newRow(); g.rows[n] = r; g.list.append(r.li); }
          r.t.textContent = titles.get(doc)?.get(j.refId) || `Datei ${j.refId}`;
          r.s.textContent = stateText(j);
          r.li.className = `ilion-job ${STATE[j.state]?.[1] || ''}`.trim();
          show(r.l, j.state === 'active');
          r.i.style.width = j.expected > 0 ? `${pct(j.received, j.expected)}%` : '0%';
        });
      });
      const expanded = ids.length > 0 && m.expanded;
      show(fold, expanded); show(panel, expanded);
      if (expanded) panel.tabIndex = 0; else panel.removeAttribute('tabindex'); // scrollable by keyboard only while shown
      show(details, ids.length > 0);
      details.setAttribute('aria-expanded', String(expanded));
      const latest = ids.find((id) => folders.has(id));
      show(open, !expanded && latest !== undefined);
      open.dataset.batch = String(latest);
    };
    m.update = (p) => {
      m.jobs = p.jobs || [];
      m.batches = p.batches || [];
      m.paused = !!p.paused;
      const top = m.jobs.reduce((a, j) => Math.max(a, j.batch), -1);
      if (m.seen === null) { m.seen = top; m.expanded = running(); } // a fresh page starts collapsed if nothing runs
      else if (top > m.seen) { m.seen = top; m.expanded = true; }
      arm();
      render();
    };
    /** Hides the finished batches (the × button). */
    m.dismiss = () => {
      for (const j of m.jobs) if (!m.jobs.some((o) => o.batch === j.batch && (o.state === 'queued' || o.state === 'active'))) m.dismissed.add(j.batch);
      render();
    };
    details.addEventListener('click', () => { m.expanded = !m.expanded; render(); });
    open.addEventListener('click', () => openFolder(Number(open.dataset.batch)));
    m.nodes = { fold, panel, details, open };
    return m;
  };
})();
