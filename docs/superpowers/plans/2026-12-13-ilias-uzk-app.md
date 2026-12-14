> HISTORISCH (Stand 2026-12-13): weicht ab — kein Setup-Fenster (E10/Task 7), Login wird aus dem ILIAS-Formular übernommen; Ordnerdialog statt Kursordner; Download-Manager mit Liste. Maßgeblich sind README und Code. App heißt jetzt Ilion.

# ilias-uzk-app Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Eine Desktop-App „ILIAS UzK“ (Linux, macOS, Windows). Sie lädt die echte ILIAS-Seite der Uni Köln in einem eigenen Fenster und ergänzt Datei-Checkboxen, einen Download-Manager und automatisches Re-Login.

**Architecture:** Tauri v2 öffnet `https://www.ilias.uni-koeln.de/ilias/` als externe URL im System-WebView. Ein Initialisierungs-Skript markiert Datei-Zeilen und ruft genau einen Rust-Command `enqueue(ref_ids, course)` auf. Es besteht aus `web/selectors.js` und `web/inject.js` (engine-unabhängig, mit vitest/jsdom getestet) sowie dem Adapter `web/boot-tauri.js`. Rust baut Download-URL und Zielpfad selbst und lädt per reqwest mit den WebView-Cookies, höchstens 3 Dateien parallel. Den Fortschritt meldet Rust per `eval` an die Seite. Zeigt ILIAS das Login-Formular, füllt Rust es mit Zugangsdaten aus dem OS-Schlüsselbund.

**Tech Stack:** Rust stable, Tauri 2 (`tauri`, `tauri-build`, `tauri-plugin-opener`), `reqwest` (rustls, ohne OpenSSL), `tokio` (`fs`, `io-util`), `serde`/`serde_json`, `percent-encoding`, `keyring` 3.x; JavaScript ohne Bundler, `vitest` + `jsdom`; GitHub Actions.

**Spec:** Abschnitt „Spec (Kurzfassung)“ in diesem Dokument, direkt nach dem Header. Ein separates Spec-Dokument gibt es nicht.

## Global Constraints

- Name `ilias-uzk-app` (Cargo-Paket, Binary, npm-Paket); Rust-Crate `ilias_uzk_app`; Tauri-`identifier` `de.uzk.ilias-app`; Fenstertitel `ILIAS UzK`; Repo-Root `<repo>`.
- ILIAS-Host exakt `www.ilias.uni-koeln.de`, nur `https`. Start-URL: `https://www.ilias.uni-koeln.de/ilias/login.php?client_id=uk&cmd=force_login&lang=de`.
- Downloads ausschließlich über `https://www.ilias.uni-koeln.de/ilias/goto.php/file/<ref_id>/download`. `cmd=sendfile`-URLs werden nie gebaut und nie von der Seite übernommen.
- Die ILIAS-Seite darf genau einen Command aufrufen: `enqueue(ref_ids: Vec<u64>, course: String)`. Er gibt nur `Ok(())` oder eine allgemeine deutsche Fehlermeldung zurück, nie Pfade, URLs, Cookies oder Passwörter.
- `MAX_PARALLEL = 3`, höchstens 200 ref_ids pro `enqueue`. Keine Hintergrund-Anfragen, kein Polling.
- Gespeichert wird nur, wenn alles zutrifft: finale URL auf dem ILIAS-Host und nicht `/ilias/login.php`, Status 200, `Content-Disposition` mit `attachment` oder `inline`, `Content-Type` nicht `text/html`.
- Geschrieben wird nur unterhalb von `<Download-Ordner>/<Kurs>/` (`app.path().download_dir()`). Bestehende Dateien werden nie überschrieben.
- Zugangsdaten liegen nur im OS-Schlüsselbund: `keyring` 3.x mit Features `apple-native`, `windows-native`, `sync-secret-service`, `crypto-rust`. Sie erscheinen nie in Dateien, Logs, Tests, Fixtures oder Commits und werden nie an Seiten-JS zurückgegeben. Die Ersteingabe erfolgt nur im App-eigenen Fenster `setup`.
- Auto-Login: höchstens 1 Versuch pro 60 s. Nach einem Fehlversuch folgt kein weiterer, bis neue Zugangsdaten gespeichert sind.
- Cookie-Werte werden nur in den Request-Header geschrieben, nie ausgegeben oder geloggt.
- Fixtures sind synthetisch oder von Maintainer gespeicherte Seiten, bereinigt um `rtoken`, Cookies, Namen und E-Mail-Adressen.
- UI-Texte auf Deutsch; Code, Bezeichner und Dateinamen auf Englisch.
- Privat: `"private": true` (npm), `publish = false` (Cargo), LICENSE-Datei mit Vermerk „privat, inoffiziell“. Nichts wird veröffentlicht.

## Review Focus

1. **Session läuft mitten in der Queue ab.** Keine Login-Seite wird als Datei gespeichert. Die Queue wartet und lädt nach dem Re-Login den Rest. Tests: `rejects_login_page` (Task 3), `needs_login_pauses_and_requeues` (Task 6).
2. **Problematische Datei- und Kursnamen**, z. B. mit `/`, `..`, `:`, Steuerzeichen, Windows-Namen (`CON`, `com1`) oder sehr lang. Sie werden bereinigt, und der Pfad bleibt im Kursordner. Tests: `sanitize_*`, `course_dir_stays_inside` (Task 2).
3. **Doppelte Dateinamen**: zweimal „Folien.pdf“, erneuter Download oder parallele Jobs. Nichts wird überschrieben; die Kopie heißt `Folien (1).pdf`. Tests: `reserve_unique_never_overwrites`, `reserve_unique_parallel_distinct` (Task 2).
4. **Falsches oder geändertes Passwort im Schlüsselbund.** Es gibt genau einen Fehlversuch, danach erscheint der Dialog, ohne Schleife (sonst droht Konto-Sperre). Test: `wrong_password_stops` (Task 7).
5. **Datei-Zeilen per AJAX nachgeladen oder mit Titel-Link auf die Infoseite.** Sie bekommen trotzdem eine Checkbox. Tests: `refIdFromHref` mit Infoseiten-Link (Task 4), `ajax_rows_get_checkbox` (Task 5).

---

## Spec (Kurzfassung)

> **Hinweis:** Privates Projekt, nicht veröffentlichen. Inoffiziell, weder von der Universität zu Köln noch vom ILIAS-Verein (ILIAS open source e-Learning e.V.).

**Produkt:** Desktop-App für die ILIAS-Instanz der Uni Köln (`https://www.ilias.uni-koeln.de/ilias/`, `client_id=uk`, ILIAS 9.25) auf Linux, macOS und Windows. Die App lädt die echte ILIAS-Seite in einem eigenen Fenster (Wrapper, kein Nachbau der Oberfläche) und ergänzt drei Funktionen:
- **F1 Auswahl:** Checkbox an jeder Datei-Zeile, dazu eine Leiste „N Dateien laden“.
- **F2 Download-Manager:** Warteschlange, höchstens 3 parallel, Fortschritt in der Leiste, kein Speichern-Dialog. Ziel ist `<plattformüblicher Download-Ordner>/<Kurs>/`.
- **F3 Auto-Re-Login:** Das Passwort liegt im OS-Schlüsselbund. Die App füllt das Login-Formular selbst, sobald ILIAS es zeigt. Das passiert auch nach jedem App-Start, weil ILIAS nur Session-Cookies setzt. Die Ersteingabe erfolgt nur in einem App-eigenen Fenster.

**Nutzer:** ein einzelner Student. **Prinzipien:** SRP, KISS, DRY, YAGNI.

**Sicherheit:** Auf dem ILIAS-Origin läuft fremdes HTML (Kursinhalte) mit denselben IPC-Rechten wie `inject.js`. Deshalb gibt es genau einen Command, und Rust bestimmt URL und Pfad selbst.

**MVP-Reihenfolge:**
1. Fenster lädt ILIAS.
2. Spike: Download mit Cookies (Entscheidung: Tauri, Fallback oder Electron).
3. `inject.js` mit Fixtures.
4. `enqueue` mit Download-Manager und Fortschritt.
5. Keyring-Re-Login.

**Weggelassen:** Sync und Änderungserkennung, rekursive Ordner, Videos (Opencast), Einstellungs-UI, Tray, Sitzungs-Unterordner, „Alle auswählen“, „Ordner öffnen“, Wiederholen fehlgeschlagener Downloads, Code-Signierung.

**Faktenlage (Stand 2026-12-13)**

Selbst geprüft:
- **Login-Formular:** `form[name=login_form]`, Textfeld `login_form/input_3/input_4`, Passwortfeld `login_form/input_3/input_5`. Action: `ilias.php?baseClass=ilstartupgui&cmd=post&fallbackCmd=doStandardAuthentication&lang=de&client_id=uk`.
- **Download ohne Anmeldung:** `goto.php/file/<id>/download` antwortet mit 302 auf `login.php?target=file_<id>_download&cmd=force_login&lang=de` (`text/html`).
- **Seitentitel und Breadcrumb:** Titelmuster „Inhalt: <Name>: ILIAS Uni Köln“, Breadcrumb `div.breadcrumb span.crumb a` (anonym im Magazin geprüft).
- **`ilFileStaticURLHandler` (release_9):** `download` läuft über eine Capability, ohne Recht folgt `loginFirst()`.
- **Tauri 2.13:**
  - `cookies_for_url` liefert auch HttpOnly- und Secure-Cookies.
  - Unter Windows deadlockt `cookies_for_url` in sync-Commands und Event-Handlern.
  - `initialization_script` läuft nur im Hauptframe, unter Windows auch in iframes.
  - Unter Linux kann Tauri IPC aus iframes nicht vom Fenster unterscheiden.
- **`keyring`:** 3.x hat keine Default-Features; ohne Features landet alles still im Mock-Store. 4.x hat eine andere API.

Nicht geprüft (dafür ist ein Login nötig):
- **Markup der Datei-Zeilen:**
  - PFERD erkennt Dateien an `cmd=sendfile` und an `_file_` im Pfad, Zeilen an `.ilContainerListItemOuter` und `.il-std-item`.
  - Die Muster `goto.php/file/<id>`, `target=file_<id>` und `cmdClass=ilObjFileGUI…ref_id` stammen vom Berater.
  - Alle stehen in `selectors.js` und werden in Task 5 an einer echten Kursseite geprüft.
