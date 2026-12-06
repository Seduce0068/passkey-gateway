#!/usr/bin/env bash
# バックアップからの復元ドリル（非破壊）。
# 最新世代の config.tar.gz を一時ディレクトリへ展開し、復旧に必要なファイルが
# 揃っているかを検査する。稼働中のサービスには一切触れない。
set -uo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
bk="${1:-$(ls -1dt /mnt/timeshift/dsh-passkey-backup/auto-* 2>/dev/null | head -n1)}"
[ -n "$bk" ] && [ -d "$bk" ] || { echo "FAIL: backup not found" >&2; exit 1; }
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail=0
chk() { if [ -e "$1" ]; then echo "  OK   $2"; else echo "  NG   $2（$1）"; fail=1; fi; }

echo "== 復元ドリル: $(basename "$bk")"
tar -xzf "$bk/config.tar.gz" -C "$tmp" 2>/dev/null || { echo "  NG   config.tar.gz を展開できません"; exit 1; }
base="$tmp/home/${USER}"
[ -d "$base" ] || base="$tmp"

echo "-- ゲート定義"
chk "$base/document/deepseek-harness/default-workspace/passkey-gateway/trial/compose.trial.yaml" "trial compose"
chk "$base/document/deepseek-harness/default-workspace/passkey-gateway/trial/caddy/Caddyfile.gate" "ゲート Caddyfile"
chk "$base/document/deepseek-harness/default-workspace/passkey-gateway/login-entry/Caddyfile.login" "入口 Caddyfile"
chk "$base/document/deepseek-harness/default-workspace/passkey-gateway/register/compose.register.yaml" "register compose"

echo "-- 公開経路（cloudflared/ は tar の外に同梱）"
chk "$bk/cloudflared/cloudflared.service" "cloudflared unit"
chk "$bk/cloudflared/cloudflared-config-watch.path" "config watch unit"
chk "$bk/cloudflared/config.yml" "Tunnel 設定（token）"
chk "$bk/cloudflared/ingress.json" "ingress 表"
chk "$bk/cloudflared/site.env" "site.env"

echo "-- 認証データ（別経路）"
chk "$bk/pocket-id.db" "Pocket ID DB"
[ -f "$base/document/deepseek-harness/default-workspace/passkey-gateway/register/pocket-id.env" ] \
  && echo "  --   ENCRYPTION_KEY はアーカイブに含まれる（扱い注意）" \
  || echo "  --   ENCRYPTION_KEY は非同梱（別媒体から取得が必要）"

echo "-- 秘匿ファイルの混入確認"
if find "$tmp" -name '*.env' -o -name 'dsh.env' 2>/dev/null | grep -q .; then
  echo "  NG   env ファイルが展開物に含まれる"; fail=1
else
  echo "  OK   env ファイルは含まれない"
fi

[ "$fail" -eq 0 ] && echo "== DRILL: PASS ==" || echo "== DRILL: FAIL =="
exit "$fail"
