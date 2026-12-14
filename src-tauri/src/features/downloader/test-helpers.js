import './selectors.js';
import './detect.js';
import './inject.js';
import './styles.js';
import './manager.js';
import './bar.js';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

export function loadFixture(name) {
  const html = readFileSync(join(import.meta.dirname, 'fixtures', name), 'utf8');
  return new DOMParser().parseFromString(html, 'text/html');
}

export const HOST = Ilion.instance.host;
export const URL = 'https://www.ilias.uni-koeln.de/ilias/goto.php/fold/9002';

/** Loads a fixture and starts the UI on it. */
export function boot(bridge, fixture = 'course.html') {
  const doc = loadFixture(fixture);
  Ilion.downloader.start(doc, bridge, URL);
  return doc;
}

export const J = (refId, state, batch = 0, received = 0, expected = 0) => ({ refId, state, batch, received, expected });
export const P = (jobs, batches = [{ id: 0, folder: 'Seminar' }], o = {}) => {
  const done = jobs.filter((j) => j.state === 'done').length, failed = jobs.filter((j) => j.state === 'failed').length;
  return { total: jobs.length, done, failed, paused: false, received: 0, expected: 0, jobs, batches, ...o };
};
