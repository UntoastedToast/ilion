# Downloader

Tick the files you want in a course, choose a folder, and download them all at once.

- Checkboxes appear next to files, with a bar at the top for select all, the count and the download button.
- A folder dialog of your operating system asks where to save, once per click. Cancel downloads nothing.
- Existing files are never overwritten; a new one becomes `Name (1).pdf`.
- A download manager lists the files with their progress, and "Ordner öffnen" opens the folder.
- Up to three files load at the same time, and a single call queues at most 200 files.

The page only sends ILIAS file ids. Download URLs, file names and paths are built in Rust. If the app is killed during a download, an empty file and a `.part` file stay in the target folder; delete them by hand.

File links are detected with selectors that follow [PFERD](https://github.com/Garmelon/PFERD) (`selectors.js`). They are unverified against logged-in pages, so adapt them there if ILIAS changes its markup.

Commands the page may call: `enqueue`, `open_folder` (see `src-tauri/src/acl.rs`). Code: `download.rs`, `queue.rs`, `paths.rs` (Rust); `detect.js`, `inject.js`, `bar.js`, `manager.js`, `styles.js` (page).
