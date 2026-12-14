import { boot as start, loadFixture, J, P, URL } from './test-helpers.js';

let bridge;
beforeEach(() => { vi.useFakeTimers(); bridge = { enqueue: vi.fn().mockResolvedValue(null) }; });
afterEach(() => vi.useRealTimers());

test('eine Checkbox je Datei-Zeile, idempotent', () => {
  const doc = start(bridge); Ilion.downloader.scan(doc);
  const boxes = [...doc.querySelectorAll('.ilion-pick')];
  expect(boxes.map(b => +b.dataset.refId)).toEqual([111, 222, 333, 444]);
  expect(boxes[0].getAttribute('aria-label')).toBe('Datei auswählen: Blatt 1');
});
test('ajax_rows_get_checkbox', async () => {
  const doc = start(bridge);
  doc.body.insertAdjacentHTML('beforeend',
    '<div class="ilContainerListItemOuter" id="item_row_9"><a href="goto.php/file/555/download">Nachtrag</a></div>');
  await Promise.resolve(); vi.advanceTimersByTime(200);
  expect(doc.querySelector('.ilion-pick[data-ref-id="555"]')).not.toBeNull();
});
test('Leiste reiht Auswahl mit Kursname ein', async () => {
  const doc = start(bridge);
  doc.querySelector('[data-ref-id="111"]').click(); doc.querySelector('[data-ref-id="333"]').click();
  expect(doc.querySelector('#ilion-load').textContent).toBe('2 Dateien laden');
  doc.querySelector('#ilion-load').click();
  expect(bridge.enqueue).toHaveBeenCalledWith([111, 333], 'Analysis I (WiSe 26/27)');
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(0);
});
test('Banner nur bei Datei-Icons ohne Treffer', () => {
  const bad = start(bridge, 'broken.html');
  expect(bad.querySelector('#ilion-broken')).not.toBeNull();
  const ok = start(bridge);
  expect(ok.querySelector('#ilion-broken')).toBeNull();
});
test('Fehler beim Einreihen wird angezeigt', async () => {
  bridge.enqueue = vi.fn().mockRejectedValue(new Error('x'));
  const doc = start(bridge);
  doc.querySelector('[data-ref-id="111"]').click(); doc.querySelector('#ilion-load').click();
  await vi.advanceTimersByTimeAsync(0);
  expect(doc.querySelector('#ilion-status').textContent).toBe('Fehler beim Einreihen');
});
const many = (doc, n) => {
  const row = doc.querySelector('.ilion-pick').parentElement;
  for (let i = 0; i < n; i++)
    row.parentElement.insertAdjacentHTML('beforeend',
      `<div class="ilContainerListItemOuter"><a href="goto.php/file/${1000 + i}/download">F${i}</a></div>`);
  Ilion.downloader.scan(doc);
  doc.querySelectorAll('.ilion-pick').forEach(b => { b.checked = true; });
  doc.querySelector('.ilion-pick').dispatchEvent(new Event('change', { bubbles: true }));
};
test('mehr als 200 Dateien werden in Blöcken eingereiht', () => {
  const doc = start(bridge); many(doc, 197);
  const all = [...doc.querySelectorAll('.ilion-pick')].map(b => +b.dataset.refId);
  expect(all.length).toBe(201);
  doc.querySelector('#ilion-load').click();
  expect(bridge.enqueue).toHaveBeenCalledTimes(2);
  const [a, b] = bridge.enqueue.mock.calls;
  expect(a[0]).toEqual(all.slice(0, 200)); expect(b[0]).toEqual(all.slice(200));
  expect(a[1]).toBe(b[1]);
});
test('ein fehlschlagender Block zeigt die Fehlermeldung', async () => {
  bridge.enqueue = vi.fn().mockResolvedValueOnce(null).mockRejectedValueOnce(new Error('x'));
  const doc = start(bridge); many(doc, 197);
  doc.querySelector('#ilion-load').click();
  await vi.advanceTimersByTimeAsync(0);
  expect(doc.querySelector('#ilion-status').textContent).toBe('Fehler beim Einreihen (1 von 2 Blöcken)');
});
test('Fehlermeldung verschwindet nach erfolgreichem Einreihen', async () => {
  bridge.enqueue = vi.fn().mockRejectedValueOnce(new Error('x')).mockResolvedValue(null);
  const doc = start(bridge);
  doc.querySelector('[data-ref-id="111"]').click(); doc.querySelector('#ilion-load').click();
  await vi.advanceTimersByTimeAsync(0);
  expect(doc.querySelector('#ilion-status').textContent).toBe('Fehler beim Einreihen');
  doc.querySelector('[data-ref-id="111"]').click(); doc.querySelector('#ilion-load').click();
  await vi.advanceTimersByTimeAsync(0);
  expect(doc.querySelector('#ilion-status').textContent).toBe('');
});
test('synchroner Fehler bei einem späteren Block gibt keine unbehandelte Ablehnung', async () => {
  const rejected = Promise.reject(new Error('first'));
  bridge.enqueue = vi.fn().mockReturnValueOnce(rejected).mockImplementationOnce(() => { throw new Error('sync'); });
  const unhandled = vi.fn(); process.on('unhandledRejection', unhandled);
  const doc = start(bridge); many(doc, 197);
  doc.querySelector('#ilion-load').click();
  vi.useRealTimers(); await new Promise(r => setTimeout(r, 20));
  process.off('unhandledRejection', unhandled);
  expect(unhandled).not.toHaveBeenCalled();
  expect(doc.querySelector('#ilion-status').textContent).toBe('Fehler beim Einreihen');
});
test('zweiter start ist ein No-op', () => {
  const doc = start(bridge); Ilion.downloader.start(doc, bridge, URL);
  expect(doc.querySelectorAll('#ilion-bar').length).toBe(1);
});
test('start ohne body wartet auf DOMContentLoaded', () => {
  const doc = loadFixture('course.html'); const body = doc.body; body.remove();
  expect(() => Ilion.downloader.start(doc, bridge, URL)).not.toThrow();
  doc.documentElement.append(body); doc.dispatchEvent(new Event('DOMContentLoaded'));
  expect(doc.querySelector('#ilion-bar')).not.toBeNull();
});
test('Banner verschwindet, sobald Zeilen erscheinen', async () => {
  const doc = start(bridge, 'broken.html');
  expect(doc.querySelector('#ilion-broken')).not.toBeNull();
  doc.body.insertAdjacentHTML('beforeend', '<div class="ilContainerListItemOuter"><a href="goto.php/file/5/download">X</a></div>');
  await Promise.resolve(); vi.advanceTimersByTime(200);
  expect(doc.querySelector('#ilion-broken')).toBeNull();
});
test('scan liefert beim zweiten Aufruf 0', () => {
  const doc = loadFixture('course.html');
  expect(Ilion.downloader.scan(doc)).toBe(4); expect(Ilion.downloader.scan(doc)).toBe(0);
});
test('Button ist ohne Auswahl versteckt und sichtbar mit Auswahl', () => {
  const doc = start(bridge);
  const btn = doc.querySelector('#ilion-load');
  expect(btn.hidden).toBe(true);
  doc.querySelector('[data-ref-id="111"]').click();
  expect(btn.hidden).toBe(false);
  doc.querySelector('[data-ref-id="111"]').click();
  expect(btn.hidden).toBe(true);
});
test.each([
  [{ total: 3, done: 1, failed: 0, paused: false, received: 50, expected: 100 }, '1/3 geladen · 50 %'],
  [{ total: 3, done: 1, failed: 0, paused: true, received: 0, expected: 0 }, 'Anmeldung nötig – Downloads warten'],
  [{ total: 2, done: 1, failed: 1, paused: false, received: 0, expected: 0 }, 'Fertig: 1/2 geladen · 1 fehlgeschlagen'],
  [{ total: 3, done: 1, failed: 0, paused: false, received: 500, expected: 100 }, '1/3 geladen · 100 %'],
])('progress(%o)', (p, text) => {
  const doc = start(bridge); Ilion.downloader.progress(p, doc);
  expect(doc.querySelector('#ilion-status').textContent).toBe(text);
});
test('progress: paused, dann fertig', () => {
  const doc = start(bridge);
  Ilion.downloader.progress({ total: 2, done: 1, failed: 0, paused: true, received: 0, expected: 0 }, doc);
  Ilion.downloader.progress({ total: 2, done: 2, failed: 0, paused: false, received: 0, expected: 0 }, doc);
  expect(doc.querySelector('#ilion-status').textContent).toBe('Fertig: 2/2 geladen');
});
test('progress: total 0 ändert nichts', () => {
  const doc = start(bridge);
  Ilion.downloader.progress({ total: 0, done: 0, failed: 0, paused: false, received: 0, expected: 0 }, doc);
  expect(doc.querySelector('#ilion-status').textContent).toBe('');
});
test('genau ein #ilion-style, auch nach zweitem start', () => {
  const doc = start(bridge); Ilion.downloader.start(doc, bridge, URL);
  expect(doc.querySelectorAll('#ilion-style').length).toBe(1);
  expect(doc.querySelector('#ilion-style').parentElement).toBe(doc.head);
});
test('kind: warn bei Fehler, login bei Anmeldepause, danach wieder ok', async () => {
  bridge.enqueue = vi.fn().mockRejectedValueOnce(new Error('x')).mockResolvedValue(null);
  const doc = start(bridge);
  const st = doc.querySelector('#ilion-status'); const kind = () => doc.querySelector('#ilion-bar').dataset.kind;
  doc.querySelector('[data-ref-id="111"]').click(); doc.querySelector('#ilion-load').click();
  await vi.advanceTimersByTimeAsync(0);
  expect(kind()).toBe('warn');
  doc.querySelector('[data-ref-id="111"]').click(); doc.querySelector('#ilion-load').click();
  await vi.advanceTimersByTimeAsync(0);
  expect(st.textContent).toBe(''); expect(kind()).toBe('ok');
  Ilion.downloader.progress({ total: 2, done: 0, failed: 0, paused: true, received: 0, expected: 0 }, doc);
  expect(kind()).toBe('login');
  Ilion.downloader.progress({ total: 2, done: 1, failed: 0, paused: false, received: 0, expected: 0 }, doc);
  expect(kind()).toBe('ok');
});

