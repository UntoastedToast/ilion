import { readFileSync } from 'node:fs';

const init = new Function('location', 'window', 'document', 'Ilion', 'ILION_LOGO_SVG',
  readFileSync(import.meta.dirname + '/login-screen.js', 'utf8'));

function setup(pathname = '/ilias/login.php') {
  const api = { instance: Ilion.instance, loading: { start: vi.fn(), stop: vi.fn() } };
  const doc = document.implementation.createHTMLDocument();
  const win = new EventTarget();
  win.top = win;
  init({ host: api.instance.host, pathname }, win, doc, api, readFileSync(import.meta.dirname + '/../../../../assets/logo.svg', 'utf8'));
  return { api, doc, win };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test('manual login is available immediately when the worker declines auto-login', () => {
  const { doc, api } = setup();
  expect(doc.body.inert).toBe(true);
  expect(doc.querySelector('[role=status]').textContent).toBe('Anmeldung läuft …');
  expect(doc.querySelector('[role=status] img').alt).toBe('ILIAS');
  api.autologin.reveal();
  expect(doc.body.inert).toBe(false);
  expect(doc.querySelector('[role=status]')).toBeNull();
  expect(api.loading.stop).toHaveBeenCalledOnce();
});

test('timeout releases the form and prevents a late fill', () => {
  const { doc, api } = setup();
  vi.advanceTimersByTime(5000);
  expect(doc.body.inert).toBe(false);
  expect(api.autologin.reveal).toBeNull();
});

test('intermediate pages stay visible and history restores a usable form', () => {
  expect(setup('/ilias/ilias.php').api.loading.start).not.toHaveBeenCalled();
  const { doc, win } = setup();
  win.dispatchEvent(new Event('pagehide'));
  expect(doc.body.inert).toBe(false);
});
