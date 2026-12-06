#!/usr/bin/env bash
# ゲートの死活監視。異常時のみ systemd unit で復旧する。正常時は何もしない。
set -uo pipefail
root="/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway"
log="$root/docs/watchdog.log"

log_line() {
	# ログが大きくなりすぎたら世代ローテーション（最大512KB、.1〜.5 を保持）
	if [ -f "$log" ] && [ "$(stat -c %s "$log" 2>/dev/null || echo 0)" -gt 524288 ]; then
		for i in 4 3 2 1; do
			if [ -f "$log.$i" ]; then
				mv -f "$log.$i" "$log.$((i + 1))" 2>/dev/null || true
			fi
		done
		mv -f "$log" "$log.1" 2>/dev/null || true
	fi
	printf '%s %s\n' "$(date -Is)" "$*" >>"$log"
}

code() { curl -q --noproxy '*' -s -o /dev/null -w '%{http_code}' --max-time 3 "$1" 2>/dev/null; }
# Host検査を通過する必要がある入口向け（Hostを明示）
code_host() { curl -q --noproxy '*' -s -o /dev/null -w '%{http_code}' --max-time 3 -H "Host: $2" "$1" 2>/dev/null; }
# ホスト名は site.env を正とする（無ければ既定値）
[ -r /home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway/site.env ] && . /home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway/site.env
PUBLIC_HOST="${PUBLIC_HOST:-app.serpent.pp.ua}"
SEARCH_HOST="${SEARCH_HOST:-search.serpent.pp.ua}"

# トンネルの現在接続数（3 回まで試す）
tunnel_up() {
	local i rc
	for i in 1 2 3; do
		rc=$(curl -q --noproxy '*' -s --max-time 3 http://127.0.0.1:20242/ready 2>/dev/null |
			python3 -c 'import json,sys;print(json.load(sys.stdin).get("readyConnections",-1))' 2>/dev/null || echo -1)
		[ "${rc:--1}" -ge 1 ] && return 0
		sleep 2
	done
	return 1
}

healthy() {
	[ "$(code http://127.0.0.1:14181/ping)" = 200 ] &&
		[ "$(code http://127.0.0.1:14111/.well-known/openid-configuration)" = 200 ] &&
		# 入口 Caddy / ゲート Caddy 自身の待受（loopback 専用の監視用パス）
		[ "$(code http://127.0.0.1:14490/__health)" = 200 ] &&
		[ "$(code http://127.0.0.1:14491/__health)" = 200 ] &&
		[ "$(code_host http://127.0.0.1:14445/ "$PUBLIC_HOST")" = 302 ] &&
		# search（RustXNG）も同じ入口から 302（未認証→sign_in）を返すこと。
		[ "$(code_host http://127.0.0.1:14445/ "$SEARCH_HOST")" = 302 ] &&
		[ "$(code http://127.0.0.1:29484/config)" = 200 ] &&
		# DSH answers 401 without a launch token; any HTTP status proves it listens.
		[ "$(code http://127.0.0.1:3081/)" != 000 ]
}

# トンネルは別系統で監視・復旧する（ゲート再起動では直らない）
cloudflared_active() { [ "$(systemctl --user is-active cloudflared 2>/dev/null)" = active ]; }

# 状態判定: OK / DOWN（接続拒否）/ HANG（接続したが応答なし）/ BAD(状態コード)
state() {
	local url="$1" expect="$2" budget="${3:-3}" hdr="${4:-}" out code conn
	local args=(-q --noproxy '*' -s -o /dev/null -w '%{http_code} %{time_connect}' --max-time "$budget")
	[ -n "$hdr" ] && args+=(-H "$hdr")
	out=$(curl "${args[@]}" "$url" 2>/dev/null || true)
	read -r code conn <<<"$out"
	[ -z "${code:-}" ] && code=000
	if [ "$code" = 000 ]; then
		if [ "$(awk -v v="${conn:-0}" 'BEGIN{print (v+0>0)?1:0}')" = 1 ]; then
			printf 'HANG'
		else
			printf 'DOWN'
		fi
		return
	fi
	case "$expect" in
	any) printf 'OK' ;;
	2xx3xx) case "$code" in 2?? | 3??) printf 'OK' ;; *) printf 'BAD(%s)' "$code" ;; esac ;;
	*) [ "$code" = "$expect" ] && printf 'OK' || printf 'BAD(%s)' "$code" ;;
	esac
}

# DSH agentrouter (:3081) は認証前の 302 では死活を判定できないため直接確認する
agent_upstream="$(code http://127.0.0.1:3081/)"
if [ "$agent_upstream" = 000 ]; then
	log_line "agentrouter :3081 down; restarting user unit"
	export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
	if systemctl --user restart dsh-web-agentrouter >>"$log" 2>&1; then
		log_line "agentrouter restart requested"
	else
		log_line "agentrouter restart FAILED"
	fi
