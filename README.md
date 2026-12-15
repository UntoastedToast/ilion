<!-- markdownlint-disable MD033 -->
<p align="center">
  <img src="assets/logo.svg" width="112" height="112" alt="Ilion logo">
</p>

<h1 align="center">Ilion</h1>

<p align="center">
  <strong>A desktop app for ILIAS, with extra features.</strong><br>
  For Windows, macOS and Linux.
</p>

<p align="center">
  <a href="https://github.com/UntoastedToast/ilion/releases"><img src="https://img.shields.io/github/v/release/UntoastedToast/ilion?include_prereleases&sort=semver" alt="Latest version"></a>
  <a href="https://tauri.app"><img src="https://img.shields.io/badge/built%20with-Tauri-FFC131?logo=tauri&logoColor=white" alt="Built with Tauri"></a>
</p>

<p align="center">
  <a href="#download">Download</a> |
  <a href="#features">Features</a> |
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

---

Ilion is an unofficial hobby project. It is not affiliated with the ILIAS project or any university. "ILIAS" is a trademark of its owners.

Ilion opens the normal ILIAS site in its own window and adds extra features I was missing in the browser.

It's built with [Tauri](https://tauri.app). Each ILIAS instance is one small file in [`instances/`](instances/), and you pick yours when the app starts for the first time. Pull requests for more universities and for new features are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Features

| Feature | What it does |
| --- | --- |
| [Auto-login](src-tauri/src/features/autologin/README.md) | Remembers your login in the OS keyring and signs you in again |
| [Downloader](src-tauri/src/features/downloader/README.md) | Select several files in a course and download them to a folder |
| [Loading bar](src-tauri/src/features/loading/README.md) | Shows a progress bar while ILIAS loads a page |

Every feature is a small module with its own README.

## Supported universities

| University | Instance file |
| --- | --- |
| University of Cologne (Universität zu Köln) | [`uni-koeln.json`](instances/uni-koeln.json) |
| FH Aachen | [`fh-aachen.json`](instances/fh-aachen.json) |

Is your university missing? Adding one takes a single small file, see [CONTRIBUTING.md](CONTRIBUTING.md#adding-an-ilias-instance).

## Download

Grab the latest build for your system from the [Releases page](https://github.com/UntoastedToast/ilion/releases):

| System | File |
| --- | --- |
| Windows | `.msi` or `.exe` installer |
| macOS | `.dmg` (Apple Silicon) |
| Linux | `.AppImage`, or `.deb` / `.rpm` |

The builds aren't signed, so your system warns you on the first start. On Windows, click "More info" and then "Run anyway". On macOS, right-click the app and choose "Open". On Linux, make the AppImage executable (`chmod +x`) and run it. Auto-login on Linux needs a Secret Service such as gnome-keyring or KWallet.

## Building from source

You need Rust, Node 24 or newer and, on Linux, the [Tauri prerequisites](https://tauri.app/start/prerequisites/) plus `libdbus-1-dev` and `libsecret-1-dev`.

```bash
npm ci && npm run dev
```

Tests: `npm test` and `cargo test --manifest-path src-tauri/Cargo.toml`.

## Good to know

- If the window stays blank on Linux, try starting with `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- The ILIAS page can only call a short, fixed list of app commands (see `src-tauri/src/acl.rs`). Paths and download URLs are built in Rust, and credentials are never logged or handed to the page.
- The logo is original artwork made for this project.

## LLM assistance

Much of this code, and of the docs, was written with the help of large language models (LLMs). I reviewed the results and wrote tests for them, but mistakes are still possible, so please read the code before you trust it with your login.

## License

Ilion is free software under the [GNU General Public License v3.0](LICENSE). File-link detection follows [PFERD](https://github.com/Garmelon/PFERD), which is MIT-licensed.
