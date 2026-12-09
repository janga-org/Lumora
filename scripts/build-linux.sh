#!/bin/bash
# Cross-build Lumora for Linux (x86_64, aarch64, riscv64; glibc 2.28+) using zig.
# Usage: scripts/build-linux.sh [x86_64|aarch64|riscv64 ...]   (default: all)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
arches=("$@")
[ ${#arches[@]} -eq 0 ] && arches=(x86_64 aarch64 riscv64)
out="$root/dist"
mkdir -p "$out"
for a in "${arches[@]}"; do
  case "$a" in
    riscv64) triple="riscv64gc-unknown-linux-gnu" ;;   # Rust names the RV64GC ABI explicitly
    *) triple="$a-unknown-linux-gnu" ;;
  esac
  upper=$(echo "$triple" | tr 'a-z-' 'A-Z_')
  export ZIG_TARGET="$a-linux-gnu.2.28"
  export "CARGO_TARGET_${upper}_LINKER=$here/zig-cc"
  export "CC_${triple//-/_}=$here/zig-cc"
  cargo build --release --target "$triple" --manifest-path "$root/Cargo.toml"
  target_dir="${CARGO_TARGET_DIR:-$root/target}"
  cp "$target_dir/$triple/release/lumora" "$out/lumora-linux-$a"
  echo "built $out/lumora-linux-$a"
done
