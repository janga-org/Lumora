#!/bin/bash
# Build Lumora.app (release) into dist/. Universal when both Apple targets are installed.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
cargo build --release --manifest-path "$root/Cargo.toml"
app="$root/dist/Lumora.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/packaging/macos/Info.plist" "$app/Contents/"
cp "$target_dir/release/lumora" "$app/Contents/MacOS/lumora"
[ -f "$root/packaging/macos/Lumora.icns" ] && cp "$root/packaging/macos/Lumora.icns" "$app/Contents/Resources/"
codesign -s - --force "$app" >/dev/null 2>&1 || true
echo "built $app"
