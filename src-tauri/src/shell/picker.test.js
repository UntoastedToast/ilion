import { describe, it, expect, beforeEach, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = join(import.meta.dirname, '../../../ui') + '/';
const LIST = [
  { id: 'uni-koeln', name: 'Universität zu Köln', host: 'www.ilias.uni-koeln.de' },
  { id: 'fh-aachen', name: 'FH Aachen', host: 'www.ili.fh-aachen.de' },
  { id: 'uni-konstanz', name: 'Universität Konstanz', host: 'ilias.uni-konstanz.de' },
];
const src = readFileSync(dir + 'picker.js', 'utf8');

function load(list = LIST, last = 'uni-koeln') {
  const html = readFileSync(dir + 'picker.html', 'utf8')
    .replace(/<script type="application\/json"[\s\S]*?<\/script>/, `<script type="application/json" id="instances">${JSON.stringify(list).replace(/</g, '\\u003c')}</script>`)
    .replace(/name="last-instance" content=""/, `name="last-instance" content="${last}"`)
    .replace(/<script src[^>]*><\/script>/, '');
  document.documentElement.innerHTML = html.replace(/^[\s\S]*?<html[^>]*>/, '').replace(/<\/html>\s*$/, '');
  delete globalThis.Ilion;
  (0, eval)(src);
}
const $ = (s) => document.querySelector(s);
const key = (el, k) => el.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
const ids = () => [...document.querySelectorAll('[role=option]')].map((o) => o.dataset.id);

beforeEach(() => { delete window.__TAURI__; delete globalThis.__ILION_PICKER__; load(); });

describe('picker', () => {
  it('filters accent-insensitively by name and host', () => {
    const f = Ilion.picker.filter;
    expect(f(LIST, 'koln').map((i) => i.id)).toEqual(['uni-koeln']);
    expect(f(LIST, 'KÖLN').map((i) => i.id)).toEqual(['uni-koeln']);
    expect(f(LIST, 'koeln')).toHaveLength(1);
    expect(f(LIST, 'universitat')).toHaveLength(2);
    expect(f(LIST, 'fh-aachen')).toHaveLength(1);
  });

  it('preselects and marks the last used instance', () => {
    expect($('[aria-selected=true]').dataset.id).toBe('uni-koeln');
    expect($('.last').textContent).toBe('Zuletzt verwendet');
    expect($('#go').disabled).toBe(false);
    expect($('#go').textContent).toBe('Weiter mit Universität zu Köln');
  });

  it('keeps the button disabled without selection and enables it on selection', () => {
    load(LIST, 'none');
    expect($('#go').disabled).toBe(true);
    $('[data-id=fh-aachen]').click();
    expect($('#go').disabled).toBe(false);
    expect($('#go').textContent).toBe('Weiter mit FH Aachen');
  });

  it('navigates with arrows, Home and End', () => {
    key($('[data-id=uni-koeln]'), 'ArrowDown');
    expect($('[aria-selected=true]').dataset.id).toBe('fh-aachen');
    key($('[aria-selected=true]'), 'End');
    expect($('[aria-selected=true]').dataset.id).toBe('uni-konstanz');
    key($('[aria-selected=true]'), 'ArrowDown');
    expect($('[aria-selected=true]').dataset.id).toBe('uni-konstanz');
    key($('[aria-selected=true]'), 'Home');
    expect($('[aria-selected=true]').dataset.id).toBe('uni-koeln');
  });

  it('Escape clears the search', () => {
    $('#q').value = 'aachen';
    $('#q').dispatchEvent(new Event('input'));
    expect(ids()).toEqual(['fh-aachen']);
    key($('#q'), 'Escape');
    expect($('#q').value).toBe('');
    expect(ids()).toHaveLength(3);
  });

  it('choose invokes the command with the id only, via Enter and button', () => {
    const invoke = vi.fn();
    window.__TAURI__ = { core: { invoke } };
    key($('[data-id=uni-koeln]'), 'Enter');
    expect(invoke).toHaveBeenCalledWith('plugin:picker|choose_instance', { id: 'uni-koeln' });
    $('#go').click();
    expect(invoke).toHaveBeenCalledTimes(2);
    Ilion.picker.choose('https://evil.example');
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it('shows the count and a monogram tile per instance', () => {
    expect($('#count').textContent).toBe('3 Instanzen');
    $('#q').value = 'aachen';
    $('#q').dispatchEvent(new Event('input'));
    expect($('#count').textContent).toBe('1 von 3 Instanzen');
    expect($('.tile').textContent).toBe('FA');
    const color = $('.tile').style.background;
    $('#q').dispatchEvent(new Event('input'));
    expect($('.tile').style.background).toBe(color);
  });

  it('works standalone without Tauri', () => {
    expect(() => $('#go').click()).not.toThrow();
  });

  it('shows the empty state and disables the button when nothing matches', () => {
    $('#q').value = 'zzz';
    $('#q').dispatchEvent(new Event('input'));
    expect($('#empty').hidden).toBe(false);
    expect($('#empty').textContent).toContain('Keine Instanz gefunden.');
    expect($('#go').disabled).toBe(true);
  });

  it('renders data as text only', () => {
    const evil = { id: 'x', name: '<img src=x onerror=alert(1)>', host: '<b>h</b>' };
    load([evil], 'x');
    expect($('#list img')).toBeNull();
    expect($('#list b')).toBeNull();
    expect($('.name').textContent).toBe(evil.name);
  });

  it('prefers the data injected by the app over the page fallback', () => {
    globalThis.__ILION_PICKER__ = { instances: [LIST[1]], last: 'fh-aachen' };
    load([], '');
    expect(ids()).toEqual(['fh-aachen']);
    expect($('[aria-selected=true]').dataset.id).toBe('fh-aachen');
  });
});
