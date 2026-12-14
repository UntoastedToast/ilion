import { readFileSync } from 'node:fs';

const init = new Function('location', 'window', 'document', 'Ilion',
  readFileSync(import.meta.dirname + '/loading.js', 'utf8'));

function setup() {
  const api = { ...Ilion };
  const win = new EventTarget();
  win.top = win;
  win.matchMedia = () => ({ matches: true });
  const doc = document.implementation.createHTMLDocument();
  const url = new URL('https://' + api.instance.host + '/ilias/dashboard');
  doc.head.innerHTML = '<base href="' + url.href + '">';
  init(url, win, doc, api);
  return { api, win, doc, bar: () => doc.querySelector('[role=progressbar]') };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test('even a fast page load stays visible briefly after finishing', () => {
  const { api, bar } = setup();
  api.loading.stop();
  vi.advanceTimersByTime(150);
  expect(bar().style.transform).toBe('scaleX(1)');
  vi.advanceTimersByTime(210);
  expect(bar()).toBeNull();
});

test('a new navigation survives the previous fade and clears before caching', () => {
  const { api, win, doc, bar } = setup();
  api.loading.stop();
  api.loading.start();
  expect(doc.querySelectorAll('[role=progressbar]')).toHaveLength(1);
  vi.advanceTimersByTime(500);
  expect(bar()).toBeTruthy();
  win.dispatchEvent(new Event('pagehide'));
  expect(bar()).toBeNull();
  api.loading.start();
  vi.advanceTimersByTime(30000);
  expect(bar()).toBeNull();
});

test('course click starts immediately and an in-place content update finishes it', async () => {
  const { api, doc, bar } = setup();
  api.loading.stop();
  vi.advanceTimersByTime(400);
  doc.body.innerHTML = '<main><a href="goto.php/crs/9001"><span>Analysis</span></a></main>';
  doc.addEventListener('click', e => e.preventDefault());
  const title = doc.querySelector('span');
  for (const href of ['#top', 'https://example.org/', 'goto.php/file/111/download']) {
    title.parentElement.href = href;
    title.click();
    expect(bar()).toBeNull();
  }
  title.parentElement.href = 'goto.php/crs/9001';
  title.click();
  vi.advanceTimersByTime(500);
  expect(bar()).toBeTruthy();
  doc.querySelector('main').innerHTML = '<h1>Analysis</h1>';
  await Promise.resolve();
  vi.advanceTimersByTime(400);
  expect(bar()).toBeNull();
});
