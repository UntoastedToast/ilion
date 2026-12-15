# Contributing

Thanks for helping out! By contributing you agree that your work is released under the project's GPL-3.0 license. Before a pull request, please run both test suites and click through the app once:

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run dev    # not plain `npx tauri dev`
```

No test drives the real window, so the click-through matters.

## Using LLMs

Help from LLMs is fine for contributions. Please say so in the pull request, and only submit code you have read, understood and tested yourself. You are responsible for it, like for any other code.

## How the code is laid out

- `src-tauri/src/shell/` is the small core: the window, the chosen ILIAS instance, which URLs are allowed.
- `src-tauri/src/features/<name>/` is one feature. Its Rust, JS and tests live together in that folder.

A feature may use the shell, but never another feature. That's what keeps them independent.

## Adding a feature

Say you want a feature called `hello`. The smallest one in the repo is `features/loading`, so copy it and change it.

1. **Rust:** create `src-tauri/src/features/hello/mod.rs`:

   ```rust
   use tauri::{plugin::{Builder, TauriPlugin}, Wry};
   use crate::shell;

   pub fn init() -> TauriPlugin<Wry> {
       Builder::new("hello")
           .js_init_script(shell::js(&[include_str!("hello.js")]))
           .build()
   }
   ```

2. **Register it** in `src-tauri/src/features/mod.rs`: add `pub mod hello;` and `hello::init()` to the list in `plugins()`. That's the only place. The list order is the order the scripts load in.

3. **JS:** create `hello.js` next to it. It runs inside the ILIAS page, so only use `window`, `document`, `location` and `Ilion`, and only run on the right site:

   ```js
   if (location.host === Ilion.instance.host && window.top === window) {
     Ilion.hello = { /* your code */ };
   }
   ```

4. **Tests, README, table:** put `hello.test.js` (or a Rust test) next to your code, write a short `README.md` in your folder, and add a row to the feature table in the main `README.md`.

### Showing a message

Use the built-in notice for short feedback such as "saved" or "didn't work". It is a small banner at the top centre of the page. When the downloads bar is open it appears just below it. It hides itself after about 5 seconds, and it stays while the mouse is over it.

```js
Ilion.notice('Gespeichert', { detail: 'Kurs 123', kind: 'ok' }); // kind: 'ok' | 'warn'
```

From Rust, pass the window and the same three things:

```rust
shell::notice::show(&window, "Text", "detail", shell::notice::Kind::Warn);
```

A few rules:

- Plain text only, no HTML. Pass a host, never a full URL, and nothing personal.
- One message at a time: a new one replaces the old one.
- The text is German, like the rest of the UI.
- It is loaded before all features, so it is always there. Please don't build your own toast.

### If your feature needs a Rust command

The ILIAS page is untrusted, so it can only call commands that are listed by hand:

1. Write the `#[tauri::command]` in your folder and add it to `generate_handler!`.
2. Add its name to your row in `src-tauri/src/acl.rs`. A maintainer reviews changes to that file.
3. Call it from JS with `Ilion.invoke('plugin:hello|my_command', args)`.

Please follow these rules for commands:

- Begin with `main_window_on(...)` and limit every argument (count, length).
- The page sends ids or plain data, never paths or URLs. Build URLs with `shell::ilias`, and get paths from native dialogs only.
- Never log or return secrets, cookies, URLs or server text.
- Don't add plugin permissions for the page.
- Tests use fake data only: no real credentials, no real OS keyring.

## Adding an ILIAS instance

An instance is one JSON file in `instances/`. Copy `instances/uni-koeln.json` to `instances/<id>.json` and fill in:

| Field | What to put there |
| --- | --- |
| `name` | Name shown in the picker |
| `host` | Just the hostname, like `ilias.example.org` (no `https://`, no path) |
| `basePath` | The path in front of `login.php`, like `/ilias/` (or `/`) |
| `clientId` | The `client_id=` value in your ILIAS login address |
| `loginPath`, `startupPath` | Usually `login.php` and `ilias.php` |
| `titleSuffix` | What ILIAS adds to the tab title, like `: ILIAS Example` |

`cargo test` checks every file in `instances/`. In your pull request, please include the address of a sample course page so the file detection can be checked. Please also add a row for it to the list of supported universities in the README. To try your instance, pick it in the app (menu Instanz → Instanz wechseln…) or start with `ILION_INSTANCE=<id> npm run dev`.

## Releasing

1. Bump `version` in `src-tauri/Cargo.toml` (it is the only place) and commit.
2. Run `git tag vX.Y.Z && git push --tags`.
3. Wait for the Release workflow to finish on GitHub.
4. Review the draft release, then publish it.
