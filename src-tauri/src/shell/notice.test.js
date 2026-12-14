beforeEach(() => {
  vi.useFakeTimers();
  document.body.innerHTML = '';
  document.head.innerHTML = '';
});
afterEach(() => vi.useRealTimers());

const box = () => document.querySelector('#ilion-notice > div');

test('renders text and detail into a polite status region', () => {
  Ilion.notice('Hallo', { detail: 'example.org' });
  const r = document.getElementById('ilion-notice');
  expect(r.getAttribute('role')).toBe('status');
  expect(r.getAttribute('aria-live')).toBe('polite');
  expect(box().querySelector('b').textContent).toBe('Hallo');
  expect(box().querySelector('small').textContent).toBe('example.org');
  expect(box().dataset.kind).toBe('ok');
});

test('inserts text as text, not markup, and omits an empty detail', () => {
  Ilion.notice('<img src=x onerror=alert(1)>');
  expect(box().querySelector('img')).toBeNull();
  expect(box().querySelector('small')).toBeNull();
});

test('a new notice replaces the previous one and keeps one region and one style', () => {
  Ilion.notice('eins');
  Ilion.notice('zwei', { kind: 'warn' });
  expect(document.querySelectorAll('#ilion-notice > div')).toHaveLength(1);
  expect(box().textContent).toBe('zwei');
  expect(box().dataset.kind).toBe('warn');
  expect(document.querySelectorAll('#ilion-notice, #ilion-notice-style')).toHaveLength(2);
});

test('hides itself after 5 s but keeps the live region', () => {
  Ilion.notice('x');
  vi.advanceTimersByTime(4999);
  expect(box()).not.toBeNull();
  vi.advanceTimersByTime(1);
  expect(box()).toBeNull();
  expect(document.getElementById('ilion-notice')).not.toBeNull();
});

test('an older timer does not close a newer notice', () => {
  Ilion.notice('a');
  vi.advanceTimersByTime(4000);
  Ilion.notice('b');
  vi.advanceTimersByTime(4000);
  expect(box().textContent).toBe('b');
});

test('hover pauses the timer and leaving restarts it', () => {
  Ilion.notice('x');
  box().dispatchEvent(new MouseEvent('mouseenter'));
  vi.advanceTimersByTime(60000);
  expect(box()).not.toBeNull();
  box().dispatchEvent(new MouseEvent('mouseleave'));
  vi.advanceTimersByTime(5000);
  expect(box()).toBeNull();
});

test('shows a decorative icon per kind', () => {
  Ilion.notice('x');
  const ok = box().querySelector('svg');
  expect(ok.getAttribute('aria-hidden')).toBe('true');
  const okPath = ok.querySelector('path').getAttribute('d');
  Ilion.notice('y', { kind: 'warn' });
  expect(box().querySelector('svg').querySelector('path').getAttribute('d')).not.toBe(okPath);
});

test('never takes focus and the region ignores clicks', () => {
  const b = document.createElement('button');
  document.body.append(b);
  b.focus();
  Ilion.notice('x');
  expect(document.activeElement).toBe(b);
  expect(document.getElementById('ilion-notice-style').textContent)
    .toMatch(/#ilion-notice\{[^}]*pointer-events:none/);
});

test('animates only when reduced motion is not requested', () => {
  Ilion.notice('x');
  const css = document.getElementById('ilion-notice-style').textContent;
  expect(css.replace(/@media \(prefers-reduced-motion:no-preference\)\{.*\}$/s, '')).not.toMatch(/animation|transition/);
  expect(css).toMatch(/@media \(prefers-reduced-motion:no-preference\)\{[^]*animation/);
});

test('sits at the top, or 12 px below the downloads bar', () => {
  Ilion.notice('x');
  const r = document.getElementById('ilion-notice');
  expect(r.style.top).toBe('');
  expect(document.getElementById('ilion-notice-style').textContent).toMatch(/#ilion-notice\{[^}]*top:max\(12px/);
  const bar = Object.assign(document.createElement('div'), { id: 'ilion-bar' });
  bar.getBoundingClientRect = () => ({ bottom: 63 });
  document.body.append(bar);
  Ilion.notice('y');
  expect(r.style.top).toBe('75px');
  bar.remove();
  Ilion.notice('z');
  expect(r.style.top).toBe('');
});

test('slides down from above and sits over the bar layer', () => {
  Ilion.notice('x');
  const css = document.getElementById('ilion-notice-style').textContent;
  expect(css).toMatch(/from\{opacity:0;transform:translateY\(-16px\)\}/);
  expect(css).toMatch(/z-index:100000/);
});
