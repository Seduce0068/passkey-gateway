#!/usr/bin/env bash
# 個人Skillsの単一ソース化。既定は乾燥実行（--apply で実行）。
set -euo pipefail
apply=0; [ "${1:-}" = "--apply" ] && apply=1
src="$HOME/.dsh/skills"; dst="$HOME/.config/opencode/skills"
ts=$(date +%Y%m%d-%H%M%S)

[ -d "$src" ] || { echo "SKIP: $src なし"; exit 0; }
[ -d "$dst" ] || { echo "SKIP: $dst なし"; exit 0; }
echo "正本: $dst"
echo "同期元: $src"
for d in "$src"/*/; do
  name=$(basename "$d")
  [ -f "$d/SKILL.md" ] || continue
  if diff -rq "$d" "$dst/$name" >/dev/null 2>&1; then
    echo "  [同一] $name"
  else
    echo "  [同期] $name"
    if [ "$apply" -eq 1 ]; then
      mkdir -p "$dst/$name"
      # 差分があれば既存をバックアップしてからコピー（削除はしない）
      tar -C "$dst/$name" -czf "$dst/$name.tar.gz.bak-$ts" . 2>/dev/null || true
      cp -a "$d"/. "$dst/$name"/
    fi
  fi
done
if [ "$apply" -eq 1 ]; then
  mv "$src" "$src.bak-$ts"
  ln -s "$dst" "$src"
  echo "完了: $src -> $(readlink -f "$src")"
  echo "バックアップ: $src.bak-$ts"
else
  echo "乾燥実行のみ（--apply で変更）。予定: 上記同期 + $src を $src.bak-$ts へ退避し symlink 化"
fi
