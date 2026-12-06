#!/usr/bin/env bash
# 現在の運用状況を1ページに集約（docs/STATUS.md）
set -uo pipefail
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
out="$root/docs/STATUS.md"
export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
now=$(date -Is)
latest=$(ls -1dt /mnt/timeshift/dsh-passkey-backup/auto-* 2>/dev/null | head -n1)
{
echo "# 状況ダッシュボード"
echo
echo "更新: $now"
echo
echo "## 健康"
if [ "${DSH_HEALTH_IN_PROGRESS:-0}" = "1" ]; then
  # 健康点検から呼ばれた場合は直近ログの最終ブロックだけを使う（再帰防止）
  awk '/===== /{buf=""} {buf=buf $0 "\n"} END{printf "%s", buf}' "$root/docs/health.log" 2>/dev/null \
    | grep -E 'WARN|FAIL|SUMMARY' | sed 's/^/    /'
else
  DSH_DASHBOARD_IN_PROGRESS=1 "$root/scripts/health-report.sh" 2>/dev/null | grep -E 'WARN|FAIL|SUMMARY' | sed 's/^/    /'
fi
echo
echo "## バックアップ"
echo "- 最新: $(basename "${latest:-none}") ($(du -sh "${latest:-/nonexistent}" 2>/dev/null | cut -f1))"
echo "- 深部検証: $(grep '== PASS' "$root/docs/backup-verify.log" 2>/dev/null | tail -n1 | cut -d' ' -f1,3-)"
echo "- 世代数: $(ls -1d /mnt/timeshift/dsh-passkey-backup/auto-* 2>/dev/null | wc -l) / 非auto: $(ls -1d /mnt/timeshift/dsh-passkey-backup/*/ 2>/dev/null | grep -v '/auto-' | wc -l)"
echo
echo "## セキュリティ"
if [ -f "$root/docs/security-scan.log" ]; then
  echo "- 最終スキャン: $(tail -n1 "$root/docs/security-scan.log")"
fi
if [ -f "$root/docs/selftest.log" ]; then
  echo "- selftest: $(grep -E 'RESULT' "$root/docs/selftest.log" | tail -n1)"
fi
tok=$(grep -oE '^GITHUB_MCP_TOKEN=.*' "$HOME/.config/opencode/dsh.env" 2>/dev/null | cut -d= -f2-)
if [ -n "${tok:-}" ]; then
  for repo in dsh-config grobalOpencodeSettings jarvis workflows; do
    st=$(curl -q -s --max-time 8 -H "Authorization: Bearer $tok" -H 'Accept: application/vnd.github+json' \
      "https://api.github.com/repos/onoderakeita/$repo/actions/runs?per_page=1" 2>/dev/null | \
      python3 -c "import json,sys;d=json.load(sys.stdin);r=(d.get('workflow_runs') or [None])[0];print(f'{r.get(\"status\")}/{r.get(\"conclusion\")}' if r else 'no-run')" 2>/dev/null)
    echo "- CI $repo: ${st:-取得失敗}"
  done
  unset tok
fi
echo

echo "## パッチ（承認待ち）"
bash "$root/docs/agents-skills-review-proposals/validate.sh" 2>/dev/null | grep -E 'READY|result' | sed 's/^/    /'
echo
echo "## リポジトリ"
for r in /home/${USER}/document/deepseek-harness/default-workspace/dsh-config-export \
         /home/${USER}/ドキュメント/作業用/jarvis/jarvis /home/${USER}/.config/opencode; do
  printf -- '- %s: uncommitted=%s unpushed=%s\n' "$(basename "$r")" \
    "$(git -C "$r" status --porcelain | wc -l)" "$(git -C "$r" rev-list --count '@{u}..HEAD' 2>/dev/null)"
done
echo
echo "## タイマー次回"
systemctl --user list-timers --all --no-pager 2>/dev/null | grep -E 'dsh-' | awk '{print "- "$3" "$4" "$5" "$NF}' | head -n 6
echo
echo "## jarvisデプロイ"
if [ -x /home/${USER}/ドキュメント/作業用/jarvis/jarvis/infra/scripts/check-deploy-drift.sh ]; then
  bash /home/${USER}/ドキュメント/作業用/jarvis/jarvis/infra/scripts/check-deploy-drift.sh 2>/dev/null | tail -n1 | sed 's/^/    /'
fi
echo

echo "## 要対応（root/承認）"
grep -E '^## (🔴|🟠|🟡|🟢)' "$root/docs/pending-root-actions.md" 2>/dev/null | sed 's/^## /- /' | head -n 8
} > "$out"
chmod 600 "$out"
echo "updated: $out"