fi

if healthy && tunnel_up; then
	exit 0
fi

# トンネルだけが落ちている場合は cloudflared を復旧し、ゲートは触らない
if healthy && ! tunnel_up; then
	log_line "UNHEALTHY tunnel: ready=$(curl -q --noproxy '*' -s --max-time 3 http://127.0.0.1:20242/ready 2>/dev/null)"
	export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
	systemctl --user reset-failed cloudflared 2>>"$log" || true
	if systemctl --user restart cloudflared 2>>"$log"; then
		log_line "recovery: cloudflared restarted"
	else
		log_line "recovery: cloudflared restart FAILED"
	fi
	for i in $(seq 1 20); do
		sleep 1
		if tunnel_up; then
			log_line "tunnel recovered in ${i}s"
			exit 0
		fi
	done
	log_line "tunnel recovery FAILED after 20s"
	exit 1
fi

# 稼働中でも応答しないコンポーネントは、影響の小さい単位で再起動する
export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus

entry=$(state http://127.0.0.1:14490/__health 200 2)
gate=$(state http://127.0.0.1:14491/__health 200 2)
oauth_agent=$(state http://127.0.0.1:14181/ping 200 2)
oauth_code=$(state http://127.0.0.1:14183/ping 200 2)
idp=$(state http://127.0.0.1:14111/.well-known/openid-configuration 200 3)
app=$(state http://127.0.0.1:14445/ 302 3 "Host: $PUBLIC_HOST")
# 302 はゲート手前で返るため、RustXNG 自体は上流の /config で判定する。
search=$(state http://127.0.0.1:29484/config 200 3)
oc=$(state http://127.0.0.1:49374/ 2xx3xx 8)

log_line "UNHEALTHY detected: entry=$entry gate=$gate oauth2-agent=$oauth_agent oauth2-code=$oauth_code idp=$idp app=$app search=$search dsh=$agent_upstream opencode=$oc"

# opencode は自動再起動しない（実行中のセッションが切れる）。通知のみ。
if [ "$oc" != OK ] && [ -x "$HOME/.local/bin/dsh-notify.sh" ]; then
	"$HOME/.local/bin/dsh-notify.sh" "DSH opencode $oc" high \
		":49374 が応答しません（自動再起動はしません）。必要なら手動で再起動してください。" || true
fi

restarted=()
restart_container() {
	if docker restart "$1" >/dev/null 2>&1; then
		log_line "restart: $1 ($2)"
		restarted+=("$2")
	else
		log_line "restart FAILED: $1 ($2)"
	fi
}

if [ "$entry" != OK ]; then
	# 入口が落ちていれば個別復旧は無意味。下のスタック再起動へ回す。
	log_line "entry caddy $entry; skipping targeted restarts"
else
	[ "$gate" != OK ] && restart_container dsh-passkey-trial-caddy-1 "gate:$gate"
	[ "$oauth_agent" != OK ] && restart_container dsh-passkey-trial-oauth2-proxy-agent-1 "oauth2-agent:$oauth_agent"
	[ "$oauth_code" != OK ] && restart_container dsh-passkey-trial-oauth2-proxy-code-1 "oauth2-code:$oauth_code"
	[ "$idp" != OK ] && restart_container dsh-passkey-register-pocket-id "pocket-id:$idp"
	[ "$search" != OK ] && {
		systemctl --user restart rustxng-search >>"$log" 2>&1 && {
			log_line "restart: rustxng-search"
			restarted+=(rustxng)
		}
	}
	[ "$agent_upstream" = 000 ] && {
		systemctl --user restart dsh-web-agentrouter >>"$log" 2>&1 && {
			log_line "restart: dsh-web-agentrouter"
			restarted+=(dsh)
		}
	}
fi

if [ "${#restarted[@]}" -gt 0 ]; then
	for i in $(seq 1 20); do
		sleep 1
		if healthy; then
			log_line "recovered in ${i}s (targeted: ${restarted[*]})"
			exit 0
		fi
	done
	log_line "targeted restart did not recover (${restarted[*]}); escalating"
fi
# システムunit移行後はhelper経由、未移行ならuser unit
if sudo -n /usr/local/sbin/dsh-root-helper restart-stack >/dev/null 2>&1; then
	log_line "recovery: system unit restart (helper)"
elif systemctl --user restart dsh-passkey-stack.service 2>>"$log"; then
	log_line "recovery: user unit restart"
else
	log_line "recovery: unit restart FAILED"
fi
deadline=$(($(date +%s) + 90))
for i in $(seq 1 30); do
	[ "$(date +%s)" -ge "$deadline" ] && break
	if healthy; then
		log_line "recovered in ${i}s"
		exit 0
	fi
	sleep 1
done
log_line "recovery FAILED after 30s"
exit 1