const boot = () => start(bridge);
const box = (doc, id) => doc.querySelector(`[data-ref-id="${id}"]`);
const shiftClick = (b) => b.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true }));
test('Master-Kästchen genau einmal, vor der ersten Zeile, drei Zustände', () => {
  const doc = boot(); Ilion.downloader.scan(doc);
  expect(doc.querySelectorAll('#ilion-master').length).toBe(1);
  const m = doc.querySelector('#ilion-master');
  expect(m.parentElement.nextElementSibling).toBe(box(doc, 111).parentElement);
  expect(m.parentElement.textContent).toBe('Alle auswählen (4 Dateien)');
  expect([m.checked, m.indeterminate]).toEqual([false, false]);
  box(doc, 111).click();
  expect([m.checked, m.indeterminate]).toEqual([false, true]);
  ['222', '333', '444'].forEach((i) => box(doc, i).click());
  expect([m.checked, m.indeterminate]).toEqual([true, false]);
});
test('Master-Klick wählt alles und hebt auf', () => {
  const doc = boot(); const m = doc.querySelector('#ilion-master');
  box(doc, 111).click(); m.click();
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(4);
  m.click();
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(0);
});
test('#ilion-all schaltet um und wechselt die Beschriftung', () => {
  const doc = boot(); const all = doc.querySelector('#ilion-all');
  box(doc, 111).click();
  expect(all.textContent).toBe('Alle auswählen');
  all.click();
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(4);
  expect(all.textContent).toBe('Auswahl aufheben');
  expect(doc.querySelector('#ilion-master').checked).toBe(true);
  all.click();
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(0);
  expect(all.textContent).toBe('Alle auswählen');
});
test('Shift-Klick wählt den Bereich', () => {
  const doc = boot();
  box(doc, 111).click(); shiftClick(box(doc, 333));
  expect([...doc.querySelectorAll('.ilion-pick')].map((b) => b.checked)).toEqual([true, true, true, false]);
  expect(doc.querySelector('#ilion-count').textContent).toBe('3 ausgewählt');
});
test('Escape leert die Auswahl, aber nicht in Eingabefeldern', () => {
  const doc = boot(); const key = (t) => t.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  box(doc, 111).click();
  const input = doc.body.appendChild(doc.createElement('input')); key(input);
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(1);
  key(doc.body);
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(0);
});
test('Zähler und hidden der Leiste folgen Auswahl und Status', () => {
  const doc = boot(); const bar = doc.querySelector('#ilion-bar'); const n = doc.querySelector('#ilion-count');
  expect(bar.hidden).toBe(true); expect(n.hidden).toBe(true);
  box(doc, 111).click(); box(doc, 222).click();
  expect(bar.hidden).toBe(false); expect(n.textContent).toBe('2 ausgewählt');
  box(doc, 111).click(); box(doc, 222).click();
  expect(bar.hidden).toBe(true);
  Ilion.downloader.progress({ total: 2, done: 1, failed: 0, paused: false, received: 0, expected: 0 }, doc);
  expect(bar.hidden).toBe(false);
});
test('Schließen leert Auswahl und Status, nicht bei laufendem Download', () => {
  const doc = boot(); const bar = doc.querySelector('#ilion-bar');
  Ilion.downloader.progress({ total: 2, done: 2, failed: 0, paused: false, received: 0, expected: 0 }, doc);
  box(doc, 111).click(); doc.querySelector('#ilion-close').click();
  expect(doc.querySelectorAll('.ilion-pick:checked').length).toBe(0);
  expect(doc.querySelector('#ilion-status').textContent).toBe(''); expect(bar.hidden).toBe(true);
  Ilion.downloader.progress(P([J(111, 'done'), J(222, 'active')]), doc);
  doc.querySelector('#ilion-close').click();
  expect(doc.querySelector('#ilion-status').textContent).toBe('1/2 geladen');
  expect(doc.querySelector('#ilion-close').getAttribute('aria-label')).toBe('Schließen');
});
test('scan nach DOM-Wachstum: ein Master, neuer Nenner', async () => {
  const doc = boot();
  doc.body.insertAdjacentHTML('beforeend',
    '<div class="ilContainerListItemOuter"><a href="goto.php/file/556/download">Neu</a></div>');
  await Promise.resolve(); vi.advanceTimersByTime(200);
  expect(doc.querySelectorAll('#ilion-master').length).toBe(1);
  expect(doc.querySelector('#ilion-master').parentElement.textContent).toBe('Alle auswählen (5 Dateien)');
});