- **Weitere Punkte:** `cookies_for_url` unter Linux, `attachment` oder `inline` bei echten Dateien, Markup von Sitzungen, Kachelansicht. Außerdem: auf welcher URL ein fehlgeschlagener Login landet (angenommen `ilias.php?baseClass=ilstartupgui…`), wohin „Abmelden“ führt und ob `on_navigation` auch für iframes feuert.
- **PHP-Session-Locking:** ILIAS nutzt einen eigenen DB-Session-Handler. Dass parallele Downloads serialisiert werden, ist daher unwahrscheinlich, aber nicht geprüft.

## Entscheidungen

- **E1 (Maintainer):** Tauri v2 ist die erste Wahl (WebKitGTK, WKWebView, WebView2).
- **E2 (Maintainer):** `web/selectors.js` und `web/inject.js` bleiben engine-unabhängig.
  - Beide sind klassische Skripte ohne `import`/`export`, Code in einer IIFE; sie erweitern nur `globalThis.IliasUzk`.
  - Die Engine-Anbindung steckt nur in `web/boot-tauri.js`, über ein `bridge`-Objekt `{ enqueue }`.
  - Bei einem Wechsel auf Electron (preload + contextBridge) oder auf eine Browser-Erweiterung wird nur dieser Adapter ersetzt.
- **E3 (Maintainer; Kriterium vom Plan): Wechsel auf Electron.**
  - **Zeitpunkt:** Die Regel gilt nach Task 3. Zeitbox: 1 Arbeitstag für Task 1 + 3 auf Maintainers Fedora-Rechner.
  - **Wechsel, wenn eines zutrifft:**
    - (a) ILIAS ist in WebKitGTK auch mit `WEBKIT_DISABLE_DMABUF_RENDERER=1` nicht stabil bedienbar (Absturz, leere Seite, Login scheitert).
    - (b) `window.__TAURI__.core.invoke('enqueue', …)` wird vom ILIAS-Origin trotz Capability abgelehnt.
    - (c) `cookies_for_url` liefert kein `PHPSESSID` für `/ilias/`, **und** der Fallback speichert auch keine korrekte Datei. Fallback heißt: Rust lässt die WebView die Permalink-URL selbst laden und setzt im `on_download`-Handler den Zielpfad, ohne Dialog.
  - **Ausnahmen:**
    - Scheitert nur `cookies_for_url`, aber der Fallback funktioniert: bei Tauri bleiben und den Downloader in einem Folgeplan auf `on_download` umstellen (sequentiell).
    - Scheitert etwas nur auf macOS oder Windows: plattformspezifischer Fallback statt Wechsel.
  - **Beim Wechsel:** `web/` und `tests/` bleiben unverändert. `paths`, `downloader` und `login` werden in einem Folgeplan nach Node portiert.
- **E4 (Plan):** Der Fortschritt geht per `eval("window.IliasUzk && IliasUzk.progress(<json>)")` an die Seite, nicht über Tauri-Events. So braucht der Remote-Origin keine `event`-Permission.
- **E5 (Plan):** Ein zusätzliches Modul `ilias.rs` enthält Host- und URL-Konstanten samt Prüfungen. `main.rs`, `downloader.rs` und `login.rs` teilen sie (DRY).
- **E6 (Plan):** `inject.js` verteilt sich auf zwei Tasks, Erkennung (Task 4) und UI (Task 5). Ein Reviewer kann so die eine Hälfte abnehmen und die andere ablehnen. `paths.rs` kommt vor Spike 2, weil der Spike Zielpfade braucht.
- **E7 (Plan):** Spike 2 lädt eine Datei aus einem eigenen Kurs nach manuellem Login, keine öffentliche. Eine öffentliche Datei braucht keine Cookies und würde `cookies_for_url` nicht prüfen.
- **E8 (Plan):** `inline` wird wie `attachment` akzeptiert, damit PDFs nicht abgelehnt werden, falls ILIAS sie inline ausliefert. Die Login-Seite sendet keines von beiden.
- **E9 (Plan):** Strenger als „1 Versuch pro Minute“: Nach einem fehlgeschlagenen Auto-Login stoppt die App, bis neue Zugangsdaten gespeichert sind.
- **E10 (Plan):** Die Ersteingabe läuft im Fenster `setup` (lokale Datei `ui/setup.html`) mit eigenem Command `save_credentials`. Nur dieses Fenster darf ihn per Capability aufrufen.
- **E11 (Plan):** Der Endname wird atomar reserviert (`create_new`). Geschrieben wird in `<Name>.part`, umbenannt erst nach Erfolg. So überschreiben sich parallele Jobs nicht, und es bleibt kein Login-HTML liegen.
- **E12 (Plan):** `boot-tauri.js` startet nur bei `window.top === window` auf dem ILIAS-Host, weil Windows Init-Skripte auch in iframes einfügt.

## Dateistruktur

```
ilias-uzk-app/
  .gitignore  README.md  LICENSE  package.json  vitest.config.js
  .github/workflows/ci.yml       Test-Matrix Linux/macOS/Windows, Bundles
  web/selectors.js               alle Annahmen über ILIAS-Markup (nur Daten)
  web/inject.js                  Erkennung + Checkboxen, Leiste, Banner, Observer, progress()
  web/boot-tauri.js              Adapter: Host/Frame-Prüfung, bridge → invoke
  ui/setup.html                  App-eigener Dialog für Zugangsdaten
  tests/helpers.js  tests/*.test.js  tests/fixtures/*.html
  src-tauri/Cargo.toml  build.rs  tauri.conf.json  icons/  (Gerüst aus `tauri init`)
  src-tauri/capabilities/ilias.json   Remote: nur allow-enqueue
  src-tauri/capabilities/setup.json   lokal: nur allow-save-credentials
  src-tauri/src/main.rs          Verdrahtung: Fenster, Navigation, Init-Skript, Handler, State
  src-tauri/src/ilias.rs         Host, URLs, Login-Seiten-Erkennung
  src-tauri/src/paths.rs         Namen bereinigen, Kursordner, kollisionsfreie Reservierung
  src-tauri/src/downloader.rs    Antwortprüfung, Einzel-Download, Queue, Fortschritt
  src-tauri/src/login.rs         Schlüsselbund, Auto-Login-Zustand, Formular füllen, setup-Fenster
```

---

### Task 1: Repo, Tauri-Gerüst, Fenster (Spike 1), CI

