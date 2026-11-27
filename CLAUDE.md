# Prism Hub — notes for Claude

One home for every Prism app (made 2026-11-24/25). Cards for each app (logo, version on this PC vs GitHub, open / Setup /
Portable / dev copy), open or switch to an app, check / update one / update all, install missing apps from their GitHub
release, repair, uninstall, release notes + full version history, disk space per app (program / AI models / data /
clearable cache), usage statistics (heatmap, minutes per app), health check with fixes, start-with-Windows per app,
settings backup / restore (.zip), tray icon + Windows notifications, and a global-hotkey quick launcher.

Read first: `../CLAUDE.md` (suite rules) and `../docs/LESSONS.md` (#10 is from this app).
More detail: `docs/features.md`, `docs/pitfalls.md`, `docs/changelog.md`, `docs/ideas.md`.

## What the user opens
Desktop `Prism Hub.lnk` → `prism-hub\app\bin\prism-hub.exe` (+ `apps.json`, `prism.config.json`, `WebView2Loader.dll`
next to it). The page is embedded in the exe. Not on GitHub yet (`prism.config.json` repo empty → self-update off).

## Build
`bash tools/build.sh` (Git Bash, from `prism-hub/`): runs `tools/brand-sync.js` (logos.js → `renderer/js/brand.js`),
cargo with WinLibs + GNU Rust, target `%USERPROFILE%\PrismHubBuild\target`, kills the running Hub, copies exe + apps.json
+ prism.config.json into `app\bin`. `--nocopy` = compile only. Strings: `node tools/extract.js` must say "0 without English".

## Adding an app (e.g. a new "Prism ___")
1. Its logo in `tools/brand/logos.js` (Hub shows it after the next build).
2. One entry in `app/apps.json` (fields in `docs/features.md` → "apps.json"). Hub reads the copy next to the exe, so a
   new entry works after `build.sh` copies it (or by editing `app\bin\apps.json` directly).

## Layout (Rust, `app/src-tauri/src`)
- `main.rs` — commands for the page, tray menu, quick-launcher window, background update check (4 s after start, then
  every `checkHours`), notifications, hotkey (falls back to a free key), single instance, white-page recovery, log
  `%LOCALAPPDATA%\com.prism.hub\prism.log` (START line has exe path + mtime).
- `apps.rs` — apps.json, finding each app: manual pick → Desktop-shortcut target → uninstall registry (Setup) → Hub's
  own record (`HKCU\Software\Prism\Hub\Installs`) → Start-menu shortcut → `%LOCALAPPDATA%\Programs\<name>` → dev copy in
  the Prism folder. Version = exe FileVersion. `pids_of_copy` = processes of ONE copy (by full path).
- `gh.rs` — GitHub releases list with ETag cache (`%APPDATA%\com.prism.hub\gh-cache.json`, fresh for 10 min).
- `jobs.rs` — install / update / repair / uninstall with progress + cancel. Never touches a dev copy.
- `startup.rs` — HKCU Run entries (same names/switches as the apps: "Prism Rec" `--bar`, "Prism VoiceOpen" `--tray`).
- `tray.rs` — own Win32 tray icon / menu / balloon + RegisterHotKey on one hidden window thread.
- `usage.rs` (5 s sampling, `usage.json`), `disk.rs`, `backup.rs` (tar.exe zip), `health.rs`, `settings.rs`, `sys.rs`.
- Page: `app/renderer/index.html` + `js/app.js` (main), `quick.html` + `js/quick.js` (launcher), `css/hub.css`, `css/quick.css`,
  shared shell files copied from Prism Code (`core.js`, `i18n.js` — also translates placeholders — `icons.js`, `bg.js`, `md.js`).

## Testing (never on the user's real apps — LESSONS #10)
`%USERPROFILE%\PrismHubBuild\test\run.sh "<acts>" [ENV=…]` copies the built exe to `PrismHubBuild\testbin` and starts THAT copy (`PRISM_MULTI=1`; only it is ever stopped) with `PRISM_HUB_SANDBOX` =
`%USERPROFILE%\PrismHubBuild\sandbox`: installs, shortcuts, Run key, the apps' AppData and Hub's own data all go there,
the uninstall registry is not read, Setup installers are never run (portable only), and "Recycle Bin" deletes inside
the sandbox directly. `shot.sh <name> [window title]` = screenshot of that Hub window only (PrintWindow).
Env: `PRISM_HUB_NODEV=1` (hide dev copies = "nothing installed"), `PRISM_HUB_OFFLINE=1`, `PRISM_HUB_FAKEVER=code=1.9.0`
(pretend a newer release, display only), `PRISM_MULTI=1`.
`PRISM_ACT` (comma list): `en` `th` `dark` `light` `classic` `glass` `themepop` `info` `updfake` `view:<apps|updates|disk|stats|care|settings|keys>`
`insp:<key>` `menu:<key>` `filter:<f>` `search:<text>` `quick` `check` `notes:<key>` `hist:<key>` `job:<install|update|repair>:<key>`
`job:uninstall:<key>[:data]` (no confirm box) `backup:<k1+k2>@<zip>` `restore:<k1+k2>@<zip>` `focus:<n>` `scroll:<px>` `wait:<ms>` `quit`.
Before any job test: check what is running (`Get-Process prism-* | select Path`) — jobs close only the copy they replace.

## Rules specific to this app
- `PKG_NAME` in main.rs = `app/package.json` "name" (`prism-hub`).
- Dev copies (built in the Prism folder) are shown, launched, measured — never updated, repaired or uninstalled.
- Closing an app for a job: only the exact copy being replaced (`pids_of_copy`). A fresh install closes nothing.
- Deletes go to the Recycle Bin; a portable uninstall only removes a folder Hub installed or one named "Prism…".
