#!/usr/bin/env bash
# パッチが「未適用（forward可）」か「適用済み（reverse可）」かを判定
set -uo pipefail
cd "$(dirname "$0")"
HOME_DIR="${HOME:-/home/${USER}}"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
ok=0; applied=0; fail=0
for p in *.patch; do
  target=$(grep -m1 '^+++ b/' "$p" | sed 's|^+++ b/||')
  [ -n "$target" ] || { echo "SKIP(no target): $p"; continue; }
  mkdir -p "$tmp/$(dirname "$target")"
  cp "$HOME_DIR/$target" "$tmp/$target"
  if patch -p1 --dry-run -d "$tmp" < "$p" >/dev/null 2>&1; then
    echo "READY     $p"; ok=$((ok+1))
  elif patch -R -p1 --dry-run -d "$tmp" < "$p" >/dev/null 2>&1; then
    echo "APPLIED   $p"; applied=$((applied+1))
  else
    echo "CONFLICT  $p"; fail=$((fail+1))
  fi
done
echo "result: ready=$ok applied=$applied conflict=$fail"
[ "$fail" -eq 0 ]
