import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const { host: HOST } = Ilion.instance;
const src = readFileSync(join(import.meta.dirname, 'downloader.js'), 'utf8');
/** Runs the adapter source against fake globals. */
const run = (loc, win, doc, U) => new Function('location', 'window', 'document', 'Ilion', src)(loc, win, doc, U);

function boot({ host = HOST, top = true, readyState = 'complete' } = {}) {
  const invoke = vi.fn().mockResolvedValue(null);
  const listeners = [];
  const win = {};
  win.top = top ? win : {};
  const document = { readyState, addEventListener: (t, f, o) => listeners.push([t, f, o]) };
  const start = vi.fn();
  run({ host, href: `https://${host}/x` }, win, document, { instance: { host: HOST }, invoke, downloader: { start } });
  return { start, invoke, listeners };
}

test('starts at once when the document is already loaded', () => {
  const { start, invoke } = boot();
  expect(start).toHaveBeenCalledTimes(1);
  const bridge = start.mock.calls[0][1];
  bridge.enqueue([1, 2], 'K');
  expect(invoke).toHaveBeenCalledWith('plugin:downloader|enqueue', { refIds: [1, 2], course: 'K' });
  bridge.openFolder(3);
  expect(invoke).toHaveBeenCalledWith('plugin:downloader|open_folder', { batch: 3 });
});
test('waits for DOMContentLoaded while loading', () => {
  const { start, listeners } = boot({ readyState: 'loading' });
  expect(start).not.toHaveBeenCalled();
  expect(listeners[0][0]).toBe('DOMContentLoaded');
  listeners[0][1]();
  expect(start).toHaveBeenCalledTimes(1);
});
test('does nothing in a subframe or on another host', () => {
  expect(boot({ top: false }).start).not.toHaveBeenCalled();
  expect(boot({ host: 'example.org' }).start).not.toHaveBeenCalled();
  expect(boot({ host: 'example.org', readyState: 'loading' }).listeners).toEqual([]);
});
