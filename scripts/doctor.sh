#!/usr/bin/env bash
# ゲートの健康診断を 1 コマンドで実行する（読み取り専用）。
set -uo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
rc=0

run() {
	local name="$1"; shift
	printf '\n===== %s =====\n' "$name"
	if "$@"; then :; else rc=1; fi
}

run "1/4 ゲート回帰" bash "$root/scripts/verify-gate.sh"
run "2/4 静的検証" bash "$root/scripts/selftest.sh"
run "3/4 監視レポート" env DSH_NOTIFY_ENV=/dev/null bash "$root/scripts/health-report.sh"
printf '\n===== 4/4 まとめ =====\n'
[ "$rc" -eq 0 ] && echo "doctor: すべて正常" || echo "doctor: 要確認あり（上記の NG / FAIL を参照）"
exit "$rc"
