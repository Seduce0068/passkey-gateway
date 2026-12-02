#!/usr/bin/env bash
# 入口 Caddy の待受消失を 15 秒間隔で検出して通知する（読み取り専用・復旧はしない）。
#
# 背景: 2026-12-02 23:08:38–23:10:06 JST に 127.0.0.1:14446 が 88 秒停止し、
# cloudflared が 502 を返した。watchdog は 2 分間隔のため走査の隙間に入り検出できなかった。
# 復旧は watchdog（スタック再起動）に任せ、ここでは「気づく」ことだけを行う。
#
# 判定:
#   - 14443/14445/14446 の LISTEN が消えた（接続はしない。Caddy のログを汚さない）
#   - 14490/14491 の /__health が 200 でない
# 連続 3 回（約 45 秒）で 1 回だけ通知する。復旧時はログに残す。
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
log="${GATE_GUARD_LOG:-$root/docs/gate-guard.log}"
state_dir="${GATE_GUARD_STATE_DIR:-${XDG_RUNTIME_DIR:-/tmp}/dsh-gate-guard}"
mkdir -p "$state_dir" 2>/dev/null || true
chmod 700 "$state_dir" 2>/dev/null || true
miss_file="$state_dir/miss"
alerted_file="$state_dir/alerted"

# 既定値は本番の入口。試験時は環境変数で差し替える（下の自己試験を参照）。
# shellcheck disable=SC2206
ports=(${GATE_GUARD_PORTS:-14443 14445 14446})
# shellcheck disable=SC2206
health=(${GATE_GUARD_HEALTH:-14490 14491})
notify="${GATE_GUARD_NOTIFY:-$HOME/.local/bin/dsh-notify.sh}"

log_line() {
	if [ -f "$log" ] && [ "$(stat -c %s "$log" 2>/dev/null || echo 0)" -gt 524288 ]; then
		mv -f "$log" "$log.1" 2>/dev/null || true
	fi
	printf '%s %s\n' "$(date -Is)" "$*" >>"$log"
}

listening() { [ -n "$(ss -ltnH "sport = :$1" 2>/dev/null)" ]; }
health_code() { curl -q --noproxy '*' -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$1/__health" 2>/dev/null || echo 000; }

down=()
for p in "${ports[@]}"; do listening "$p" || down+=(":$p"); done
for p in "${health[@]}"; do
	c=$(health_code "$p")
	[ "$c" = 200 ] || down+=(":$p/__health=$c")
done

if [ "${#down[@]}" -eq 0 ]; then
	if [ -f "$miss_file" ] || [ -f "$alerted_file" ]; then
		log_line "recovered (was: $(cat "$miss_file" 2>/dev/null || echo unknown) consecutive misses)"
		rm -f "$miss_file" "$alerted_file"
	fi
	exit 0
fi

miss=$(($(cat "$miss_file" 2>/dev/null || echo 0) + 1))
printf '%s\n' "$miss" >"$miss_file"
detail="${down[*]}"

if [ "$miss" -lt 3 ]; then
	# 立ち上がりかけの一瞬（デプロイ中の 15 秒未満）でログを埋めない
	[ "$miss" -eq 1 ] && log_line "miss #1: $detail"
	exit 0
fi
[ -f "$alerted_file" ] && exit 0
: >"$alerted_file"

# 原因切り分け用のスナップショット（読み取りのみ）
ps_snapshot=$(docker ps -a --filter name=dsh-passkey --format '{{.Names}}={{.State}}' 2>/dev/null | paste -sd' ' -)
starts=$(for c in dsh-passkey-login-caddy dsh-passkey-trial-caddy-1; do
	printf '%s=%s ' "$c" "$(docker inspect -f '{{.State.StartedAt}}' "$c" 2>/dev/null || echo missing)"
done)

log_line "ALERT miss=$miss detail=$detail containers=[$ps_snapshot] started=[$starts]"
printf 'gate-guard: %s (%s misses)\n' "$detail" "$miss" >&2

notify="${GATE_GUARD_NOTIFY:-$HOME/.local/bin/dsh-notify.sh}"
if [ -x "$notify" ]; then
	"$notify" "DSH gate ingress missing: $detail" high \
		"${miss}回連続で待受なし。watchdog が 2 分以内に復旧を試みます。詳細: docs/gate-guard.log" || true
fi

exit 0
