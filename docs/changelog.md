# Prism Hub — changelog

- 2026-11-26 — **v1.0.0 on GitHub** (`Pangpond543/prism-hub`, Setup + Portable from `../tools/release/tauri-release.sh` + the shared `tools/release/installer.nsi`); `app/prism.config.json` repo set (self-update on). `apps.json`: VoiceOpen + LLearn now have repos, Shot's repo cleared until it is published (a 404 showed as an error), guide pages `llearn.html` / `shot.html`. Tested in the sandbox with real GitHub files: install Cam 1.3.0 portable (4 s, shortcuts + record), update a real 1.2.0 copy → 1.3.0, uninstall (folder, shortcuts, record gone). The portable zip starts and reads its own apps.json. Not run: the Setup.exe (its installer closes every prism-hub.exe, incl. the user's).

## 2026-11-25 — 1.0.0 (first version)
- New app: one home for every Prism app — cards, open / switch, update / update all, install from GitHub, repair,
  uninstall, what's new + version history, disk space, usage statistics, health check + fixes, start with Windows,
  settings backup / restore, tray icon + notifications, quick launcher on a global hotkey. Why: the suite has 9 apps
  now; the user asked for a hub with as many features as possible, stable and fast.
- Fixes found while testing: install closed every running copy of an app (now only the copy being replaced —
  LESSONS #10); a Thai name in Windows' program list crashed detection; backups skipped LevelDB *.log files (the
  apps' saved settings); Ctrl+Alt+P was taken on the user's PC → Hub now picks a free key by itself.
