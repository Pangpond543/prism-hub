# Prism Hub — pitfalls

- **Close by path, not by name.** `prism-rec.exe` may be the user's dev copy AND the copy being updated. Use
  `apps::pids_of_copy` (full exe path). A fresh install closes nothing. (LESSONS #10)
- **Thai text in the registry.** Uninstall DisplayNames can be Thai: never slice a `&str` by byte index — use `get(..n)`.
  A panic inside one app's detection thread is caught and the app is shown as "not found" instead of disappearing.
- **LevelDB keeps data in `*.log`.** Backups must not skip `.log` inside Local Storage / IndexedDB (only `prism.log`,
  `*.old.log`, `LOCK`). Restore deletes the old LevelDB folder first — mixing files corrupts it.
- **NSIS uninstallers return at once** (they copy themselves to %TEMP%): wait for the exe to disappear, not for the process.
- **Silent NSIS (/S) skips the Desktop shortcut** in Prism's installers → Hub creates it after a fresh install.
- **GitHub: 60 requests/hour without an account.** Always send the ETag (304 is free) and keep the 10-minute cache.
- **Global hotkeys are shared with every program.** RegisterHotKey fails when another app has the combo (Ctrl+Alt+P,
  Ctrl+Alt+Space and Ctrl+Alt+H were taken on the user's PC). Never default to Ctrl+Shift+Space (code editors use it).
- **RegisterHotKey must run on the thread that owns the window** → `tray::set_hotkey` uses SendMessage to the tray thread.
- **Heredocs in my shell ate `\\`** (became `\`) and a `'` broke one — write files with the Write tool, not `cat <<EOF`.
- **PowerShell `$null` → ""** for P/Invoke strings: FindWindowW needs `[NullString]::Value` (test `shot.ps1`).
- Player + Studio share `prism-media\app`: count that folder once in disk totals.
- My shell runs inside the MSIX container: Hub's settings / log that I read are the virtual copy; the user's first start
  begins with defaults (light glass, hotkey chosen on their PC).
- **Damaged JSON of the right syntax but wrong shape** (`"manual": []`, a day = 5) makes serde_json's `v[k] = …` PANIC (IndexMut on
  a non-object). A panic while a `Mutex` is held poisons it → `lock().unwrap()` panics on every later call. Validate shapes when
  loading, use `lock().unwrap_or_else(|e| e.into_inner())`, and reset "running" flags with a drop guard. (2026-11-27)
- **Temp file names must be unique per call**, not derived from the input: the GitHub checks run side by side and repo names of the
  same length collided.
- **Test runner must not kill the user's Hub**: `run.sh` runs a copy in `PrismHubBuild\testbin` and stops only that path.
- **Reopening the user's Hub from my shell** runs it inside the MSIX container (private AppData) → start it with `explorer.exe <exe>`.
