import './loginform.js';

const form = (html) => {
  document.body.innerHTML = `<form name="login_form">${html}</form>`;
  return document.querySelector('form');
};
const read = (html) => Ilion.autologin.readLoginForm(form(html));

test('reads user and password, ignoring buttons and field names', () => {
  expect(read(`<input name="input_3" value="testuser"><input type="password" name="x" value="dummy-pw">
    <button type="button">Auge</button><button type="submit">Anmelden</button><button type="submit">Anmelden</button>`))
    .toEqual({ user: 'testuser', password: 'dummy-pw' });
});
test('takes the nearest visible text field before the password', () => {
  expect(read(`<input type="text" value="far"><input type="hidden" value="h"><input type="text" value="gone" style="display:none">
    <input type="text" value="near"><input type="password" value=" dummy "><input type="text" value="after">`))
    .toEqual({ user: 'near', password: ' dummy ' });
});
test('null when a field is missing or the password is empty', () => {
  expect(read('<input type="password" value="dummy-pw">')).toBeNull();
  expect(read('<input type="text" value="testuser">')).toBeNull();
  expect(read('<input type="text" value="testuser"><input type="password" value="">')).toBeNull();
  expect(read('<input type="text" style="display:none" value="u"><input type="password" value="dummy-pw">')).toBeNull();
  expect(read('<input type="password" value="dummy-pw"><input type="text" value="testuser">')).toBeNull();
});
test('finds a toggled password input (type=text) by autocomplete, name or id', () => {
  const user = '<input type="text" value="testuser">';
  expect(read(`${user}<input type="text" autocomplete="current-password" value="dummy-pw">`)).toEqual({ user: 'testuser', password: 'dummy-pw' });
  expect(read(`${user}<input type="text" name="x_password" value="dummy-pw">`)).toEqual({ user: 'testuser', password: 'dummy-pw' });
  expect(read(`${user}<input type="text" id="pass" value="dummy-pw">`)).toEqual({ user: 'testuser', password: 'dummy-pw' });
  expect(read(`${user}<input type="text" name="other" value="dummy-pw">`)).toBeNull();
});
test('a real password field wins; email counts as user field', () => {
  expect(read('<input type="email" value="a@b.de"><input type="text" name="password" value="x"><input type="password" value="dummy-pw">'))
    .toEqual({ user: 'x', password: 'dummy-pw' });
  expect(read('<input type="email" value="a@b.de"><input type="password" value="dummy-pw">')).toEqual({ user: 'a@b.de', password: 'dummy-pw' });
});
test('loginFields returns the elements the fill script uses', () => {
  const f = Ilion.autologin.loginFields(form('<input value="u"><input type="password">'));
  expect(f.user.value).toBe('u');
  expect(f.pw.type).toBe('password');
  expect(Ilion.autologin.loginFields(form('<input value="u">'))).toBeNull();
});
test('hasLogoutLink', () => {
  const has = (html) => { document.body.innerHTML = html; return Ilion.autologin.hasLogoutLink(document); };
  expect(has('<a href="x?cmd=logout">a</a>')).toBe(true);
  expect(has('<a href="x?cmd=LogOut">a</a>')).toBe(true);
  expect(has('<a href="/ilias/login.php">Logout</a>')).toBe(false);
  expect(has('<a>logout</a>')).toBe(false);
});