**Files:**
- Create: `.gitignore`, `README.md`, `LICENSE`, `package.json`, `ui/setup.html` (Platzhalter), `.github/workflows/ci.yml`, `src-tauri/src/ilias.rs`
- Create mit `tauri init`, danach anpassen: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/icons/*`, `src-tauri/src/main.rs`
- Delete (von `tauri init` erzeugt): `src-tauri/src/lib.rs`, `src-tauri/capabilities/default.json`

**Interfaces:**
- Produces in `src-tauri/src/ilias.rs` (`use tauri::Url`):
  - `pub const HOST: &str = "www.ilias.uni-koeln.de";`
  - `pub const START_URL: &str = "https://www.ilias.uni-koeln.de/ilias/login.php?client_id=uk&cmd=force_login&lang=de";`
  - `pub fn is_ilias(url: &Url) -> bool`: Schema `https` und Host exakt `HOST`.
  - `pub fn is_login_page(url: &Url) -> bool`: `is_ilias` und Pfad `/ilias/login.php`.
  - `pub fn is_login_flow(url: &Url) -> bool`: `is_login_page`, oder Pfad `/ilias/ilias.php` mit Query `baseClass` gleich `ilstartupgui` (Groß-/Kleinschreibung egal). Auf dieser Seite landet ein fehlgeschlagener Login.
  - `pub fn download_url(ref_id: u64) -> Url`
- Produces in `main.rs`: das Hauptfenster mit Label `"main"`.

- [ ] **Step 1: Voraussetzungen prüfen**

Fedora: `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel dbus-devel && sudo dnf group install c-development`. Dazu Rust stable über rustup und Node ab Version 20.
Run: `cargo --version && node --version`. Expected: zwei Versionsnummern.

- [ ] **Step 2: Repo anlegen und ersten Commit machen**

Das Verzeichnis existiert bereits und enthält nur diesen Plan.
- `git init -b main` in `<repo>` ausführen.
- `.gitignore` mit den Einträgen `node_modules/`, `src-tauri/target/`, `src-tauri/gen/`, `.DS_Store`.
- `README.md`:
  - ein Absatz: was die App ist, plus der Hinweis-Satz aus der Spec-Kurzfassung (privat, inoffiziell, weder Uni Köln noch ILIAS-Verein);
  - Abschnitte „Starten“ (`npm ci && npx tauri dev`), „Voraussetzungen“ (aus Step 1) und „Spike-Ergebnisse“ (leer).
- `LICENSE` mit dem Text: „Privates, inoffizielles Projekt. Nicht zur Veröffentlichung oder Weitergabe bestimmt. Alle Rechte vorbehalten.“

```bash
git add .gitignore README.md LICENSE docs/ && git commit -m "chore: init repo with plan"
```

- [ ] **Step 3: Tauri-Gerüst anlegen**

`package.json` mit `{"name":"ilias-uzk-app","private":true,"type":"module","scripts":{"tauri":"tauri"}}` anlegen, dann:
```bash
npm install -D @tauri-apps/cli@^2
npx tauri init --ci --app-name ilias-uzk-app --window-title "ILIAS UzK" --frontend-dist ../ui
(cd src-tauri && cargo add tauri-plugin-opener@2)
```
Danach anpassen:
- `tauri.conf.json`:
  - `productName "ILIAS UzK"`, `mainBinaryName "ilias-uzk-app"`, `identifier "de.uzk.ilias-app"`;
  - in `build` nur `frontendDist "../ui"`;
  - `app.withGlobalTauri true`, `app.windows []`: Das Fenster entsteht in `main.rs`, damit dort die Handler hängen.
- `Cargo.toml`: `name = "ilias-uzk-app"`, `publish = false`. Den Abschnitt `[lib]` und die Datei `src/lib.rs` löschen (nur Desktop).
- `capabilities/default.json` löschen.
- `ui/setup.html`: leeres, gültiges HTML-Dokument mit `<title>ILIAS UzK</title>`. Task 7 füllt es.

- [ ] **Step 4: Fehlschlagende Tests in `src-tauri/src/ilias.rs` schreiben** (`mod ilias;` in `main.rs` eintragen)

```rust
#[cfg(test)]
mod tests {
    use super::*;
    fn u(s: &str) -> Url { s.parse().unwrap() }
    const B: &str = "https://www.ilias.uni-koeln.de/ilias/";

    #[test]
    fn ilias_host_only() {
        assert!(is_ilias(&u(&format!("{B}goto.php/crs/1"))));
        assert!(!is_ilias(&u("http://www.ilias.uni-koeln.de/ilias/")));
        assert!(!is_ilias(&u("https://www.ilias.uni-koeln.de.evil.example/")));
        assert!(!is_ilias(&u("https://ilias.uni-koeln.de/ilias/")));
    }

    #[test]
    fn login_pages() {
        assert!(is_login_page(&u(&format!("{B}login.php?target=file_5_download&cmd=force_login&lang=de"))));
        assert!(!is_login_page(&u(&format!("{B}ilias.php?baseClass=ilstartupgui&cmd=post"))));
        assert!(is_login_flow(&u(&format!("{B}ilias.php?baseClass=ilStartUpGUI&cmd=post&fallbackCmd=doStandardAuthentication&client_id=uk"))));
        assert!(!is_login_flow(&u(&format!("{B}ilias.php?baseClass=ilrepositorygui&ref_id=1"))));
    }

    #[test]
    fn download_url_is_permalink() {
        assert_eq!(download_url(42).as_str(), "https://www.ilias.uni-koeln.de/ilias/goto.php/file/42/download");
    }
}
```

- [ ] **Step 5: Tests laufen lassen und Fehlschlag prüfen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml ilias`
Expected: FAIL (Kompilierfehler, Funktionen fehlen).

- [ ] **Step 6: Konstanten und die vier Funktionen in `ilias.rs` implementieren**

- [ ] **Step 7: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml ilias`
Expected: PASS (3 Tests).

- [ ] **Step 8: Fenster in `main.rs` bauen**

- `tauri::Builder::default().plugin(tauri_plugin_opener::init()).setup(…)` verwenden.
- Darin: `WebviewWindowBuilder::new(app, "main", WebviewUrl::External(START_URL.parse()?))`, `.title("ILIAS UzK")`, `.inner_size(1280.0, 900.0)`, dazu `.on_navigation(…)`.
- Regeln für `on_navigation`:
  - `is_ilias(url)` oder Schema `about`/`blob`: `true`.
  - Schema `http`, `https` oder `mailto`: `handle.opener().open_url(url.as_str(), None::<&str>)` aufrufen und `false` zurückgeben.
  - Sonst: `false`.
  - `handle` ist ein vorher geklonter `AppHandle`.

- [ ] **Step 9: Spike 1 von Hand prüfen** (`npx tauri dev`)

Soll:
1. Das Fenster „ILIAS UzK“ zeigt die ILIAS-Anmeldeseite.
2. Ein manueller Login klappt; Dashboard und „Profil und Einstellungen“ laden.
3. Ein externer Link (z. B. das Impressum auf `uni-koeln.de`) öffnet im System-Browser. Die App bleibt auf ILIAS.
4. Die Darstellung bleibt stabil, ohne weißes Fenster oder Absturz.
   - Falls nicht: mit `WEBKIT_DISABLE_DMABUF_RENDERER=1 npx tauri dev` testen.
   - Hilft das, die Variable in `main()` unter `#[cfg(target_os = "linux")]` setzen, sofern sie nicht schon gesetzt ist. Kommentar dazu: WebKitGTK-DMABUF-Fehler (Nvidia).
5. Nur notieren, nicht beheben:
   - was ein Klick auf einen Datei-Titel bewirkt (Download, Dialog oder nichts);
   - wie sich Links mit `target="_blank"` verhalten;
   - ob eine Seite mit eingebettetem externem iframe (z. B. Video oder H5P) normal lädt, ohne dass sich der System-Browser öffnet. Unklar ist, ob `on_navigation` auch für iframes feuert. Falls ja, in `on_navigation` nur Navigationen des Hauptframes umleiten oder ein Folgeticket anlegen;
   - wohin „Abmelden“ führt (`login.php` oder eine andere Seite).

Die Ergebnisse kommen unter „Spike-Ergebnisse“ ins README. Scheitern Punkt 1–4 auch mit der Variable, greift Regel E3 (a): anhalten und Maintainer fragen.

- [ ] **Step 10: CI anlegen** (`.github/workflows/ci.yml`)

```yaml
name: ci
on: [push, pull_request, workflow_dispatch]
jobs:
  test:
    strategy:
      fail-fast: false
      matrix: { os: [ubuntu-24.04, macos-latest, windows-latest] }
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - if: runner.os == 'Linux'
        run: sudo apt-get update && sudo apt-get install -y libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev pkg-config
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
        with: { workspaces: src-tauri }
      - run: cargo test --manifest-path src-tauri/Cargo.toml
```
Die CI läuft nur, wenn Maintainer ein **privates** GitHub-Repo anlegt. macOS-Minuten zählen dort zehnfach. Expected nach dem Push: alle drei Jobs grün.

- [ ] **Step 11: Commit**

```bash
git add package.json package-lock.json src-tauri ui .github README.md
git commit -m "feat: tauri window loads ILIAS, external links open in system browser"
```

---

### Task 2: `paths.rs`: Namen bereinigen, Kursordner, kollisionsfreie Dateien

**Files:**
- Create: `src-tauri/src/paths.rs`
- Modify: `src-tauri/src/main.rs` (`mod paths;`), `src-tauri/Cargo.toml` (dev-dependency `tempfile`)

**Interfaces:**
- Produces:
  - `pub const COURSE_MAX_BYTES: usize = 60;` und `pub const FILE_MAX_BYTES: usize = 140;`. Damit bleibt der Pfad unter Windows-MAX_PATH und unter dem Linux-Namenslimit von 255 Byte.
  - `pub fn sanitize(name: &str, max_bytes: usize) -> String`. Regeln, in dieser Reihenfolge:
    1. `/ \ : * ? " < > |` und jedes `char::is_control` werden zu `_`.
    2. Leerraum und Punkte am Anfang und Ende werden entfernt.
    3. Ist der Name länger als `max_bytes` (UTF-8), wird der Teil vor dem letzten `.` an einer Zeichengrenze gekürzt. Eine Endung bis 10 Byte bleibt erhalten. Danach wird Regel 2 erneut angewandt.
    4. Ist der Teil vor dem ersten `.` (ohne Groß-/Kleinschreibung) einer der Namen `CON PRN AUX NUL COM1–COM9 LPT1–LPT9`, wird `_` vorangestellt.
    5. Bleibt nichts übrig, ist das Ergebnis `_`.
  - `pub fn course_dir(download_dir: &Path, course: &str) -> PathBuf`: `download_dir.join(sanitize(course, COURSE_MAX_BYTES))`. Ist `course.trim()` leer, wird `"ILIAS"` verwendet.
  - `pub fn reserve_unique(dir: &Path, file_name: &str) -> std::io::Result<PathBuf>`:
    - legt `dir` mit `create_dir_all` an;
    - versucht dann nacheinander `name`, `stem (1).ext` … `stem (999).ext` mit `OpenOptions::new().write(true).create_new(true)`;
    - gibt den ersten erfolgreich angelegten (leeren) Pfad zurück, danach einen Fehler.

- [ ] **Step 1: Fehlschlagende Tests schreiben** (in `paths.rs`)

```rust
#[test] fn sanitize_separators_and_reserved_chars() {
    assert_eq!(sanitize("Blatt 1/2: Lösung?.pdf", FILE_MAX_BYTES), "Blatt 1_2_ Lösung_.pdf");
    assert_eq!(sanitize("a\\b*c|d\"e<f>g", FILE_MAX_BYTES), "a_b_c_d_e_f_g");
    assert_eq!(sanitize("a\u{0}b\nc", FILE_MAX_BYTES), "a_b_c");
}
#[test] fn sanitize_dots_and_empty() {
    assert_eq!(sanitize("..", FILE_MAX_BYTES), "_");
    assert_eq!(sanitize("../../etc/passwd", FILE_MAX_BYTES), "_.._etc_passwd");
    assert_eq!(sanitize(" Skript. ", FILE_MAX_BYTES), "Skript");
    assert_eq!(sanitize("", FILE_MAX_BYTES), "_");
}
#[test] fn sanitize_windows_reserved_names() {
    assert_eq!(sanitize("CON.txt", FILE_MAX_BYTES), "_CON.txt");
    assert_eq!(sanitize("com1", FILE_MAX_BYTES), "_com1");
    assert_eq!(sanitize("Console.txt", FILE_MAX_BYTES), "Console.txt");
}
#[test] fn sanitize_long_names_keep_extension() {
    let s = sanitize(&format!("{}.pdf", "ä".repeat(200)), FILE_MAX_BYTES);
    assert!(s.len() <= FILE_MAX_BYTES && s.ends_with(".pdf") && s.starts_with("ää"));
}
#[test] fn course_dir_stays_inside() {
    let dl = Path::new("dl");
    for evil in ["..", "/", "a/../../b", "C:\\x", "\\\\server\\share", "CON"] {
        assert_eq!(course_dir(dl, evil).parent(), Some(dl), "{evil}");
    }
    assert_eq!(course_dir(dl, "Analysis I (WiSe 26/27)"), dl.join("Analysis I (WiSe 26_27)"));
    assert_eq!(course_dir(dl, "  "), dl.join("ILIAS"));
}
#[test] fn reserve_unique_never_overwrites() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("Kurs"); // does not exist yet
    assert_eq!(reserve_unique(&d, "Folien.pdf").unwrap(), d.join("Folien.pdf"));
    std::fs::write(d.join("Folien.pdf"), "alt").unwrap();
    assert_eq!(reserve_unique(&d, "Folien.pdf").unwrap(), d.join("Folien (1).pdf"));
    assert_eq!(reserve_unique(&d, "Folien.pdf").unwrap(), d.join("Folien (2).pdf"));
    assert_eq!(reserve_unique(&d, "README").unwrap(), d.join("README"));
    assert_eq!(reserve_unique(&d, "README").unwrap(), d.join("README (1)"));
    assert_eq!(std::fs::read_to_string(d.join("Folien.pdf")).unwrap(), "alt");
}
#[test] fn reserve_unique_parallel_distinct() {
    let t = tempfile::tempdir().unwrap();
    let handles: Vec<_> = (0..8).map(|_| { let d = t.path().to_path_buf();
        std::thread::spawn(move || reserve_unique(&d, "x.pdf").unwrap()) }).collect();
    let paths: std::collections::HashSet<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(paths.len(), 8);
}
```

- [ ] **Step 2: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml paths`
Expected: FAIL (Funktionen fehlen).

- [ ] **Step 3: `sanitize`, `course_dir` und `reserve_unique` nach den Regeln oben implementieren**

- [ ] **Step 4: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml paths`
Expected: PASS (7 Tests).

- [ ] **Step 5: Commit**

```bash
git add src-tauri && git commit -m "feat: sanitize names and reserve collision-free download paths"
```

---

### Task 3: Spike 2: `enqueue` und Einzel-Download mit WebView-Cookies

**Files:**
- Create: `src-tauri/src/downloader.rs`, `src-tauri/capabilities/ilias.json`
- Modify: `src-tauri/build.rs`, `src-tauri/src/main.rs`, `src-tauri/Cargo.toml`
- Dependencies in `src-tauri`:
  - `cargo add reqwest --no-default-features --features rustls-tls` (Feature-Name je nach Version; Ziel: rustls statt OpenSSL)
  - `cargo add tokio --features fs,io-util`
  - `cargo add percent-encoding serde_json`
  - `cargo add serde --features derive`

**Interfaces:**
- Consumes: `ilias::{download_url, is_ilias, is_login_page}` (Task 1) und `paths::{sanitize, course_dir, reserve_unique, FILE_MAX_BYTES}` (Task 2).
- Produces in `downloader.rs`:
  - `#[derive(Debug, PartialEq)] pub enum Verdict { Save, NeedsLogin, Reject }`
  - `pub fn check_response(status: u16, final_url: &Url, content_type: Option<&str>, disposition: Option<&str>) -> Verdict`. Prüfung in dieser Reihenfolge:
    1. `!is_ilias` ergibt `Reject`.
    2. `is_login_page` ergibt `NeedsLogin`.
    3. `Save` nur bei Status 200, Disposition beginnt (ohne Groß-/Kleinschreibung) mit `attachment` oder `inline` und Content-Type beginnt nicht mit `text/html`.
    4. Sonst `Reject`.
  - `pub fn filename_from_disposition(value: &str) -> Option<String>`: `filename*=UTF-8''…` (percent-dekodiert) hat Vorrang vor `filename="…"` bzw. `filename=…`.
  - `pub fn validate(ref_ids: &[u64], course: &str) -> Result<Vec<u64>, String>`:
    - `Err`, wenn die Liste leer ist, mehr als 200 Einträge hat, eine `0` enthält oder `course` länger als 300 Zeichen ist;
    - sonst die Liste ohne Duplikate, Reihenfolge erhalten.
  - `#[derive(Debug, Clone, Copy, PartialEq)] pub enum Outcome { Saved, NeedsLogin, Failed }`
  - `pub fn cookie_header(app: &AppHandle, url: &Url) -> String`:
    - liefert `name=value; …` aus `cookies_for_url(url)` des Fensters `main`;
    - liefert `""`, wenn ein Fehler auftritt oder das Fenster fehlt;
    - gibt Werte nie aus.
  - `pub async fn download_one(client: &reqwest::Client, cookie_header: &str, ref_id: u64, dir: &Path, on_progress: &(dyn Fn(u64, Option<u64>) + Send + Sync)) -> Outcome`. Ablauf:
    1. GET `download_url(ref_id)` mit Header `Cookie`.
    2. `check_response` auf die finale Antwort anwenden (`resp.url()`, Header per `String::from_utf8_lossy`). `NeedsLogin` wird direkt zurückgegeben, `Reject` als `Failed`. In beiden Fällen entsteht keine Datei.
    3. Name: `sanitize(Dateiname aus der Disposition oder "ilias-<ref_id>", FILE_MAX_BYTES)`.
    4. Pfad mit `reserve_unique` reservieren.
    5. `resp.chunk()` in `<reserviert>.part` schreiben; nach jedem Chunk `on_progress(empfangen, content_length)` aufrufen.
    6. `.part` auf den reservierten Namen umbenennen; Ergebnis `Saved`.
    7. Bei jedem Fehler `.part` und Reservierung löschen; Ergebnis `Failed`.
  - `pub struct Downloads { pub client: reqwest::Client }` mit `Downloads::new()`:
    - `connect_timeout` 15 s, `read_timeout` 60 s (falls die reqwest-Version es anbietet);
    - wird per `app.manage` registriert.
  - `#[tauri::command] pub async fn enqueue(app: AppHandle, ref_ids: Vec<u64>, course: String) -> Result<(), String>`:
    - **Muss `async` sein**, sonst deadlockt `cookies_for_url` unter Windows.
    - In diesem Task: `validate`, dann `course_dir(download_dir)` (Fehler: `"Download-Ordner nicht gefunden"`), dann die Jobs nacheinander mit `download_one`.
    - Task 6 ersetzt den Rumpf; die Signatur bleibt.
    - JS ruft ihn mit `{ refIds, course }` auf.

`src-tauri/capabilities/ilias.json` (exakt):
```json
{
  "$schema": "../gen/schemas/remote-schema.json",
  "identifier": "ilias-remote",
  "windows": ["main"],
  "remote": { "urls": ["https://www.ilias.uni-koeln.de/*"] },
  "permissions": ["allow-enqueue"]
}
```
`src-tauri/build.rs`:
```rust
fn main() {
    tauri_build::try_build(tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(&["enqueue"])))
        .expect("tauri build");
}
```

- [ ] **Step 1: Fehlschlagende Tests schreiben** (in `downloader.rs`)

```rust
fn u(s: &str) -> Url { s.parse().unwrap() }
const SEND: &str = "https://www.ilias.uni-koeln.de/ilias/ilias.php?baseClass=ilrepositorygui&cmd=sendfile&ref_id=5";

#[test] fn rejects_login_page() {
    let login = u("https://www.ilias.uni-koeln.de/ilias/login.php?target=file_5_download&cmd=force_login&lang=de");
    assert_eq!(check_response(200, &login, Some("text/html; charset=UTF-8"), None), Verdict::NeedsLogin);
}
#[test] fn saves_only_real_files() {
    let s = u(SEND);
    assert_eq!(check_response(200, &s, Some("application/pdf"), Some("attachment; filename=\"a.pdf\"")), Verdict::Save);
    assert_eq!(check_response(200, &s, Some("application/pdf"), Some("inline; filename=\"a.pdf\"")), Verdict::Save);
    assert_eq!(check_response(200, &s, Some("text/html"), Some("attachment; filename=\"a.html\"")), Verdict::Reject);
    assert_eq!(check_response(200, &s, Some("application/pdf"), None), Verdict::Reject);
    assert_eq!(check_response(403, &s, Some("application/pdf"), Some("attachment")), Verdict::Reject);
    assert_eq!(check_response(200, &u("https://evil.example/a.pdf"), Some("application/pdf"), Some("attachment")), Verdict::Reject);
}
#[test] fn filename_variants() {
    assert_eq!(filename_from_disposition("attachment; filename=\"Blatt 1.pdf\""), Some("Blatt 1.pdf".into()));
    assert_eq!(filename_from_disposition("attachment; filename*=UTF-8''%C3%9Cbung%201.pdf"), Some("Übung 1.pdf".into()));
    assert_eq!(filename_from_disposition("attachment; filename=\"x.pdf\"; filename*=UTF-8''y.pdf"), Some("y.pdf".into()));
    assert_eq!(filename_from_disposition("attachment"), None);
}
#[test] fn validate_limits() {
    assert!(validate(&[], "K").is_err());
    assert!(validate(&[0], "K").is_err());
    assert!(validate(&(1..=201).collect::<Vec<_>>(), "K").is_err());
    assert!(validate(&[1], &"x".repeat(301)).is_err());
    assert_eq!(validate(&[3, 1, 3], "K").unwrap(), vec![3, 1]);
}
```

- [ ] **Step 2: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml downloader`
Expected: FAIL.

- [ ] **Step 3: Implementieren und verdrahten**

- `check_response`, `filename_from_disposition`, `validate`, `cookie_header`, `download_one`, `Downloads` und `enqueue` wie oben implementieren.
- Capability-Datei und `build.rs` wie oben anlegen.
- In `main.rs`: `.manage(downloader::Downloads::new())` und `.invoke_handler(tauri::generate_handler![downloader::enqueue])`.

- [ ] **Step 4: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS (alle bisherigen Tests).

- [ ] **Step 5: Spike 2 von Hand prüfen** (`npx tauri dev`, manuell einloggen)

1. In einem eigenen Kurs die ref_id eines PDFs ablesen. Sie steht im Link als `goto.php/file/<id>` oder `ref_id=<id>`.
2. Rechtsklick auf die Seite, dann „Element untersuchen“, dann Konsole: `await window.__TAURI__.core.invoke('enqueue', { refIds: [<id>], course: 'Spike' })`.
   - Erwartet: Der Aufruf liefert `null`.
   - `<Download-Ordner>/Spike/<Name>.pdf` existiert und öffnet sich als PDF.
   - Es ist keine `.part`-Datei übrig.
3. Denselben Aufruf wiederholen. Erwartet: `<Name> (1).pdf`; das Original ist unverändert.
4. `await window.__TAURI__.core.invoke('plugin:opener|open_url', { url: 'https://example.org' })`. Erwartet: abgelehnt („not allowed“).
5. In ILIAS „Abmelden“ wählen und den Aufruf aus Schritt 2 auf der Login-Seite wiederholen. Erwartet: keine neue Datei im Ordner.
6. Entscheidung nach Regel E3 treffen und das Ergebnis unter „Spike-Ergebnisse“ im README festhalten. Bei (b) oder (c): anhalten und Maintainer fragen, ob es einen Folgeplan für `on_download` oder Electron gibt.

- [ ] **Step 6: Commit**

```bash
git add src-tauri README.md && git commit -m "feat: enqueue command downloads files with webview cookies"
```

---

### Task 4: Datei-Erkennung (`selectors.js` und Erkennungsteil von `inject.js`)

**Files:**
- Modify: `package.json` (devDependencies `vitest` und `jsdom`; Script `"test": "vitest run"`), `.github/workflows/ci.yml`
- Create: `vitest.config.js` (`test: { environment: 'jsdom', globals: true }`), `web/selectors.js`, `web/inject.js`, `tests/helpers.js`, `tests/fixtures/course.html`, `tests/fixtures/broken.html`, `tests/detect.test.js`, `tests/fixtures.test.js`

**Interfaces** (alles in `globalThis.IliasUzk`; beide Dateien sind klassische Skripte in einer IIFE, siehe E2):
- Produces `IliasUzk.SEL` in `selectors.js`. Die Datei enthält nur Daten. Kopfkommentar: „ungeprüft gegen eingeloggte Seiten; Quellen: Berater, PFERD kit_ilias_html.py; Markup-Änderungen nur hier anpassen“.
  - `fileHref: [/goto\.php\/file\/(\d+)/, /[?&]target=file_(\d+)/, /goto_[^\/?#]*_file_(\d+)/]` (Gruppe 1 ist die ref_id)
  - `fileHint: /cmdclass=ilobjfilegui|cmd=sendfile/i` und `refIdParam: /[?&]ref_id=(\d+)/i`
  - `row: '[id^="item_row_"], .ilContainerListItemOuter, .il-std-item'`
  - `title: '.il-item-title a, a.il_ContainerItemTitle'`
  - `fileIcon: 'img[src*="icon_file"]'`
  - `crumbLinks: 'div.breadcrumb span.crumb a'`
  - `courseHref: /goto\.php\/(?:crs|grp)\/\d+|[?&]target=(?:crs|grp)_\d+/`
  - `pageRefId: /goto\.php\/[a-z]+\/(\d+)|[?&]ref_id=(\d+)/`
  - `titleSuffix: ': ILIAS Uni Köln'`
- Produces in `inject.js`:
  - `IliasUzk.refIdFromHref(href: string) -> number | null`. Ablauf:
    1. `href` relativ zu `https://www.ilias.uni-koeln.de/ilias/` auflösen. Ein anderer Host ergibt `null`.
    2. Dann die Muster aus `fileHref` prüfen.
    3. Sonst `fileHint` zusammen mit `refIdParam`.
  - `IliasUzk.findFileRows(root: ParentNode) -> Array<{ row: Element, refId: number, title: string }>`:
    - für jedes `a[href]` mit refId gilt `row = a.closest(SEL.row)`; Links außerhalb einer Zeile werden ignoriert;
    - je Zeile ein Eintrag, der erste Link gewinnt, Reihenfolge wie im Dokument;
    - `title` ist der getrimmte Text von `SEL.title` in der Zeile, sonst der Linktext.
  - `IliasUzk.courseName(doc: Document, pageUrl: string) -> string`. Fallbacks in dieser Reihenfolge:
    1. das letzte Crumb, dessen href auf `courseHref` passt;
    2. sonst das letzte Crumb;
    3. sonst der `<title>`-Text zwischen dem ersten `": "` und `titleSuffix`;
    4. sonst `ILIAS-<ref_id>` aus `pageUrl` (über `pageRefId`);
    5. sonst `"ILIAS"`.
- `tests/helpers.js`:
  - importiert `../web/selectors.js` und `../web/inject.js` nur wegen ihrer Nebenwirkungen;
  - exportiert `loadFixture(name) -> Document` (über `new DOMParser().parseFromString(...)`).

**Fixture `tests/fixtures/course.html`** (synthetisch, an ILIAS 9 angelehnt):
- `<title>Inhalt: Übungen: ILIAS Uni Köln</title>`
- Breadcrumb: Magazin (`goto.php/root/1`), Analysis I (WiSe 26/27) (`goto.php/crs/9001`), Übungen (`goto.php/fold/9002`)
- Zeilen als `div.ilContainerListItemOuter#item_row_<n>`, jeweils mit `img.ilListItemIcon` und Titel `a.il_ContainerItemTitle`:
  - „Blatt 1“, `icon_file.svg`, Link `goto.php/file/111/download`
  - „Skript“, `icon_file.svg`, Link auf die Infoseite: `ilias.php?baseClass=ilrepositorygui&cmdClass=ilobjfilegui&cmd=infoScreen&ref_id=222`
  - „Folien“, `icon_file.svg`, Link `goto.php?target=file_333_download&client_id=uk`
  - Ordner „Altklausuren“, `icon_fold.svg`, Link `goto.php/fold/9003`
  - Sitzung, `icon_sess.svg`, Link `goto.php/sess/9004`. Darin `div.ilContainerListItemContentCB` mit `div.il-std-item` „Handout“ (`.il-item-title > a` auf `goto.php/file/444/download`).
  - Weblink, `icon_webr.svg`, Link `https://example.org/goto.php/file/999`

**Fixture `tests/fixtures/broken.html`:** eine Zeile `div.ilContainerListItemOuter` mit `img[src$="icon_file.svg"]` und dem Link `href="#"`.

- [ ] **Step 1: Fehlschlagende Tests schreiben**

`tests/detect.test.js`:
```js
const P = 'https://www.ilias.uni-koeln.de/ilias/';
test.each([
  [`${P}goto.php/file/111/download`, 111],
  ['ilias.php?baseClass=ilrepositorygui&cmdClass=ilobjfilegui&cmd=infoScreen&ref_id=222', 222],
  ['ilias.php?ref_id=223&cmdClass=ilObjFileGUI&cmd=sendfile', 223],
  ['goto.php?target=file_333_download&client_id=uk', 333],
  [`${P}goto_uk_file_334_download.html`, 334],
  ['goto.php/fold/9003', null],
  ['ilias.php?baseClass=ilrepositorygui&ref_id=9001', null],
  ['https://example.org/goto.php/file/5', null],
])('refIdFromHref(%s) = %s', (href, id) => expect(IliasUzk.refIdFromHref(href)).toBe(id));

test('findFileRows: Infoseiten-Link und Sitzungsinhalt', () => {
  const rows = IliasUzk.findFileRows(loadFixture('course.html'));
  expect(rows.map(r => r.refId)).toEqual([111, 222, 333, 444]);
  expect(rows[0].title).toBe('Blatt 1');
});
test('courseName: Kurs-Crumb', () =>
  expect(IliasUzk.courseName(loadFixture('course.html'), `${P}goto.php/fold/9002`)).toBe('Analysis I (WiSe 26/27)'));
test('courseName: Titel-Fallback', () => {
  const doc = loadFixture('course.html'); doc.querySelector('.breadcrumb').remove();
  expect(IliasUzk.courseName(doc, `${P}goto.php/fold/9002`)).toBe('Übungen');
});
test('courseName: ref_id-Fallback', () => {
  const doc = loadFixture('course.html'); doc.querySelector('.breadcrumb').remove(); doc.title = 'ILIAS Uni Köln';
  expect(IliasUzk.courseName(doc, `${P}goto.php/fold/9002`)).toBe('ILIAS-9002');
});
```
`tests/fixtures.test.js` ist eine Schutzprüfung gegen Geheimnisse in Fixtures:
```js
for (const f of readdirSync('tests/fixtures')) test(`${f} enthält keine Geheimnisse`, () => {
  const html = readFileSync(`tests/fixtures/${f}`, 'utf8');
  expect(html).not.toMatch(/rtoken=[0-9a-f]{8,}/i);
  expect(html).not.toMatch(/PHPSESSID|ilClientId=/i);
  expect(html).not.toMatch(/[\w.+-]+@[\w-]+\.[a-z]{2,}/i);
});
```

- [ ] **Step 2: Tests laufen lassen**

Run: `npm test`
Expected: FAIL (`IliasUzk` ist undefiniert). Der Fixture-Test läuft bereits grün.

- [ ] **Step 3: `selectors.js` und die drei Funktionen in `inject.js` implementieren**

- [ ] **Step 4: Tests laufen lassen**

Run: `npm test`
Expected: PASS.

- [ ] **Step 5: CI ergänzen**

Im Job `test` vor `cargo test` einfügen: `actions/setup-node@v4` (`node-version: 22`, `cache: npm`), dann `npm ci` und `npm test`.

- [ ] **Step 6: Commit**

```bash
git add package.json package-lock.json vitest.config.js web tests .github
git commit -m "feat: engine-independent file row detection with fixtures"
```

---

### Task 5: Auswahl-UI, Tauri-Adapter, Init-Skript

**Files:**
- Modify: `web/inject.js`, `src-tauri/src/main.rs`
- Create: `web/boot-tauri.js`, `tests/ui.test.js`

**Interfaces:**
- Consumes: `IliasUzk.SEL`, `findFileRows`, `courseName` (Task 4); den Command `enqueue` mit JS-Argumenten `{ refIds, course }` (Task 3).
- Produces in `inject.js`:
  - `IliasUzk.start(doc: Document, bridge: { enqueue(refIds: number[], course: string): Promise<unknown> }, pageUrl: string) -> void`:
    - idempotent über `doc.documentElement.dataset.uzkStarted`;
    - ruft `scan` auf und baut die Leiste;
    - beobachtet `doc.body` mit `MutationObserver` (`childList`, `subtree`) und ruft `scan` entprellt nach 200 ms auf.
  - `IliasUzk.scan(doc: Document) -> number`:
    - gibt die Zahl neu ergänzter Checkboxen zurück;
    - markiert jede Zeile mit `data-uzk="<refId>"`;
    - setzt das Banner, wenn `SEL.fileIcon` vorkommt, aber 0 Zeilen gefunden wurden, und entfernt es, sobald Zeilen da sind.
  - `IliasUzk.progress(p: { total, done, failed, paused, received, expected }, doc: Document = document) -> void`: aktualisiert `#uzk-status`. Rust ruft die Funktion in Task 6 auf.
- DOM-Elemente:
  - Checkbox `input[type=checkbox].uzk-pick[data-ref-id]` als erstes Kind der Zeile, mit `aria-label="Datei auswählen: <title>"`; Klicks propagieren nicht weiter.
  - Leiste `div#uzk-bar[role=region][aria-label="ILIAS UzK Downloads"]`, fest unten rechts. Sie enthält den Button `#uzk-load` und `span#uzk-status[aria-live=polite]`. Der Button ist ausgeblendet, solange nichts ausgewählt ist.
  - Banner `div#uzk-broken[role=alert]`.
- Klick auf `#uzk-load`:
  - ruft `bridge.enqueue(<angehakte refIds in Dokumentreihenfolge>, IliasUzk.courseName(doc, pageUrl))` auf;
  - hakt direkt nach dem Aufruf alle Checkboxen ab, synchron, ohne auf das Promise zu warten;
  - wirft `enqueue` einen Fehler, zeigt der Status `Fehler beim Einreihen`.
- Texte (exakt):
  - Button: `1 Datei laden` bzw. `${n} Dateien laden`.
  - Status, wenn `paused`: `Anmeldung nötig – Downloads warten`.
  - Status während des Ladens: `${done}/${total} geladen`, ergänzt um ` · ${failed} fehlgeschlagen` (nur wenn `failed > 0`) und um ` · ${Math.floor(100*received/expected)} %` (nur wenn `expected > 0`).
  - Status, wenn fertig (`total > 0` und `done + failed === total`): `Fertig: ` vor demselben Text, aber ohne Prozentangabe.
  - Banner: `ILIAS UzK: Datei-Erkennung defekt – Muster in web/selectors.js prüfen`.
- `web/boot-tauri.js`:
  - läuft nur, wenn `location.host === 'www.ilias.uni-koeln.de' && window.top === window`;
  - ruft bei `DOMContentLoaded` `IliasUzk.start(document, { enqueue: (refIds, course) => window.__TAURI__.core.invoke('enqueue', { refIds, course }) }, location.href)` auf.
- Rust: `fn init_script() -> String` in `main.rs`:
  - verbindet `include_str!` von `../../web/selectors.js`, `inject.js` und `boot-tauri.js` mit `"\n;\n"`;
  - das Ergebnis geht an `.initialization_script(…)` des Fensters `main`.

- [ ] **Step 1: Fehlschlagende Tests schreiben** (`tests/ui.test.js`)

Gemeinsamer Aufbau: `vi.useFakeTimers()`, `bridge = { enqueue: vi.fn().mockResolvedValue(null) }`, `URL = 'https://www.ilias.uni-koeln.de/ilias/goto.php/fold/9002'`.
```js
test('eine Checkbox je Datei-Zeile, idempotent', () => {
  const doc = loadFixture('course.html'); IliasUzk.start(doc, bridge, URL); IliasUzk.scan(doc);
  const boxes = [...doc.querySelectorAll('.uzk-pick')];
  expect(boxes.map(b => +b.dataset.refId)).toEqual([111, 222, 333, 444]);
  expect(boxes[0].getAttribute('aria-label')).toBe('Datei auswählen: Blatt 1');
});
test('ajax_rows_get_checkbox', async () => {
  const doc = loadFixture('course.html'); IliasUzk.start(doc, bridge, URL);
  doc.body.insertAdjacentHTML('beforeend',
    '<div class="ilContainerListItemOuter" id="item_row_9"><a href="goto.php/file/555/download">Nachtrag</a></div>');
  await Promise.resolve(); vi.advanceTimersByTime(200);
  expect(doc.querySelector('.uzk-pick[data-ref-id="555"]')).not.toBeNull();
});
test('Leiste reiht Auswahl mit Kursname ein', async () => {
  const doc = loadFixture('course.html'); IliasUzk.start(doc, bridge, URL);
  doc.querySelector('[data-ref-id="111"]').click(); doc.querySelector('[data-ref-id="333"]').click();
  expect(doc.querySelector('#uzk-load').textContent).toBe('2 Dateien laden');
  doc.querySelector('#uzk-load').click();
  expect(bridge.enqueue).toHaveBeenCalledWith([111, 333], 'Analysis I (WiSe 26/27)');
  expect(doc.querySelectorAll('.uzk-pick:checked').length).toBe(0);
});
test('Banner nur bei Datei-Icons ohne Treffer', () => {
  const bad = loadFixture('broken.html'); IliasUzk.start(bad, bridge, URL);
  expect(bad.querySelector('#uzk-broken')).not.toBeNull();
  const ok = loadFixture('course.html'); IliasUzk.start(ok, bridge, URL);
  expect(ok.querySelector('#uzk-broken')).toBeNull();
});
test.each([
  [{ total: 3, done: 1, failed: 0, paused: false, received: 50, expected: 100 }, '1/3 geladen · 50 %'],
  [{ total: 3, done: 1, failed: 0, paused: true, received: 0, expected: 0 }, 'Anmeldung nötig – Downloads warten'],
  [{ total: 2, done: 1, failed: 1, paused: false, received: 0, expected: 0 }, 'Fertig: 1/2 geladen · 1 fehlgeschlagen'],
])('progress(%o)', (p, text) => {
  const doc = loadFixture('course.html'); IliasUzk.start(doc, bridge, URL); IliasUzk.progress(p, doc);
  expect(doc.querySelector('#uzk-status').textContent).toBe(text);
});
```

- [ ] **Step 2: Tests laufen lassen**

Run: `npx vitest run tests/ui.test.js`
Expected: FAIL (`start` ist nicht definiert).

- [ ] **Step 3: `start`, `scan` und `progress` in `inject.js` implementieren, dazu `boot-tauri.js` und `init_script()` in `main.rs`**

- [ ] **Step 4: Tests laufen lassen**

Run: `npm test && cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS.

- [ ] **Step 5: Spike 3 von Hand an einer echten Kursseite prüfen**

1. `npx tauri dev`, einloggen, einen eigenen Kurs mit Dateien öffnen.
2. Erwartet: Jede Datei-Zeile hat eine Checkbox; Ordner, Sitzungen und Links haben keine; es gibt kein Banner.
3. Zwei Dateien anhaken und „2 Dateien laden“ klicken. Erwartet: Beide liegen in `<Download-Ordner>/<Kurs>/`.
4. Fehlen Checkboxen oder erscheint das Banner, geht Maintainer so vor:
   - Kursseite speichern (Strg+S, „nur HTML“);
   - `rtoken`-Werte, Personennamen und E-Mail-Adressen entfernen und die Datei als `tests/fixtures/real-course.html` ablegen;
   - einen Test `findFileRows(real-course).length > 0` ergänzen;
   - **nur** `selectors.js` anpassen, bis der Test grün ist.
5. Einen Ordner in der Kachelansicht öffnen und im README notieren, ob Checkboxen oder das Banner erscheinen.

- [ ] **Step 6: Commit**

```bash
git add web tests src-tauri README.md && git commit -m "feat: inject file checkboxes and download bar into ILIAS"
```

---

### Task 6: Download-Manager mit Warteschlange, 3 parallel, Fortschritt und Pause bei Login

**Files:**
- Modify: `src-tauri/src/downloader.rs`, `src-tauri/src/main.rs`

**Interfaces:**
- Consumes:
  - aus Task 3: `download_one`, `cookie_header`, `validate`, `Outcome`, `Downloads`;
  - aus Task 2: `paths::course_dir`;
  - aus Task 1: `ilias::{START_URL, download_url, is_ilias, is_login_flow, is_login_page}`;
  - aus Task 5: `IliasUzk.progress(p)` in JS.
- Produces in `downloader.rs`:
  - `pub const MAX_PARALLEL: usize = 3;`
  - `#[derive(Debug, Clone, PartialEq)] pub struct Job { pub ref_id: u64, pub dir: PathBuf }`
  - `#[derive(Debug, Clone, Default, PartialEq, Serialize)] pub struct Progress { pub total: usize, pub done: usize, pub failed: usize, pub paused: bool, pub received: u64, pub expected: u64 }`. Die Feldnamen sind identisch mit den JS-Schlüsseln aus Task 5.
  - `#[derive(Default)] pub struct Queue` mit diesen Methoden:
    - `push(&mut self, jobs: Vec<Job>)`: Ist nichts mehr offen oder aktiv, setzt sie zuerst `done` und `failed` zurück.
    - `next_job(&mut self) -> Option<Job>`: `None`, wenn pausiert oder `MAX_PARALLEL` Jobs aktiv sind.
    - `report(&mut self, ref_id: u64, received: u64, expected: Option<u64>)`
    - `finish(&mut self, job: Job, outcome: Outcome) -> bool`:
      - `Saved` erhöht `done` und löscht das Flag `just_resumed`; `Failed` erhöht `failed`;
      - `NeedsLogin` stellt den Job wieder nach vorn und pausiert die Queue;
      - Ausnahme: Ist `just_resumed` gesetzt, gilt Re-Login als wirkungslos (z. B. weil die Cookies nicht lesbar sind). Dann zählen dieser und alle wartenden Jobs als `failed`, die Warteschlange wird geleert und es gibt keine Pause. Das verhindert eine Endlosschleife zur Login-Seite.
      - verringert immer die Zahl aktiver Jobs und vergisst deren Bytes;
      - gibt `true` zurück, wenn genau dieser Aufruf die Pause ausgelöst hat.
    - `resume(&mut self) -> bool`: `true`, wenn die Queue pausiert war; setzt in diesem Fall `just_resumed`.
    - `snapshot(&self) -> Progress`: `total` = done + failed + aktiv + wartend; `received` und `expected` summieren die aktiven Jobs (ein unbekanntes `expected` zählt als 0).
  - `Downloads` erhält zusätzlich `queue: Mutex<Queue>` und `last_push: Mutex<Instant>`.
  - `pub fn pump(app: &AppHandle)`:
    - startet für jeden Job aus `next_job()` eine Task (`tauri::async_runtime::spawn`);
    - Ablauf je Task: `cookie_header(app, &download_url(id))`, dann `download_one` (`on_progress` ruft `report` und `push_progress(app, false)` auf), dann `finish`, dann `push_progress(app, true)`, dann erneut `pump`;
    - die Cookies werden pro Job neu gelesen, damit sie nach einem Re-Login gelten;
    - liefert `finish` `true` und ist `main` gerade nicht auf `is_login_page`, wird `main` auf `START_URL` navigiert.
  - `pub fn push_progress(app: &AppHandle, force: bool)`: Bei `force` oder frühestens 250 ms nach dem letzten Aufruf führt sie `main.eval(format!("window.IliasUzk && IliasUzk.progress({})", serde_json::to_string(&snapshot)?))` aus.
  - `pub fn on_ilias_page_loaded(app: &AppHandle, url: &Url)`: Ist `is_ilias(url) && !is_login_flow(url)` und liefert `queue.resume()` `true`, ruft sie `pump` auf. Danach immer `push_progress(app, true)`, damit die Leiste nach jeder Navigation den Stand zeigt.
- Der Rumpf von `enqueue` wird: `validate`, `course_dir`, `queue.push(jobs)`, `pump`, `Ok(())`.
- In `main.rs` am Fenster `main`: `.on_page_load(|w, p| if p.event() == PageLoadEvent::Finished { downloader::on_ilias_page_loaded(w.app_handle(), p.url()) })`.

- [ ] **Step 1: Fehlschlagende Tests schreiben**

Die Hilfsfunktion `jobs(&[u64]) -> Vec<Job>` setzt `dir` auf `"d"`.
```rust
#[test] fn parallel_limit() {
    let mut q = Queue::default(); q.push(jobs(&[1, 2, 3, 4, 5]));
    let a: Vec<_> = (0..3).map(|_| q.next_job().unwrap()).collect();
    assert_eq!(q.next_job(), None);
    q.finish(a[0].clone(), Outcome::Saved);
    assert_eq!(q.next_job().map(|j| j.ref_id), Some(4));
    assert_eq!(q.snapshot(), Progress { total: 5, done: 1, ..Default::default() });
}
#[test] fn needs_login_pauses_and_requeues() {
    let mut q = Queue::default(); q.push(jobs(&[1, 2]));
    let (j1, j2) = (q.next_job().unwrap(), q.next_job().unwrap());
    assert!(q.finish(j1, Outcome::NeedsLogin));
    assert!(!q.finish(j2, Outcome::NeedsLogin));
    assert!(q.snapshot().paused);
    assert_eq!(q.next_job(), None);
    assert!(q.resume());
    let mut ids = vec![q.next_job().unwrap().ref_id, q.next_job().unwrap().ref_id]; ids.sort();
    assert_eq!(ids, vec![1, 2]);
    assert_eq!((q.snapshot().total, q.snapshot().done), (2, 0));
    assert!(!q.resume());
}
#[test] fn needs_login_after_resume_fails_instead_of_looping() {
    let mut q = Queue::default(); q.push(jobs(&[1, 2, 3, 4]));
    let j = q.next_job().unwrap();
    assert!(q.finish(j, Outcome::NeedsLogin));
    assert!(q.resume());
    let j = q.next_job().unwrap();
    assert!(!q.finish(j, Outcome::NeedsLogin));
    let p = q.snapshot();
    assert!(!p.paused);
    assert_eq!((p.failed, p.done), (4, 0));
    assert_eq!(q.next_job(), None);
}
#[test] fn failed_and_bytes() {
    let mut q = Queue::default(); q.push(jobs(&[1, 2]));
    let (j1, _j2) = (q.next_job().unwrap(), q.next_job().unwrap());
    q.report(1, 50, Some(100)); q.report(2, 10, None);
    assert_eq!((q.snapshot().received, q.snapshot().expected), (60, 100));
    q.finish(j1, Outcome::Failed);
    assert_eq!(q.snapshot(), Progress { total: 2, failed: 1, received: 10, ..Default::default() });
}
#[test] fn new_batch_resets_counters() {
    let mut q = Queue::default(); q.push(jobs(&[1]));
    let j = q.next_job().unwrap(); q.finish(j, Outcome::Saved);
    q.push(jobs(&[2]));
    assert_eq!(q.snapshot(), Progress { total: 1, ..Default::default() });
}
```

- [ ] **Step 2: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml downloader`
Expected: FAIL.

- [ ] **Step 3: Implementieren**

`Queue`, `pump`, `push_progress`, `on_ilias_page_loaded`, den neuen `enqueue`-Rumpf und `on_page_load` wie oben umsetzen.

- [ ] **Step 4: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS.

- [ ] **Step 5: Nur falls Spike 1 gezeigt hat, dass ein normaler Klick auf eine Datei nichts speichert oder einen Dialog öffnet**

- `on_download` am Fenster `main` ergänzen.
- Bei `DownloadEvent::Requested { destination, .. }`:
  - `*destination` auf `reserve_unique(&download_dir, &sanitize(<Dateiname aus destination>, FILE_MAX_BYTES))` setzen;
  - die leere Reservierung sofort löschen, weil WebKit nicht überschreibt;
  - `true` zurückgeben.
- Kommentar dazu: `shortcut: Reservierung ist hier nicht atomar, nur für Einzelklicks; bei Kollisionen auf create_new im Finished-Event umstellen`.

- [ ] **Step 6: Von Hand prüfen**

1. Mindestens 6 Dateien anhaken und laden. Erwartet:
   - Die Leiste zählt hoch (`x/6 geladen · y %`) und endet mit `Fertig: 6/6 geladen`.
   - Alle Dateien liegen in `<Download-Ordner>/<Kurs>/`.
2. Dieselbe Auswahl noch einmal laden. Erwartet: Kopien mit `(1)` im Namen; die Originale sind unverändert.
3. Mindestens 10 Dateien laden und währenddessen in ILIAS „Abmelden“ klicken. Erwartet:
   - Die Leiste zeigt `Anmeldung nötig – Downloads warten`.
   - Nach manuellem Login lädt der Rest.
   - `file <Kursordner>/*` zeigt keine HTML-Datei.

- [ ] **Step 7: Commit**

```bash
git add src-tauri && git commit -m "feat: download queue with parallel limit, progress and login pause"
```

---

### Task 7: Auto-Re-Login mit Schlüsselbund und `setup`-Fenster

**Files:**
- Create: `src-tauri/src/login.rs`, `src-tauri/capabilities/setup.json`
- Modify:
  - `ui/setup.html`
  - `src-tauri/build.rs`: `.commands(&["enqueue", "save_credentials"])`
  - `src-tauri/src/main.rs`
  - `src-tauri/Cargo.toml`: `keyring = { version = "3", features = ["apple-native", "windows-native", "sync-secret-service", "crypto-rust"] }`. Nicht `linux-native` allein verwenden: keyutils überlebt keinen Neustart.

**Interfaces:**
- Consumes: `ilias::{is_login_page, is_login_flow, START_URL}` (Task 1); `downloader::on_ilias_page_loaded` (Task 6). Der `on_page_load`-Handler ruft nach der Login-Logik beide auf.
- Produces in `login.rs`:
  - `#[derive(Serialize, Deserialize)] pub struct Credentials { pub user: String, pub password: String }`. Bewusst **ohne** `Debug` und `Display`, damit das Passwort nie versehentlich geloggt wird.
  - `pub fn load() -> Option<Credentials>` und `pub fn store(c: &Credentials) -> Result<(), String>`:
    - ein einziger Eintrag `keyring::Entry::new("de.uzk.ilias-app", "ilias-login")`, Inhalt `serde_json` von `Credentials`;
    - Fehlertext immer `Schlüsselbund nicht verfügbar`, ohne Inhalt.
  - `#[derive(Debug, PartialEq)] pub enum LoginAction { Fill, AskPassword, Nothing }`
  - `#[derive(Default)] pub struct AutoLogin { last_attempt: Option<Instant>, pending: bool, stopped: bool, asked: bool }`
  - `pub fn on_page_loaded(&mut self, url: &Url, has_credentials: bool, now: Instant) -> LoginAction`. Regeln, in dieser Reihenfolge:
    1. `!is_login_flow(url)`: `pending = false`; Ergebnis `Nothing`.
    2. `pending`, d. h. der letzte Fill landete wieder auf einer Login-Seite: `pending = false`, `stopped = true`; weiter mit Regel 3.
    3. `is_login_page(url) && !stopped && has_credentials` und `last_attempt` fehlt oder liegt mindestens 60 s zurück: `last_attempt = now`, `pending = true`; Ergebnis `Fill`.
    4. `(stopped || !has_credentials) && !asked`: `asked = true`; Ergebnis `AskPassword`.
    5. Sonst `Nothing`.
  - `pub fn reset(&mut self)`: setzt alles auf `Default` zurück. Wird nach dem Speichern neuer Zugangsdaten aufgerufen.
  - `pub fn fill_script(c: &Credentials) -> String` erzeugt JS, das:
    - abbricht, wenn `location.host !== "www.ilias.uni-koeln.de"` oder `location.pathname !== "/ilias/login.php"`;
    - in `form[name=login_form]` das `input[type=password]` sucht und als Benutzerfeld das `input[type=text]` davor im selben Formular nimmt;
    - beide Werte setzt, `input`-Events auslöst und `form.requestSubmit()` aufruft.
    - Die Werte kommen nur über `serde_json::to_string` ins Skript.
  - `#[tauri::command] pub async fn save_credentials(app: AppHandle, user: String, password: String) -> Result<(), String>`:
    - Ist `user.trim()` oder `password` leer: `Err("Benutzername und Passwort angeben")`.
    - Sonst: `store`, dann `AutoLogin::reset`, dann `main` auf `START_URL` navigieren, dann das Fenster `setup` schließen.
  - `pub fn open_setup_window(app: &AppHandle)`:
    - Label `"setup"`, `WebviewUrl::App("setup.html".into())`, Titel `ILIAS UzK – Anmeldung speichern`, Größe 420×320;
    - existiert das Fenster schon, wird es nur fokussiert.
- `ui/setup.html`:
  - Formular mit `<label>` „Benutzername“ (`autocomplete="username"`) und „Passwort“ (`autocomplete="current-password"`), Button „Speichern“;
  - Hinweis „Wird nur im Schlüsselbund des Systems gespeichert.“;
  - Fehlertext in einem Element mit `role="alert"`;
  - beim Absenden `window.__TAURI__.core.invoke('save_credentials', { user, password })`.
- `capabilities/setup.json`: `{"identifier":"setup-local","windows":["setup"],"permissions":["allow-save-credentials"]}`
- `main.rs`:
  - `Mutex<AutoLogin>` per `app.manage` registrieren.
  - Im `on_page_load`-Handler bei `Finished`: den Schlüsselbund nur lesen, wenn `is_login_flow(url)` gilt.
  - `Fill`: `w.eval(&fill_script(&creds))`. `AskPassword`: `open_setup_window`.
  - Danach `downloader::on_ilias_page_loaded`.
  - `save_credentials` zum `generate_handler!` hinzufügen.

- [ ] **Step 1: Fehlschlagende Tests schreiben** (in `login.rs`; nur Testwerte, keine echten Zugangsdaten)

```rust
fn u(p: &str) -> Url { format!("https://www.ilias.uni-koeln.de/ilias/{p}").parse().unwrap() }
fn s(n: u64) -> Duration { Duration::from_secs(n) }
const LOGIN: &str = "login.php?client_id=uk&cmd=force_login&lang=de";
const FAILED: &str = "ilias.php?baseClass=ilstartupgui&cmd=post&fallbackCmd=doStandardAuthentication&client_id=uk";
const DASH: &str = "ilias.php?baseClass=ilDashboardGUI";

#[test] fn fills_at_most_once_per_minute() {
    let (t, mut a) = (Instant::now(), AutoLogin::default());
    assert_eq!(a.on_page_loaded(&u(LOGIN), true, t), LoginAction::Fill);
    assert_eq!(a.on_page_loaded(&u(DASH), true, t + s(2)), LoginAction::Nothing);
    assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(30)), LoginAction::Nothing);
    assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(61)), LoginAction::Fill);
}
#[test] fn wrong_password_stops() {
    let (t, mut a) = (Instant::now(), AutoLogin::default());
    assert_eq!(a.on_page_loaded(&u(LOGIN), true, t), LoginAction::Fill);
    assert_eq!(a.on_page_loaded(&u(FAILED), true, t + s(1)), LoginAction::AskPassword);
    assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(120)), LoginAction::Nothing);
    a.reset();
    assert_eq!(a.on_page_loaded(&u(LOGIN), true, t + s(121)), LoginAction::Fill);
}
#[test] fn asks_once_without_credentials() {
    let (t, mut a) = (Instant::now(), AutoLogin::default());
    assert_eq!(a.on_page_loaded(&u(LOGIN), false, t), LoginAction::AskPassword);
    assert_eq!(a.on_page_loaded(&u(LOGIN), false, t + s(90)), LoginAction::Nothing);
}
#[test] fn ignores_other_hosts() {
    let evil: Url = "https://evil.example/ilias/login.php".parse().unwrap();
    assert_eq!(AutoLogin::default().on_page_loaded(&evil, true, Instant::now()), LoginAction::Nothing);
}
#[test] fn fill_script_escapes_values() {
    let c = Credentials { user: "jdoe".into(), password: "a\"b\\c'</script>".into() };
    let js = fill_script(&c);
    assert!(js.contains(&serde_json::to_string(&c.password).unwrap()));
    assert!(!js.contains("a\"b"));
    assert!(js.contains("login_form") && js.contains("www.ilias.uni-koeln.de") && js.contains("/ilias/login.php"));
}
```

- [ ] **Step 2: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml login`
Expected: FAIL.

- [ ] **Step 3: Implementieren und verdrahten**

`login.rs`, `ui/setup.html`, `capabilities/setup.json`, `build.rs` und `main.rs` wie oben umsetzen.

- [ ] **Step 4: Tests laufen lassen**

Run: `cargo test --manifest-path src-tauri/Cargo.toml && npm test`
Expected: PASS. Die Tests berühren den echten Schlüsselbund nicht, weil CI-Runner keinen Secret Service haben.

- [ ] **Step 5: Von Hand prüfen** (Linux, später auch macOS und Windows)

1. Erster Start:
   - Die Login-Seite erscheint, danach das Fenster „ILIAS UzK – Anmeldung speichern“.
   - Nach dem Speichern meldet sich ILIAS automatisch an.
   - Meldet der Dialog `Schlüsselbund nicht verfügbar`: Secret Service starten (gnome-keyring oder KWallet).
2. App beenden und neu starten. Erwartet: automatisch angemeldet, kein Dialog.
3. In der Konsole der ILIAS-Seite `await window.__TAURI__.core.invoke('save_credentials', { user: 'x', password: 'y' })` ausführen. Erwartet: abgelehnt („not allowed“).
4. Falsches Passwort, nur einmal testen wegen Konto-Sperre:
   - im Dialog absichtlich ein falsches Passwort speichern;
   - erwartet: genau ein Fehlversuch, dann erscheint der Dialog;
   - die Login-Seite zweimal neu laden; erwartet: kein weiterer automatischer Versuch;
   - danach das richtige Passwort speichern.
5. macOS: Unsignierte Builds fragen nach jedem Neubau nach Schlüsselbund-Zugriff („Immer erlauben“). Das ist erwartet.

- [ ] **Step 6: Commit**

```bash
git add src-tauri ui && git commit -m "feat: auto re-login with OS keyring and local setup window"
```

---

### Task 8: Bundles für alle Plattformen und Abnahme

**Files:**
- Modify: `.github/workflows/ci.yml` (Job `bundle`), `README.md` (Abnahme und Plattformhinweise)

**Interfaces:** keine neuen.

- [ ] **Step 1: CI-Job `bundle` ergänzen**

- `needs: test`, nur bei `workflow_dispatch` (spart Minuten).
- Dieselbe OS-Matrix und dieselben Linux-Pakete wie im Job `test`.
- Schritte: `npm ci`, dann `npx tauri build`, dann `actions/upload-artifact@v4` mit `src-tauri/target/release/bundle/**`.
- Windows: `bundle.windows.webviewInstallMode` bleibt auf dem Default `downloadBootstrapper`. Windows 11 hat WebView2 schon; Windows 10 lädt es bei der Installation nach.

- [ ] **Step 2: Workflow von Hand starten**

Run: `gh workflow run ci` (Repo privat).
Expected: drei Artefakte (`.deb`/`.rpm`/AppImage, `.dmg`, `.msi`/`.exe`).

- [ ] **Step 3: Abnahme je Betriebssystem, soweit ein Gerät verfügbar ist**

Ergebnisse unter „Spike-Ergebnisse“ im README festhalten.
- Prüfen:
  - Task 1, Step 9, Punkte 1–3;
  - Task 3, Step 5, Punkt 2;
  - Task 6, Step 6, Punkte 1 und 3. Abweichend von dort erfolgt das Re-Login jetzt automatisch (Task 7), danach lädt der Rest;
  - Task 7, Step 5, Punkte 1 und 2.
- Zusätzlich unter Windows:
  - Ein Kursname mit `:` oder `/` wird zum bereinigten Ordner unter `C:\Users\<Name>\Downloads`.
  - Lange Dateinamen werden ohne Fehler gespeichert.
- Zusätzlich unter macOS: Start per Rechtsklick und „Öffnen“ (unsigniert).
- Scheitert `cookies_for_url` nur hier: Regel E3, Ausnahme für macOS/Windows.

- [ ] **Step 4: Commit**

```bash
git add .github README.md && git commit -m "ci: build bundles for linux, macos and windows"
```

---

## Self-Review

**1. Spec-Abdeckung**

| Anforderung | Task |
|---|---|
| Echte ILIAS-Seite im eigenen Fenster, Fremdlinks im System-Browser | 1 |
| F1: Checkboxen und Leiste „N Dateien laden“ | 4 (Erkennung), 5 (UI) |
| F2: Queue, 3 parallel, Fortschritt, kein Dialog, `<Download>/<Kurs>/` | 2, 3, 6 (Fallback für native Klicks: Task 6, Step 5) |
| F3: Schlüsselbund, Auto-Login, auch nach Neustart, Ersteingabe nur im App-Fenster | 7 |
| Genau ein Remote-Command; Rust baut URL und Pfad; keine Rückgabe von Geheimnissen | 3 (Capability, `validate`), 7 (`setup` getrennt) |
| Login-Seite nie als Datei speichern | 3 (`check_response`), 6 (Pause) |
| Selbsttest-Banner, MutationObserver, Idempotenz | 5 |
| Zielordner-Fallbacks Breadcrumb, Titel, ref_id; Windows-Namen | 4, 2 |
| Linux, macOS, Windows; CI-Matrix; WebView2; Schlüsselbund-Backends | 1, 4 (CI), 7 (Features), 8 |
| Electron-Kriterium | E3, geprüft in Task 1, Step 9 und Task 3, Step 5 |
| Fixtures ohne Geheimnisse | 4 (`fixtures.test.js`) |

**2. Schritte:** Kein „TBD“. Bedingte Schritte (Task 1, Step 9, Punkt 4; Task 6, Step 5; Task 5, Step 5, Punkt 4) nennen ihre Bedingung. Funktionsrümpfe stehen nicht im Plan. Code-Blöcke gibt es nur für Tests und für sicherheitsrelevante Konfiguration (Capability, `build.rs`, CI).

**3. Typ-Konsistenz**
- `enqueue(app, ref_ids: Vec<u64>, course: String)` passt zu JS `{ refIds, course }` (Tauri wandelt camelCase in snake_case).
- `Outcome` (Task 3) wird in `Queue::finish` (Task 6) verwendet.
- Die Feldnamen von `Progress` sind identisch mit den Schlüsseln von `IliasUzk.progress`.
- `is_login_page` und `is_login_flow` (Task 1) werden in Task 6 und 7 genutzt.
- `download_one(client, cookie_header, ref_id, dir, on_progress)` ist ab Task 3 fest.
- `cookie_header(app, url)` wird in Task 3 und 6 gleich aufgerufen.
- In JS heißen die Funktionen `IliasUzk.start(doc, bridge, pageUrl)` und `courseName(doc, pageUrl)`.
- DOM-Präfix ist überall `uzk-`.

**4. Review Focus:** Alle fünf Zeilen haben einen benannten Test in der Task, die den Code besitzt: Task 2, 3, 4, 5, 6 und 7.

**5. Proportion:** Der Plan hat rund 7.400 Wörter, die Vorgabe rund 1.150, also etwa 6:1. Den Großteil machen Test-Assertions, Regeln und Entscheidungen aus, nicht Funktionsrümpfe. Ausgeschriebener Code beschränkt sich auf Tests sowie Capability, `build.rs` und CI, deren exakte Werte sicherheits- oder plattformrelevant sind. Weiter kürzen ginge nur auf Kosten der Tests, deshalb bleibt es dabei.
