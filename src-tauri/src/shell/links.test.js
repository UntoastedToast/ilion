import { readFileSync } from 'node:fs';

const init = new Function('location', 'window', 'document', 'Ilion',
  readFileSync(import.meta.dirname + '/links.js', 'utf8'));

function click(html, init2 = {}) {
  const win = {};
  win.top = win;
  const doc = document.implementation.createHTMLDocument();
  const url = new URL('https://' + Ilion.instance.host + '/ilias/ilias.php');
  doc.head.innerHTML = '<base href="' + url.href + '">';
  doc.body.innerHTML = html;
  const location = { host: url.host, assign: vi.fn() };
  init(location, win, doc, Ilion);
  const event = new MouseEvent('click', { bubbles: true, cancelable: true, ...init2 });
  doc.querySelector('a span, a').dispatchEvent(event);
  return { location, event };
}

test('target=_blank http(s) link navigates the same window', () => {
  const { location, event } = click('<a target="_BLANK" href="ilias.php?cmd=calldirectlink"><span>x</span></a>');
  expect(location.assign).toHaveBeenCalledWith(`https://${Ilion.instance.host}/ilias/ilias.php?cmd=calldirectlink`);
  expect(event.defaultPrevented).toBe(true);
});

test.each([
  ['plain link', '<a href="https://example.org/">x</a>', {}],
  ['target=_self', '<a target="_self" href="https://example.org/">x</a>', {}],
  ['ctrl-click', '<a target="_blank" href="https://example.org/">x</a>', { ctrlKey: true }],
  ['middle click', '<a target="_blank" href="https://example.org/">x</a>', { button: 1 }],
  ['download', '<a target="_blank" download href="https://example.org/f">x</a>', {}],
  ['mailto', '<a target="_blank" href="mailto:a@b.de">x</a>', {}],
  ['javascript', '<a target="_blank" href="javascript:void(0)">x</a>', {}],
])('ignores %s', (_, html, init2) => {
  const { location, event } = click(html, init2);
  expect(location.assign).not.toHaveBeenCalled();
  expect(event.defaultPrevented).toBe(false);
});

test('ignores clicks a page handler already prevented', () => {
  const doc = document.implementation.createHTMLDocument();
  doc.body.innerHTML = '<a target="_blank" href="https://example.org/">x</a>';
  const win = {}; win.top = win;
  const location = { host: Ilion.instance.host, assign: vi.fn() };
  init(location, win, doc, Ilion);
  const a = doc.querySelector('a');
  a.addEventListener('click', e => e.preventDefault());
  a.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
  expect(location.assign).not.toHaveBeenCalled();
});

test('svg link with target attribute neither throws nor navigates', () => {
  const doc = document.implementation.createHTMLDocument();
  doc.body.innerHTML = '<svg><a href="https://example.org/" target="_blank"><text>x</text></a></svg>';
  const win = {}; win.top = win;
  const location = { host: Ilion.instance.host, assign: vi.fn() };
  init(location, win, doc, Ilion);
  const event = new MouseEvent('click', { bubbles: true, cancelable: true });
  expect(() => doc.querySelector('text').dispatchEvent(event)).not.toThrow();
  expect(location.assign).not.toHaveBeenCalled();
});
