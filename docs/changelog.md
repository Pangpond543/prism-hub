# Prism Hub — changelog

## 2026-11-25 — 1.0.0 (first version)
- New app: one home for every Prism app — cards, open / switch, update / update all, install from GitHub, repair,
  uninstall, what's new + version history, disk space, usage statistics, health check + fixes, start with Windows,
  settings backup / restore, tray icon + notifications, quick launcher on a global hotkey. Why: the suite has 9 apps
  now; the user asked for a hub with as many features as possible, stable and fast.
- Fixes found while testing: install closed every running copy of an app (now only the copy being replaced —
  LESSONS #10); a Thai name in Windows' program list crashed detection; backups skipped LevelDB *.log files (the
  apps' saved settings); Ctrl+Alt+P was taken on the user's PC → Hub now picks a free key by itself.
