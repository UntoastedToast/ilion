const P = 'https://www.ilias.uni-koeln.de/ilias/';
test.each([
  [`${P}goto.php/file/111/download`, 111],
  ['ilias.php?baseClass=ilrepositorygui&cmdClass=ilobjfilegui&cmd=infoScreen&ref_id=222', 222],
  ['ilias.php?ref_id=223&cmdClass=ilObjFileGUI&cmd=sendfile', 223],
  ['goto.php?target=file_333_download&client_id=uk', 333],
  [`${P}goto_uk_file_334_download.html`, 334],
  ['ilias.php?baseClass=ilrepositorygui&cmd=sendfile&ref_id=224', 224],
  ['goto.php/fold/9003', null],
  ['ilias.php?baseClass=ilrepositorygui&ref_id=9001', null],
  ['https://example.org/goto.php/file/5', null],
  ['ilias.php?cmdClass=ilObjFileGUI&cmd=sendfile&ref_id=12abc', null],
  ['ilias.php?cmdClass=ilObjFileGUI&cmd=sendfile&ref_id=12_', null],
  ['goto.php/file/12abc', null],
  ['goto.php/file/0', null],
  ['goto.php/file/99999999999999999999', null],
  ['goto.php?target=file_0', null],
  [`${P}goto.php?x=goto.php/file/5`, null],
  ['ilias.php?cmdClass=ilObjCourseGUI&cmd=sendfile&ref_id=5', null],
])('refIdFromHref(%s) = %s', (href, id) => expect(Ilion.refIdFromHref(href)).toBe(id));


test('isLoginFlow and isLoginPage', () => {
  const f = (pathname, search = '') => Ilion.isLoginFlow({ pathname, search });
  expect(f('/ilias/login.php')).toBe(true);
  expect(f('/ilias/ilias.php', '?baseClass=ilStartUpGUI&cmd=post')).toBe(true);
  expect(f('/ilias/ilias.php', '?cmd=x&baseClass=ilstartupgui')).toBe(true);
  expect(f('/ilias/ilias.php', '?baseClass=ilDashboardGUI')).toBe(false);
  expect(f('/ilias/goto.php')).toBe(false);
  expect(Ilion.isLoginPage({ pathname: '/ilias/login.php' })).toBe(true);
  expect(Ilion.isLoginPage({ pathname: '/ilias/ilias.php' })).toBe(false);
});

describe('invoke', () => {
  afterEach(() => { delete globalThis.__TAURI__; });
  test('forwards command and args', async () => {
    const inv = vi.fn().mockResolvedValue(7);
    globalThis.__TAURI__ = { core: { invoke: inv } };
    await expect(Ilion.invoke('plugin:x|y', { a: 1 })).resolves.toBe(7);
    expect(inv).toHaveBeenCalledWith('plugin:x|y', { a: 1 });
  });
  test('never throws synchronously', async () => {
    let p;
    expect(() => { p = Ilion.invoke('c'); }).not.toThrow(); // __TAURI__ missing
    await expect(p).rejects.toBeInstanceOf(Error);
    globalThis.__TAURI__ = { core: { invoke: () => { throw new Error('x'); } } };
    await expect(Ilion.invoke('c')).rejects.toThrow('x');
  });
});
