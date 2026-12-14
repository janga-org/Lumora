#!/bin/bash
# Publish dist/v<version>/ as release v<version> on Gitea and on the GitHub mirror.
# usage: scripts/publish-release.sh <version> <notes.md>
#   The tag must already be pushed to both. Gitea credentials come from
#   `git credential` for gitea.janga.net and are never printed; GitHub uses `gh`.
#   Ask the owner first: this makes the release public.
set -euo pipefail
[ $# -eq 2 ] || { echo "usage: $0 <version> <notes.md>" >&2; exit 2; }
ver=$1 notes=$2
root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/dist/v$ver"
files=("Lumora-$ver-macOS-arm64.zip")
for a in amd64 arm64 riscv64; do files+=("lumora_${ver}_ubuntu24.04_$a.deb"); done
for a in x86_64 aarch64 riscv64; do files+=("lumora-$ver-linux-$a.tar.gz"); done
files+=(SHA256SUMS.txt)
for f in "${files[@]}"; do [ -f "$out/$f" ] || { echo "missing $out/$f" >&2; exit 1; }; done
(cd "$out" && shasum -a 256 -c --quiet SHA256SUMS.txt)

gitea() {  # gitea METHOD PATH [curl args...]
  local cred user pass m=$1 p=$2; shift 2
  cred=$(printf 'protocol=https\nhost=gitea.janga.net\n\n' | git credential fill)
  user=$(printf '%s\n' "$cred" | sed -n 's/^username=//p')
  pass=$(printf '%s\n' "$cred" | sed -n 's/^password=//p')
  printf 'user = "%s:%s"\n' "$user" "$pass" | curl -sS --fail-with-body -K - -X "$m" "https://gitea.janga.net/api/v1$p" "$@"
}

body=$(python3 -c 'import json,sys; print(json.dumps({"tag_name": "v"+sys.argv[1], "name": "Lumora "+sys.argv[1], "body": open(sys.argv[2]).read()}))' "$ver" "$notes")
id=$(gitea POST /repos/janga/Lumora/releases -H 'Content-Type: application/json' --data-binary "$body" | python3 -c 'import json,sys; print(json.loads(sys.stdin.read(), strict=False)["id"])')
for f in "${files[@]}"; do
  gitea POST "/repos/janga/Lumora/releases/$id/assets?name=$f" -F "attachment=@$out/$f" >/dev/null
  echo "gitea: $f"
done

gh release create "v$ver" -R janga-org/Lumora --verify-tag --title "Lumora $ver" --notes-file "$notes" "${files[@]/#/$out/}"
