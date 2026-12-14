(function () {
  'use strict';
  const ns = (globalThis.Ilion = globalThis.Ilion || {});
  let items = [], visible = [], selected = null, lastId = null;

  // Strip diacritics and also transliterate umlauts, so "koeln" and "koln" both find "Köln".
  const fold = (s) => s.toLowerCase().replace(/ß/g, 'ss');
  const strip = (s) => fold(s).normalize('NFD').replace(/[̀-ͯ]/g, '');
  const translit = (s) => fold(s).replace(/ä/g, 'ae').replace(/ö/g, 'oe').replace(/ü/g, 'ue').normalize('NFD').replace(/[̀-ͯ]/g, '');

  function filter(list, query) {
    const q = (query || '').trim();
    if (!q) return list.slice();
    const qs = strip(q), qt = translit(q);
    return list.filter((i) => {
      const t = i.name + ' ' + i.host;
      return strip(t).includes(qs) || translit(t).includes(qt);
    });
  }

  const PALETTE = ['#00587c', '#003f5a', '#0b6e8a', '#2d5a87', '#1f6f6b']; // white text >= 6:1
  const SKIP = new Set(['zu', 'der', 'für', 'fuer', 'von', 'und', 'am', 'in']);
  const hue = (id) => PALETTE[[...id].reduce((h, c) => (h * 37 + c.charCodeAt(0)) >>> 0, 7) % PALETTE.length];
  const initials = (name) => {
    const w = name.split(/\s+/).filter((x) => x && !SKIP.has(x.toLowerCase()));
    return (w.length > 1 ? w[0][0] + w[1][0] : (w[0] || '?').slice(0, 2)).toUpperCase();
  };
  const SVG = 'http://www.w3.org/2000/svg';
  function check() {
    const s = document.createElementNS(SVG, 'svg'), p = document.createElementNS(SVG, 'path');
    s.setAttribute('viewBox', '0 0 20 20');
    s.setAttribute('class', 'tick');
    s.setAttribute('aria-hidden', 'true');
    p.setAttribute('d', 'm4.5 10.5 3.5 3.5 7.5-8');
    s.append(p);
    return s;
  }

  const $ = (id) => document.getElementById(id);

  function choose(id) {
    if (!items.some((i) => i.id === id)) return;
    window.__TAURI__?.core.invoke('plugin:picker|choose_instance', { id });
  }

  function paint() {
    const ul = $('list'), go = $('go');
    ul.replaceChildren();
    if (!visible.some((i) => i.id === selected)) selected = null;
    visible.forEach((i) => {
      const li = document.createElement('li');
      li.id = 'opt-' + i.id;
      li.setAttribute('role', 'option');
      li.dataset.id = i.id;
      li.setAttribute('aria-selected', String(i.id === selected));
      li.tabIndex = i.id === selected || (selected === null && i === visible[0]) ? 0 : -1;
      const tile = document.createElement('span');
      tile.className = 'tile';
      tile.setAttribute('aria-hidden', 'true');
      tile.style.background = hue(i.id);
      tile.textContent = initials(i.name);
      const text = document.createElement('span');
      text.className = 'text';
      const name = document.createElement('span');
      name.className = 'name';
      name.textContent = i.name;
      const host = document.createElement('span');
      host.className = 'host';
      host.textContent = i.host;
      const top = document.createElement('span');
      top.className = 'top';
      top.append(name);
      if (i.id === lastId) {
        const b = document.createElement('span');
        b.className = 'last';
        b.textContent = 'Zuletzt verwendet';
        top.append(b);
      }
      text.append(top, host);
      li.append(tile, text, check());
      ul.append(li);
    });
    $('count').textContent = visible.length === items.length
      ? items.length + (items.length === 1 ? ' Instanz' : ' Instanzen')
      : visible.length + ' von ' + items.length + ' Instanzen';
    $('empty').hidden = visible.length > 0;
    ul.hidden = visible.length === 0;
    const cur = items.find((i) => i.id === selected);
    go.disabled = !cur;
    go.textContent = cur ? 'Weiter mit ' + cur.name : 'Weiter';
  }

  function render(list, last) {
    items = list;
    lastId = last || null;
    visible = filter(items, $('q').value);
    if (selected === null && items.some((i) => i.id === lastId)) selected = lastId;
    paint();
  }

  function select(id, focus) {
    selected = id;
    paint();
    if (focus) $('opt-' + id)?.focus();
    else $('opt-' + id)?.scrollIntoView?.({ block: 'nearest' });
  }

  function onKey(e) {
    const k = e.key, idx = visible.findIndex((i) => i.id === selected);
    const to = { ArrowDown: idx + 1, ArrowUp: idx - 1, Home: 0, End: visible.length - 1 }[k];
    if (to !== undefined && visible.length) {
      e.preventDefault();
      const n = Math.max(0, Math.min(visible.length - 1, to));
      select(visible[n].id, true);
    } else if (k === 'Enter' && selected) {
      e.preventDefault();
      choose(selected);
    } else if (k === 'Escape') {
      $('q').value = '';
      render(items, lastId);
      $('q').focus();
    } else if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && e.target !== $('q')) {
      $('q').focus(); // the typed character lands in the field
    }
  }

  function init() {
    const q = $('q');
    q.addEventListener('input', () => render(items, lastId));
    q.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown' && visible.length) {
        e.preventDefault();
        select(selected || visible[0].id, true);
      } else if (e.key === 'Escape' || e.key === 'Enter') onKey(e);
    });
    $('list').addEventListener('keydown', onKey);
    $('list').addEventListener('click', (e) => {
      const li = e.target.closest('[role=option]');
      if (li) select(li.dataset.id, true);
    });
    $('go').addEventListener('click', () => selected && choose(selected));
    // The app injects its data before this script runs; the JSON element is the standalone fallback.
    const inj = globalThis.__ILION_PICKER__;
    const meta = document.querySelector('meta[name="last-instance"]');
    if (inj) render(inj.instances, inj.last);
    else render(JSON.parse($('instances').textContent), meta && meta.content);
  }

  ns.picker = { render, filter, choose };
  if (document.getElementById('instances')) init();
})();
