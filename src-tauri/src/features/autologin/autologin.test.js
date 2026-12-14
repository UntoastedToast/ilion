import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import './loginform.js';

const { host: HOST, loginPath: LOGIN, startupPath: STARTUP } = Ilion.instance;
const src = readFileSync(join(import.meta.dirname, 'autologin.js'), 'utf8');
/** Runs the script source against fake globals. */
const run = (loc, win, doc, U) => new Function('location', 'window', 'document', 'Ilion', src)(loc, win, doc, U);

describe('login capture', () => {
  const FORM = `<form name="login_form"><input type="text" name="u" value="testuser"><input type="password" name="p" value="dummy-pw">
    <button type="button" id="eye">eye</button><button type="submit" id="a">Anmelden</button><button type="submit" id="b">Anmelden</button></form>`;

  function setup({ host = HOST, top = true, pathname = LOGIN, search = '', html = FORM, invoke } = {}) {
    document.body.innerHTML = html;
    const form = document.querySelector('form');
    const inv = invoke || vi.fn().mockResolvedValue(null);
    const win = {};
    win.top = top ? win : {};
    const handlers = [];
    const doc = { readyState: 'complete', querySelectorAll: (q) => document.querySelectorAll(q), addEventListener: (t, f, o) => t === 'submit' && handlers.push([f, o]) };
    run({ host, pathname, search, href: `https://${host}${pathname}` }, win, doc, { ...globalThis.Ilion, invoke: inv });
    if (form) form.requestSubmit = vi.fn();
    const fire = (submitter, target = form) => {
      const e = { target, submitter, preventDefault: vi.fn() };
      handlers[0]?.[0](e);
      return e;
    };
    return { form, inv, win, handlers, fire };
  }
  const flush = (ms = 0) => new Promise((r) => setTimeout(r, ms));

  test('invokes once, then re-submits with the submitter', async () => {
    const { form, inv, handlers, fire } = setup();
    expect(handlers[0][1]).toBe(true);
    const btn = document.getElementById('b');
    const e = fire(btn);
    expect(e.preventDefault).toHaveBeenCalled();
    expect(inv).toHaveBeenCalledTimes(1);
    expect(inv).toHaveBeenCalledWith('plugin:autologin|remember_login', { user: 'testuser', password: 'dummy-pw' });
    expect(form.requestSubmit).not.toHaveBeenCalled();
    await flush();
    expect(form.requestSubmit).toHaveBeenCalledWith(btn);
  });
  test('a second submit while waiting is blocked, not captured again', async () => {
    const { form, inv, fire } = setup();
    fire(document.getElementById('a'));
    expect(fire(document.getElementById('a')).preventDefault).toHaveBeenCalled();
    await flush();
    expect(inv).toHaveBeenCalledTimes(1);
    expect(form.requestSubmit).toHaveBeenCalledTimes(1);
  });
  test('the re-submitted event passes untouched (no loop)', async () => {
    const { form, inv, fire } = setup();
    let again;
    form.requestSubmit = vi.fn((s) => { again = fire(s); });
    fire(document.getElementById('a'));
    await flush();
    expect(again.preventDefault).not.toHaveBeenCalled();
    expect(inv).toHaveBeenCalledTimes(1);
    // and capture works again afterwards
    fire(document.getElementById('a'));
    expect(inv).toHaveBeenCalledTimes(2);
    await flush();
  });
  test('rejected invoke still submits', async () => {
    const { form, fire } = setup({ invoke: vi.fn().mockRejectedValue('x') });
    fire(document.getElementById('a'));
    await flush();
    expect(form.requestSubmit).toHaveBeenCalledTimes(1);
  });
  test('missing __TAURI__ (real Ilion.invoke) still submits', async () => {
    const { form, fire } = setup({ invoke: globalThis.Ilion.invoke });
    fire(document.getElementById('a'));
    await flush();
    expect(form.requestSubmit).toHaveBeenCalledTimes(1);
  });
  test('timeout still submits', async () => {
    vi.useFakeTimers();
    try {
      const { form, fire } = setup({ invoke: vi.fn(() => new Promise(() => {})) });
      fire(document.getElementById('a'));
      await vi.advanceTimersByTimeAsync(1400);
      expect(form.requestSubmit).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(200);
      expect(form.requestSubmit).toHaveBeenCalledTimes(1);
    } finally { vi.useRealTimers(); }
  });
  test('falls back to form.submit() when requestSubmit throws', async () => {
    const { form, fire } = setup();
    form.requestSubmit = vi.fn(() => { throw new Error('x'); });
    form.submit = vi.fn();
    fire(document.getElementById('a'));
    await flush();
    expect(form.submit).toHaveBeenCalledTimes(1);
  });
  test('does nothing elsewhere or with the auto flag', () => {
    for (const o of [{ host: 'example.org' }, { top: false }, { pathname: STARTUP }]) {
      const { inv, handlers, fire } = setup(o);
      if (handlers.length) expect(fire(null).preventDefault).not.toHaveBeenCalled();
      expect(inv).not.toHaveBeenCalled();
    }
    const { inv, win, fire } = setup();
    win.__ilionAuto = Date.now();
    expect(fire(null).preventDefault).not.toHaveBeenCalled();
    expect(inv).not.toHaveBeenCalled();
    // the flag is single-use: the next manual submit is captured
    expect(fire(null).preventDefault).toHaveBeenCalled();
    const other = setup({ html: FORM.replace('login_form', 'search') });
    expect(other.fire(null).preventDefault).not.toHaveBeenCalled();
    expect(other.inv).not.toHaveBeenCalled();
  });
  test('a form without a usable login is submitted natively', () => {
    const { inv, fire } = setup({ html: FORM.replace('value="dummy-pw"', '') });
    expect(fire(null).preventDefault).not.toHaveBeenCalled();
    expect(inv).not.toHaveBeenCalled();
  });
  test('a stale auto flag does not silence a manual submit', () => {
    const { inv, win, fire } = setup();
    win.__ilionAuto = Date.now() - 60000;
    expect(fire(null).preventDefault).toHaveBeenCalled();
    expect(inv).toHaveBeenCalledTimes(1);
  });
  test('requestSubmit falls back to no submitter, then submit()', async () => {
    const { form, fire } = setup();
    form.requestSubmit = vi.fn((s) => { if (s) throw new Error('x'); });
    fire(document.getElementById('a'));
    await flush();
    expect(form.requestSubmit).toHaveBeenCalledTimes(2);
    expect(form.requestSubmit).toHaveBeenLastCalledWith();
  });
  test('captures a form whose password input was toggled to text', () => {
    const toggled = FORM.replace('type="password" name="p"', 'type="text" name="password"');
    const { inv, fire } = setup({ html: toggled });
    fire(null);
    expect(inv).toHaveBeenCalledWith('plugin:autologin|remember_login', { user: 'testuser', password: 'dummy-pw' });
  });

  describe('plugin:autologin|confirm_login', () => {
    const PAGE = '<a href="ilias.php?baseClass=ilstartupgui&cmd=LogOut">Abmelden</a>';
    const confirms = (inv) => inv.mock.calls.filter((c) => c[0] === 'plugin:autologin|confirm_login').length;
    test('once on an authenticated page with a logout link', () => {
      const { inv } = setup({ pathname: STARTUP, search: '?baseClass=ilDashboardGUI', html: PAGE });
      expect(confirms(inv)).toBe(1);
      expect(inv).toHaveBeenCalledWith('plugin:autologin|confirm_login');
    });
    test('case-insensitive logout link', () => {
      const { inv } = setup({ pathname: STARTUP, search: '?x=1', html: '<a href="/ilias/LOGOUT.php">x</a>' });
      expect(confirms(inv)).toBe(1);
    });
    test('not on a public page without a logout link', () => {
      const { inv } = setup({ pathname: '/ilias/goto.php', html: '<a href="/ilias/login.php">Anmelden</a>' });
      expect(confirms(inv)).toBe(0);
    });
    test('not in the login flow, other host, or subframe', () => {
      expect(confirms(setup({ html: PAGE }).inv)).toBe(0);
      expect(confirms(setup({ pathname: STARTUP, search: '?baseClass=ilStartUpGUI&cmd=post', html: PAGE }).inv)).toBe(0);
      expect(confirms(setup({ host: 'example.org', html: PAGE }).inv)).toBe(0);
      expect(confirms(setup({ top: false, html: PAGE }).inv)).toBe(0);
    });
    test('invoke failure is swallowed', async () => {
      expect(() => setup({ pathname: '/ilias/goto.php', html: PAGE, invoke: vi.fn().mockRejectedValue(new Error('x')) })).not.toThrow();
      await flush();
    });
  });
});
