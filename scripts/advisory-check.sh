#!/usr/bin/env bash
# ゲート基盤の依存（Caddy/oauth2-proxy/Pocket ID）の最新版・advisoryを月次確認
set -uo pipefail
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
log="$root/docs/advisory-check.log"
tok=$(grep -oE '^GITHUB_MCP_TOKEN=.*' "$HOME/.config/opencode/dsh.env" 2>/dev/null | cut -d= -f2- || true)
[ -n "$tok" ] || { echo "$(date -Is) SKIP: tokenなし" | tee -a "$log"; exit 0; }
# 現行スタックの compose を参照する（compose.staging.yaml は退役済み）
compose="$root/trial/compose.trial.yaml"
compose_reg="$root/register/compose.register.yaml"
pinned_caddy=$(grep -oE 'caddy:[0-9]+\.[0-9]+\.[0-9]+' "$compose" 2>/dev/null | head -n1 | cut -d: -f2)
pinned_oauth=$(grep -oE 'oauth2-proxy:v[0-9]+\.[0-9]+\.[0-9]+' "$compose" 2>/dev/null | head -n1 | cut -d: -f2 | tr -d v)
pinned_pocket=$(grep -oE 'pocket-id:v[0-9]+\.[0-9]+\.[0-9]+' "$compose_reg" 2>/dev/null | head -n1 | cut -d: -f2 | tr -d v)
declare -A repos=( [caddy]="caddyserver/caddy" [oauth2-proxy]="oauth2-proxy/oauth2-proxy" [pocket-id]="pocket-id/pocket-id" )
declare -A pinned=( [caddy]="$pinned_caddy" [oauth2-proxy]="$pinned_oauth" [pocket-id]="$pinned_pocket" )
ts=$(date -Is); fail=0
{
echo "== advisory check $ts"
for k in "${!repos[@]}"; do
  repo=${repos[$k]}; pv=${pinned[$k]}
  latest=$(curl -q -s --max-time 15 -H "Authorization: Bearer $tok" -H 'Accept: application/vnd.github+json' \
    "https://api.github.com/repos/$repo/releases/latest" | python3 -c "import json,sys;print(json.load(sys.stdin).get('tag_name','?').lstrip('v'))" 2>/dev/null)
  warn=$(curl -q -s --max-time 20 -H "Authorization: Bearer $tok" -H 'Accept: application/vnd.github+json' \
    "https://api.github.com/repos/$repo/security-advisories?per_page=30" | python3 "$root/scripts/advisory_parse.py" "$pv")
  if [ "$warn" != "none" ] && [ "$warn" != "取得失敗" ]; then fail=1; fi
  printf '  %-14s pinned=%-8s latest=%-8s advisory=%s\n' "$k" "${pv:-?}" "${latest:-?}" "$warn"
done
} | tee -a "$log"
unset tok
[ "$fail" -eq 0 ] && exit 0 || exit 1