// Download manager
const mgr = () => { bridge.openFolder = vi.fn().mockResolvedValue(null); const doc = boot(); return doc; };
const panel = (doc) => doc.querySelector('#ilion-panel');
const rows = (doc) => [...doc.querySelectorAll('.ilion-job')].map((r) => r.textContent);
const RUN = [J(111, 'done', 0), J(222, 'active', 0, 45, 100), J(999, 'queued', 0)];
const FIN = [J(111, 'done', 0), J(222, 'done', 0)];

test('Manager: Liste je Zustand mit Titeln, Fallback und Fortschrittslinie', () => {
  const doc = mgr(); Ilion.downloader.progress(P(RUN), doc);
  expect(panel(doc).hidden).toBe(false);
  expect(rows(doc)).toEqual(['Blatt 1fertig', 'Skriptlädt 45 %', 'Datei 999wartet']);
  const [done, active, queued] = doc.querySelectorAll('.ilion-job');
  expect(done.classList.contains('ilion-fin')).toBe(true);
  expect(active.classList.contains('ilion-active')).toBe(true);
  expect(active.querySelector('.ilion-l').hidden).toBe(false);
  expect(active.querySelector('i').style.width).toBe('45%');
  expect(queued.querySelector('.ilion-l').hidden).toBe(true);
  Ilion.downloader.progress(P([J(111, 'failed')]), doc);
  expect(rows(doc)).toEqual(['Blatt 1Fehler']);
});
test('Manager: Gruppierung nach Batch, neuester zuerst, je Ordner-Schaltfläche', () => {
  const doc = mgr();
  Ilion.downloader.progress(P([J(111, 'done', 0), J(222, 'queued', 1)], [{ id: 0, folder: 'Seminar' }, { id: 1, folder: 'Mathe' }]), doc);
  const groups = [...doc.querySelectorAll('.ilion-batch')];
  expect(groups.map((g) => g.querySelector('.ilion-folder').textContent)).toEqual(['Ordner öffnen: Mathe', 'Ordner öffnen: Seminar']);
  expect(groups.map((g) => g.querySelectorAll('.ilion-job').length)).toEqual([1, 1]);
});
test('Manager: Ordner öffnen ruft die Bridge mit der Batch-ID', () => {
  const doc = mgr();
  Ilion.downloader.progress(P([J(111, 'done', 0), J(222, 'queued', 4)], [{ id: 0, folder: 'Seminar' }, { id: 4, folder: 'Mathe' }]), doc);
  doc.querySelectorAll('.ilion-folder')[1].click();
  expect(bridge.openFolder).toHaveBeenLastCalledWith(0);
  Ilion.downloader.progress(P(FIN.map((j) => ({ ...j, batch: 4 })), [{ id: 4, folder: 'Mathe' }]), doc);
  vi.advanceTimersByTime(5000);
  const open = doc.querySelector('#ilion-open'); expect(open.hidden).toBe(false);
  open.click();
  expect(bridge.openFolder).toHaveBeenLastCalledWith(4);
});
test('Manager: klappt 5 s nach Ende ein, nicht während Läufen', () => {
  const doc = mgr(); Ilion.downloader.progress(P(RUN), doc);
  vi.advanceTimersByTime(60000); expect(panel(doc).hidden).toBe(false);
  Ilion.downloader.progress(P(FIN), doc);
  vi.advanceTimersByTime(4900); expect(panel(doc).hidden).toBe(false);
  vi.advanceTimersByTime(200);
  expect(panel(doc).hidden).toBe(true);
  expect(doc.querySelector('#ilion-bar').hidden).toBe(false);
  expect(doc.querySelector('#ilion-status').textContent).toBe('Fertig: 2/2 geladen');
  expect(doc.querySelector('#ilion-details').getAttribute('aria-expanded')).toBe('false');
});
test('Manager: neuer Batch klappt wieder auf, auch nach manuellem Einklappen', () => {
  const doc = mgr(); const d = doc.querySelector('#ilion-details');
  Ilion.downloader.progress(P(FIN), doc); vi.advanceTimersByTime(5100);
  expect(panel(doc).hidden).toBe(true);
  Ilion.downloader.progress(P([...FIN, J(5, 'queued', 1)], [{ id: 0, folder: 'A' }, { id: 1, folder: 'B' }]), doc);
  expect(panel(doc).hidden).toBe(false);
  d.click(); expect(panel(doc).hidden).toBe(true);
  Ilion.downloader.progress(P([...FIN, J(5, 'active', 1)], [{ id: 0, folder: 'A' }, { id: 1, folder: 'B' }]), doc);
  expect(panel(doc).hidden).toBe(true); // manual choice sticks
  Ilion.downloader.progress(P([...FIN, J(5, 'done', 1), J(6, 'queued', 2)], [{ id: 2, folder: 'C' }]), doc);
  expect(panel(doc).hidden).toBe(false);
});
test('Manager: Downloads-Schalter mit aria-expanded, manuell offen bleibt offen', () => {
  const doc = mgr(); const d = doc.querySelector('#ilion-details');
  expect(d.textContent).toBe('Downloads');
  expect(d.hidden).toBe(true);
  Ilion.downloader.progress(P(FIN), doc); // fresh page, nothing running: collapsed
  expect([d.hidden, d.getAttribute('aria-expanded'), panel(doc).hidden]).toEqual([false, 'false', true]);
  d.click();
  expect([d.getAttribute('aria-expanded'), panel(doc).hidden]).toEqual(['true', false]);
  vi.advanceTimersByTime(60000); expect(panel(doc).hidden).toBe(false);
  d.click(); expect(panel(doc).hidden).toBe(true);
});
test('Manager: Zusammenfassung ist live, Zeilen nicht', () => {
  const doc = mgr(); Ilion.downloader.progress(P(RUN), doc);
  expect(doc.querySelector('#ilion-status').getAttribute('aria-live')).toBe('polite');
  expect(panel(doc).querySelector('[aria-live]')).toBeNull();
});
test('Manager: × blendet fertige Batches aus und versteckt die Leiste', () => {
  const doc = mgr(); Ilion.downloader.progress(P(FIN), doc);
  doc.querySelector('#ilion-close').click();
  expect(doc.querySelector('#ilion-bar').hidden).toBe(true);
  expect(doc.querySelectorAll('.ilion-job').length).toBe(0);
  expect(doc.querySelector('#ilion-details').hidden).toBe(true);
  Ilion.downloader.progress(P([...FIN, J(7, 'queued', 1)], [{ id: 1, folder: 'N' }]), doc);
  expect(rows(doc)).toEqual(['Datei 7wartet']);
});
test('Manager: Fehler-Zeile und Anmeldepause', () => {
  const doc = mgr();
  Ilion.downloader.progress(P([J(111, 'failed'), J(222, 'queued')], undefined, { paused: true }), doc);
  expect(doc.querySelector('#ilion-bar').dataset.kind).toBe('login');
  expect(rows(doc)).toEqual(['Blatt 1Fehler', 'Skriptwartet']);
  expect(panel(doc).hidden).toBe(false);
});
test('Manager: Auswahlzeile bleibt vor der Liste', () => {
  const doc = mgr(); Ilion.downloader.progress(P(RUN), doc); box(doc, 111).click();
  const kids = [...doc.querySelector('#ilion-bar').children].map((c) => c.id);
  expect(kids.indexOf('ilion-count')).toBeLessThan(kids.indexOf('ilion-fold'));
  expect(kids.at(-1)).toBe('ilion-fold');
});
test('Manager: Liste ist per Tastatur scrollbar, eingeklappt nicht im Tab-Pfad', () => {
  const doc = mgr(); Ilion.downloader.progress(P(RUN), doc);
  expect([panel(doc).getAttribute('role'), panel(doc).getAttribute('aria-label'), panel(doc).tabIndex]).toEqual(['region', 'Downloads', 0]);
  Ilion.downloader.progress(P(FIN), doc); vi.advanceTimersByTime(5100);
  expect(panel(doc).hasAttribute('tabindex')).toBe(false);
});

