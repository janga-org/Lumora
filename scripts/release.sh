#!/bin/bash
# Build every release file of Lumora <version> into dist/v<version>/ (macOS).
# usage: scripts/release.sh <version>
#   Needs the tag v<version> (checked out or not) and the tools of
#   scripts/build-macos.sh and scripts/build-linux.sh. Publishes nothing:
#   see scripts/publish-release.sh.
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: $0 <version>" >&2; exit 2; }
ver=$1
root="$(cd "$(dirname "$0")/.." && pwd)"
git -C "$root" rev-parse -q --verify "refs/tags/v$ver" >/dev/null || { echo "no tag v$ver" >&2; exit 1; }
[ "$(git -C "$root" rev-parse HEAD)" = "$(git -C "$root" rev-parse "v$ver^{commit}")" ] || { echo "HEAD is not v$ver" >&2; exit 1; }
grep -q "^version = \"$ver\"" "$root/Cargo.toml" || { echo "Cargo.toml is not version $ver" >&2; exit 1; }

"$root/scripts/build-macos.sh"
"$root/scripts/build-linux.sh"
python3 "$root/scripts/package-linux.py" "$ver"
out="$root/dist/v$ver"
rm -f "$out/Lumora-$ver-macOS-arm64.zip"
(cd "$root/dist" && ditto -c -k --keepParent Lumora.app "v$ver/Lumora-$ver-macOS-arm64.zip")
cd "$out"
shasum -a 256 "Lumora-$ver-macOS-arm64.zip" lumora_"$ver"_ubuntu24.04_*.deb lumora-"$ver"-linux-*.tar.gz > SHA256SUMS.txt
cat SHA256SUMS.txt
