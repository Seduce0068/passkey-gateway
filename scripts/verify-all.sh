#!/usr/bin/env bash
# 全ゲートの一括検証（読み取り専用・失敗時のみ非0）
set -uo pipefail
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
jarvis=/home/${USER}/ドキュメント/作業用/jarvis/jarvis
fail=0
line() { printf '  %-22s %s\n' "$1" "$2"; }
echo "== verify-all =="

# 1) 健康
out=$("$root/scripts/health-report.sh" 2>/dev/null | grep SUMMARY)
warn=$(echo "$out" | sed -E 's/.*warn=([0-9]+).*/\1/')
f=$(echo "$out" | sed -E 's/.*fail=([0-9]+).*/\1/')
line "health" "$out"
[ "${f:-1}" -eq 0 ] || fail=1

# 1b) Caddy の無停止反映経路（情報。admin socket 未提供なら再起動が必要）
if out=$("$root/scripts/gate-reload.sh" --check 2>&1); then
	line "caddy reload" "OK"
else
	line "caddy reload" "$(printf '%s\n' "$out" | tail -n1)"
fi

# 2) selftest
if "$root/scripts/selftest.sh" >/dev/null 2>&1; then line "selftest" "PASS"; else
	line "selftest" "FAIL"
	fail=1
fi
# 3) backup verify
if "$root/scripts/verify-backup.sh" >/dev/null 2>&1; then line "backup verify" "PASS"; else
	line "backup verify" "FAIL"
	fail=1
fi
# 4) security scan
if "$root/scripts/security-scan-home.sh" >/dev/null 2>&1; then line "security scan" "PASS"; else
	line "security scan" "FAIL"
	fail=1
fi
# 5) advisory
if "$root/scripts/advisory-check.sh" >/dev/null 2>&1; then line "advisory check" "PASS"; else line "advisory check" "ATTENTION"; fi
# 6) deploy drift（情報）
if [ -x "$jarvis/infra/scripts/check-deploy-drift.sh" ]; then
	# env は root:root 0600 のため、非 root では内容を検査できず drift 側が
	# fail-closed で E_ENV_UNREADABLE（DANGER）を返す。誤解を避けて明示する。
	out=$(bash "$jarvis/infra/scripts/check-deploy-drift.sh" 2>&1)
	last=$(printf '%s\n' "$out" | tail -n1)
	case "$out" in
	*E_ENV_UNREADABLE*) line "jarvis deploy drift" "skipped (root required: env is 0600)" ;;
	*) line "jarvis deploy drift" "$last" ;;
	esac
else
	line "jarvis deploy drift" "n/a"
fi
# 6b) CI（情報）
if [ -x "$root/scripts/ci-status.sh" ]; then
	while IFS= read -r l; do [ -n "$l" ] && line "ci" "$(echo "$l" | sed 's/^  *//')"; done < <("$root/scripts/ci-status.sh")
fi

# 7) repositories
for r in /home/${USER}/document/deepseek-harness/default-workspace/dsh-config-export "$jarvis" /home/${USER}/.config/opencode; do
	line "repo $(basename "$r")" "uncommitted=$(git -C "$r" status --porcelain | wc -l) unpushed=$(git -C "$r" rev-list --count '@{u}..HEAD' 2>/dev/null)"
done
# 8) timers
line "timers" "$(systemctl --user list-timers --all --no-pager 2>/dev/null | grep -c 'dsh-') active dsh-*"
echo "== RESULT: $([ "$fail" -eq 0 ] && echo PASS || echo FAIL) (fail=$fail) =="
exit "$fail"