// Motion
test('show: hidden und inert wechseln gemeinsam, nichts Eingeklapptes ist fokussierbar', () => {
  const doc = mgr(); Ilion.downloader.progress(P(FIN), doc); // collapsed: details visible, panel and open button follow state
  const bar = doc.querySelector('#ilion-bar'), d = doc.querySelector('#ilion-details');
  for (const n of bar.querySelectorAll('.ilion-fx')) expect(n.hasAttribute('inert')).toBe(n.hidden);
  expect(panel(doc).hidden && panel(doc).hasAttribute('inert')).toBe(true);
  expect(doc.querySelector('#ilion-fold').hidden).toBe(true);
  d.click();
  for (const n of bar.querySelectorAll('.ilion-fx')) expect(n.hasAttribute('inert')).toBe(n.hidden);
  expect([panel(doc).hidden, doc.querySelector('#ilion-fold').hidden]).toEqual([false, false]);
  Ilion.downloader.show(d, false);
  expect([d.hidden, d.hasAttribute('inert')]).toEqual([true, true]);
  Ilion.downloader.show(d, true);
  expect([d.hidden, d.hasAttribute('inert')]).toEqual([false, false]);
});
test('Bewegung nur hinter prefers-reduced-motion:no-preference, eine Sprache', () => {
  const css = Ilion.downloader.CSS, { dur, ease, only } = Ilion.motion;
  const gated = only('X');
  expect(gated).toBe('@media (prefers-reduced-motion:no-preference){X}');
  const start = css.indexOf('@media (prefers-reduced-motion:no-preference)');
  expect(start).toBeGreaterThan(-1);
  const outside = css.slice(0, start) + css.slice(css.indexOf('@keyframes ilion-in'));
  expect(outside).not.toMatch(/transition|animation/);
  expect(css).toContain(`${dur} ${ease}`);
  expect(css).not.toMatch(/ease-out|\.16s/);
  expect(css).toContain('@media (prefers-reduced-motion:reduce){#ilion-bar[hidden]');
});
