# Prism Hub — changelog

- 2026-11-27 — **bug hunt (fixes for 1.0.1)** — same pass Rec/Code/VoiceOpen got on 11-20. Found and fixed:
  (1) `settings.json` with a value of the wrong kind (`"manual": []`, `"notified": "x"`) → `s["notified"][k] = …` panicked in the
  update-check thread, `CHECKING` stayed true → no update check ever again until restart. Now `settings::get` keeps the default for
  a wrong-typed key (logged), `merge` never takes a non-object `manual`/`notified`, and `check_all` resets `CHECKING` with a drop guard.
  (2) `usage.json` of the wrong shape (`{"days":{"2026-11-27":5}}`, `[]`) → panic in the 5-s sampler while holding the mutex → mutex
  poisoned → every Statistics call failed. Now validated on load (bad file kept as `usage.broken.json`), day/app entries repaired, locks
  tolerate poisoning. (3) `gh.rs` header temp file was named from the URL length → prism-cam/prism-rec (and size/code) checked side by
  side shared one file → wrong ETag stored (wasted GitHub requests). Now a counter. (4) `jobs.rs`: a panic inside a job left the app
  "busy" for ever with a spinner → `catch_unwind` → reason `crash`; busy-check and register are one step (two quick clicks = one job).
  (5) Disk full: free space checked before a download (≥2× file in downloads, ≥3× + 100 MB at the target) and curl exit 23 → reason
  `disk` with its own message (was "no internet"). Tested in the sandbox with the test copy: damaged settings → 3 "wrong type" log lines,
  notification written, no panic; damaged usage → repaired file after the first save. Checked: Windows curl/tar handle Thai paths.
  Test kit: `run.sh` now runs a COPY (`PrismHubBuild\testbin`, PRISM_MULTI=1) and stops only that copy — it used to `taskkill /IM
  prism-hub.exe`, closing the user's own Hub.
  Not tested: a real full disk, a crash inside a real job, the Setup.exe path. Release: `bash tools/release/prism-release.sh hub 1.0.1`.

- 2026-11-26 — **v1.0.0 on GitHub** (`Pangpond543/prism-hub`, Setup + Portable from `../tools/release/tauri-release.sh` + the shared `tools/release/installer.nsi`); `app/prism.config.json` repo set (self-update on). `apps.json`: VoiceOpen + LLearn now have repos, Shot's repo cleared until it is published (a 404 showed as an error), guide pages `llearn.html` / `shot.html`. Tested in the sandbox with real GitHub files: install Cam 1.3.0 portable (4 s, shortcuts + record), update a real 1.2.0 copy → 1.3.0, uninstall (folder, shortcuts, record gone). The portable zip starts and reads its own apps.json. Not run: the Setup.exe (its installer closes every prism-hub.exe, incl. the user's).

## 2026-11-25 — 1.0.0 (first version)
- New app: one home for every Prism app — cards, open / switch, update / update all, install from GitHub, repair,
  uninstall, what's new + version history, disk space, usage statistics, health check + fixes, start with Windows,
  settings backup / restore, tray icon + notifications, quick launcher on a global hotkey. Why: the suite has 9 apps
  now; the user asked for a hub with as many features as possible, stable and fast.
- Fixes found while testing: install closed every running copy of an app (now only the copy being replaced —
  LESSONS #10); a Thai name in Windows' program list crashed detection; backups skipped LevelDB *.log files (the
  apps' saved settings); Ctrl+Alt+P was taken on the user's PC → Hub now picks a free key by itself.
