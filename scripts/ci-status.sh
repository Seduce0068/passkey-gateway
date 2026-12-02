#!/usr/bin/env bash
# GitHub Actionsの最新状態を表示（3リポジトリ）
set -uo pipefail
tok=$(grep -oE '^GITHUB_MCP_TOKEN=.*' "$HOME/.config/opencode/dsh.env" 2>/dev/null | cut -d= -f2- || true)
[ -n "${tok:-}" ] || { echo "CI: tokenなし"; exit 0; }
for repo in dsh-config grobalOpencodeSettings jarvis workflows; do
  curl -q -s --max-time 10 -H "Authorization: Bearer $tok" -H 'Accept: application/vnd.github+json' \
    "https://api.github.com/repos/onoderakeita/$repo/actions/runs?per_page=1" 2>/dev/null | \
    python3 -c "
import json,sys
try:
    d=json.load(sys.stdin); r=(d.get('workflow_runs') or [None])[0]
    if r:
        print(f\"  {'$repo':<24} {r.get('name')}: {r.get('status')}/{r.get('conclusion')} ({r.get('head_sha','')[:8]})\")
    else:
        print(f\"  {'$repo':<24} runなし\")
except Exception:
    print(f\"  {'$repo':<24} 取得失敗\")
"
done
unset tok
