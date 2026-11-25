# Prism Hub — features

## Apps page (1)
- A card per app: logo, name, one-line purpose, version on this PC, kind (Setup / Portable / Dev = built here),
  "Open" dot, "update vX" chip, "latest" tick, "This PC only" when the app is not on GitHub, minutes used today.
- Open (or switch to the open window); Install when missing; Update when GitHub has a newer version; guide; details.
- Filters: all / installed / has update / open / not installed (with counts). Search (Ctrl+F) matches name, Thai/English
  description and keywords. Sort: suite order / name / most used (30 days) / recently opened.
- Right-click / ⌄ menu: open, the app's own actions (e.g. Rec "record — floating bar only", Code "open a .py"), close the
  app, update, repair, open program / data folder, (re)create Desktop shortcut, start with Windows, guide, GitHub,
  what's new, choose the program location by hand, uninstall.
- Details panel: versions, kind, status, start-with-Windows switch, disk use, minutes in the last 7 days, the exe path,
  other copies found, missing-shortcut note, "what's new" notes in the current language.
- Keyboard: arrows move between cards, Enter opens, Space details, U update, Esc closes.

## Updates page (2)
- Every app: up to date / vX → vY / not installed (Install) / built here / not on GitHub / error reason; notes per app.
- Check now (F5), Update all (Ctrl+Shift+U, one installer at a time, asks once to close open copies).
- Version history per app: every release with date, download count, "on your PC" / "latest" / "preview" marks and notes.
- Offline: the saved list is shown and marked.

## Jobs (install / update / repair / uninstall)
- Download from the release with % progress and Cancel; file checked (size = GitHub's size, starts with MZ / PK).
- Setup copies: the app's Setup.exe runs silently (/S). Portable: zip unpacked over the folder (prism.config.json kept;
  files in use are renamed *.old and cleaned next start). Prism Size portable = single exe replaced.
- Fresh install: Setup if the release has one, else Portable into `%LOCALAPPDATA%\Programs\Prism <Name>` + Desktop and
  Start-menu shortcuts + Hub's record.
- Uninstall: the app's own uninstaller, or the portable folder to the Recycle Bin (only a folder Hub made or named
  "Prism…"); shortcuts pointing at it, Hub's record and its startup entry go too; optional: its settings and data.
- Only the copy being replaced is closed (asks first). Dev copies are never touched.

## Disk space page (3)
- Totals: Prism in all, AI models, clearable cache, free space on the drive.
- Per app: stacked bar program / models / data / cache, Clear cache (→ Recycle Bin, app must be closed), open folders.

## Usage page (4)
- Counted every 5 s while Hub runs: minutes an app is the active window with someone at the PC, minutes open, times opened.
- Today, last 7 / 30 / 365 days, most used, streak; a year heatmap; minutes per app; average per weekday. On this PC only.

## PC care page (5)
- Health check: WebView2, Vulkan, free space, hotkey, and per app: program files complete, required files, Desktop
  shortcut missing / broken / pointing elsewhere, several copies, broken startup entry, settings folder writable.
  Fix buttons (create shortcut, fix startup, repair, download WebView2…) + "Fix all" for the safe ones.
- Start with Windows: a switch per installed app and for Prism Hub itself (starts quietly in the tray).
- Backup: pick apps → one .zip (their settings + WebView Local Storage / IndexedDB + Hub's settings and usage).
  Restore: shows what is inside, pick apps, closes them if needed, saves the current settings first
  (`%APPDATA%\com.prism.hub\backups`).

## Settings (6) and shortcuts (F1)
- ✕ hides to the tray (default on), quick-launcher hotkey (Ctrl+Alt+P; if another program has it, Hub takes the next
  free one: Ctrl+Alt+Space, Ctrl+Alt+H, Alt+Shift+P — until the user picks one), Hub starts with Windows,
  notifications, check every 1–24 h, count usage, show dev copies, clear statistics, website, log file, automatic backups.

## Tray + notifications
- Icon next to the clock: click = open Hub; right-click = every installed app (● open), "N updates — see", quick
  launcher, check now, quit. Tooltip says how many updates. The first ✕ shows a one-time hint.
- Background check 4 s after start and every N hours; a Windows notification once per new version (click → Updates).

## Quick launcher (hotkey / Ctrl+K / title-bar button)
- Floating glass box on the screen with the mouse. Empty = open apps first, then most used; typing searches apps,
  their actions, guides, folders, updates and Hub pages (Thai + English keywords). ↑↓ / Tab, Enter, Ctrl+1–9, Esc.
  Closes when you click elsewhere.

## apps.json (one entry per app)
`key` (matches logos.js), `name`, `repo` ("" = not on GitHub), `th` / `en` purpose, `exe` (file name), `dev` (path of the
dev copy inside the Prism folder), `tauri` (identifier → AppData folders) or `electron` (userData name) or `data` (folders
with %APPDATA% / %LOCALAPPDATA%), `portable` (zip | exe), `guide` (page on the Prism website), `requires` (files next to
the exe), `models` (folders next to the exe), `needs` (webview2, vulkan), `startup` {name, args}, `actions`
[{id, th, en, args | pick: media|py}], `kw` (search words).

## Shell (same as every Prism app)
Title bar with logo + "by 543", TH/EN, appearance menu (light/dark · glass/classic), About with update check, update
nudge, window buttons. Thai + English everywhere.
