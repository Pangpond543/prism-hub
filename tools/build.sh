#!/usr/bin/env bash
# Build Prism Hub and put the exe where the desktop shortcut points (app/bin). Dev helper — not for the user.
# The page (app/renderer) is embedded in the exe; apps.json + prism.config.json are copied next to it.
set -e
cd "$(dirname "$0")/.."
node tools/brand-sync.js
W=$(cygpath -u "$(ls -d "$LOCALAPPDATA/Microsoft/WinGet/Packages/"*WinLibs*/mingw64/bin | head -1)")
export PATH="$W:$HOME/.cargo/bin:$HOME/.rustup/toolchains/stable-x86_64-pc-windows-gnu/bin:$PATH"
export CARGO_TARGET_DIR="$USERPROFILE/PrismHubBuild/target"      # NEVER under AppData
cargo build --release --manifest-path app/src-tauri/Cargo.toml
[ "$1" = "--nocopy" ] && exit 0
taskkill //F //IM prism-hub.exe 2>/dev/null || true
sleep 1
mkdir -p app/bin
cp "$CARGO_TARGET_DIR/release/prism-hub.exe" app/bin/
[ -f "$CARGO_TARGET_DIR/release/WebView2Loader.dll" ] && cp "$CARGO_TARGET_DIR/release/WebView2Loader.dll" app/bin/ || true
cp app/apps.json app/prism.config.json app/bin/
ls -l app/bin/prism-hub.exe
