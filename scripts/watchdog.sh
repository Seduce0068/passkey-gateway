#!/usr/bin/env bash
# ゲートの死活監視。異常時のみ systemd unit で復旧する。正常時は何もしない。
set -uo pipefail
root="/home/<user>/document/deepseek-harness/default-workspace/passkey-gateway"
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
[ -r /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/site.env ] && . /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/site.env
PUBLIC_HOST="${PUBLIC_HOST:-app.serpent.pp.ua}"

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
		# DSH answers 401 without a launch token; any HTTP status proves it listens.
		[ "$(code http://127.0.0.1:3081/)" != 000 ]
}

# トンネルは別系統で監視・復旧する（ゲート再起動では直らない）
cloudflared_active() { [ "$(systemctl --user is-active cloudflared 2>/dev/null)" = active ]; }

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

# 稼働中でも応答しないコンテナは個別に再起動する（up -d では再作成されない）
export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
for c in dsh-passkey-trial-caddy-1 dsh-passkey-trial-oauth2-proxy-agent-1 dsh-passkey-trial-oauth2-proxy-code-1; do
	if docker inspect -f '{{.State.Running}}' "$c" 2>/dev/null | grep -q true; then
		docker restart "$c" >/dev/null 2>&1 && log_line "restart-broken: $c"
	fi
done

log_line "UNHEALTHY detected: gate=$(code http://127.0.0.1:14181/ping) idp=$(code http://127.0.0.1:14111/.well-known/openid-configuration) agent=$(code_host http://127.0.0.1:14445/ "$PUBLIC_HOST") agentrouter=$agent_upstream"
export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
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
