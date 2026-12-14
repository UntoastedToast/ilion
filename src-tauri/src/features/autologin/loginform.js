// Login-form helpers, shared with the auto-fill script (fill.rs).
(() => {
  const U = ((globalThis.Ilion = globalThis.Ilion || {}).autologin = globalThis.Ilion.autologin || {});

  /** Password field plus the nearest visible text-like field before it. */
  U.loginFields = (form) => {
    const view = form.ownerDocument.defaultView;
    const visible = (el) => {
      const st = view.getComputedStyle(el);
      return !el.hidden && st.display !== 'none' && st.visibility !== 'hidden';
    };
    const inputs = [...form.querySelectorAll('input')];
    // The eye toggle may have turned the password input into a text input.
    const pw = inputs.find((i) => i.type === 'password')
      || inputs.find((i) => /current-password/i.test(i.getAttribute('autocomplete') || '') || /pass(word)?$/i.test(i.name) || /pass(word)?$/i.test(i.id));
    if (!pw) return null;
    const user = inputs.slice(0, inputs.indexOf(pw)).filter((i) => (i.type === 'text' || i.type === 'email') && visible(i)).pop();
    return user ? { user, pw } : null;
  };

  /** Null if a field is missing or the password is empty. */
  U.readLoginForm = (form) => {
    const f = U.loginFields(form);
    return f && f.pw.value ? { user: f.user.value, password: f.pw.value } : null;
  };

  U.hasLogoutLink = (doc) => [...doc.querySelectorAll('a[href]')].some((a) => /logout/i.test(a.getAttribute('href')));
})();
