#!/usr/bin/env bash
# 入口 Caddy と上流の「停止」と「ハング（接続は受けるが応答しない）」を 15 秒間隔で検出する。
# 読み取り専用。復旧は watchdog（対象別の再起動）に任せる。
#
# 背景:
#   - 2026-12-02 23:08:38–23:10:06 JST に :14446 が 88 秒停止（watchdog の 2 分間隔をすり抜けた）
#   - 停止は cloudflared が即 502 にするが、ハングは Cloudflare の 100 秒待ちまで気づけない
#     （ブラウザは固まったまま。524 か、遅れて 502 になる）
#
# 判定（--max-time で打ち切る。接続確立の有無で停止とハングを分ける）:
#   connect 失敗 / code=000・connect=0  → DOWN
#   connect 成功 / code=000             → HANG（受けたが応答しない）
#   code は返るが予算超過            → SLOW
#   期待しない status                → BAD
# 連続 3 回（約 45 秒）で 1 回だけ通知する。
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
log="${GATE_GUARD_LOG:-$root/docs/gate-guard.log}"
state_dir="${GATE_GUARD_STATE_DIR:-${XDG_RUNTIME_DIR:-/tmp}/dsh-gate-guard}"
mkdir -p "$state_dir" 2>/dev/null || true
chmod 700 "$state_dir" 2>/dev/null || true
miss_file="$state_dir/miss"
alerted_file="$state_dir/alerted"
notify="${GATE_GUARD_NOTIFY:-$HOME/.local/bin/dsh-notify.sh}"

# shellcheck disable=SC1091
[ -r "$root/site.env" ] && . "$root/site.env"
PUBLIC_HOST="${PUBLIC_HOST:-app.serpent.pp.ua}"

# 既定値は本番。試験時は環境変数で差し替える。
# shellcheck disable=SC2206
ports=(${GATE_GUARD_PORTS:-14443 14445 14446})
# name|url|expect|budget|extra-header
probes=${GATE_GUARD_PROBES:-"entry-caddy|http://127.0.0.1:14490/__health|200|2|
gate-caddy|http://127.0.0.1:14491/__health|200|2|
oauth2-agent|http://127.0.0.1:14181/ping|200|2|
oauth2-code|http://127.0.0.1:14183/ping|200|2|
pocket-id|http://127.0.0.1:14111/.well-known/openid-configuration|200|3|
dsh|http://127.0.0.1:3081/|any|5|
opencode|http://127.0.0.1:49374/|2xx3xx|8|
ingress-app|http://127.0.0.1:14445/|302|3|Host: $PUBLIC_HOST"}

log_line() {
	if [ -f "$log" ] && [ "$(stat -c %s "$log" 2>/dev/null || echo 0)" -gt 524288 ]; then
		mv -f "$log" "$log.1" 2>/dev/null || true
	fi
	printf '%s %s\n' "$(date -Is)" "$*" >>"$log"
}

listening() { [ -n "$(ss -ltnH "sport = :$1" 2>/dev/null)" ]; }

# 1 対象を判定し、失敗時は "name=CLASS(detail)" を stdout に出す
classify() {
	local name="$1" url="$2" expect="$3" budget="$4" hdr="${5:-}" out code conn total
	local args=(-q --noproxy '*' -s -o /dev/null -w '%{http_code} %{time_connect} %{time_total}' --max-time "$budget")
	[ -n "$hdr" ] && args+=(-H "$hdr")
	out=$(curl "${args[@]}" "$url" 2>/dev/null || true)
	read -r code conn total <<<"$out"
	case "$code" in '' | 000) code=000 ;; esac

	if [ "$code" = 000 ]; then
		# 接続が確立していれば「受けたが応答しない」＝ハング、確立しなければ停止
		connected=$(awk -v c="${conn:-0}" 'BEGIN{print (c+0>0)?1:0}' 2>/dev/null || echo 0)
		if [ "$connected" = 1 ]; then
			printf '%s=HANG(%ss)' "$name" "$total"
		else
			printf '%s=DOWN(%ss)' "$name" "$total"
		fi
		return 0
	fi
	case "$expect" in
	any) return 0 ;;
	2xx3xx) case "$code" in 2?? | 3??) return 0 ;; esac ;;
	*) [ "$code" = "$expect" ] && return 0 ;;
	esac
	# 応答はあるが期待と違う／予算ぎりぎり
	if awk -v t="$total" -v b="$budget" 'BEGIN{exit !((t+0) >= (b+0)*0.9)}'; then
		printf '%s=SLOW(%ss/%s)' "$name" "$total" "$code"
	else
		printf '%s=BAD(%s)' "$name" "$code"
	fi
	return 0
}

down=()
for p in "${ports[@]}"; do
	listening "$p" || down+=(":$p=MISSING_LISTENER")
done
while IFS='|' read -r name url expect budget hdr; do
	[ -z "${name:-}" ] && continue
	r=$(classify "$name" "$url" "$expect" "$budget" "${hdr:-}")
	[ -n "$r" ] && down+=("$r")
done <<<"$probes"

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
	# デプロイ中の 15 秒未満の揺れでログを埋めない
	[ "$miss" -eq 1 ] && log_line "miss #1: $detail"
	exit 0
fi
[ -f "$alerted_file" ] && exit 0
: >"$alerted_file"

case "$detail" in
*HANG*) kind=HANG ;;
*DOWN*) kind=DOWN ;;
*) kind=DEGRADED ;;
esac

ps_snapshot=$(docker ps -a --filter name=dsh-passkey --format '{{.Names}}={{.State}}' 2>/dev/null | paste -sd' ' -)
log_line "ALERT kind=$kind miss=$miss detail=$detail containers=[$ps_snapshot]"
printf 'gate-guard: %s (%s misses)\n' "$detail" "$miss" >&2

if [ -x "$notify" ]; then
	"$notify" "DSH gate $kind: $detail" high \
		"${miss}回連続。watchdog が対象別に再起動します。詳細: docs/gate-guard.log" || true
fi

exit 0
