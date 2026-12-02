#!/usr/bin/env bash
# ゲート系コンテナの生成・停止・削除を永続ログに残し、停止時に通知する。
#
# 目的: `docker compose down` や `up -d --force-recreate` のような
# 「入口 Caddy が数秒〜数十秒消える」操作を事後に追跡できるようにする。
# Caddyfile だけの変更は `scripts/gate-reload.sh`（無停止）を使い、この経路を踏まない。
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
log="${GATE_EVENTS_LOG:-$root/docs/gate-events.log}"
notify="${GATE_EVENTS_NOTIFY:-$HOME/.local/bin/dsh-notify.sh}"
projects="${GATE_EVENTS_PROJECTS:-dsh-passkey-login dsh-passkey-trial dsh-passkey-register}"

filters=()
for p in $projects; do
	filters+=(--filter "label=com.docker.compose.project=$p")
done

log_line() {
	if [ -f "$log" ] && [ "$(stat -c %s "$log" 2>/dev/null || echo 0)" -gt 524288 ]; then
		mv -f "$log" "$log.1" 2>/dev/null || true
	fi
	printf '%s\n' "$*" >>"$log"
}

log_line "watcher started pid=$$ at $(date -Is)"

docker events \
	--filter type=container \
	"${filters[@]}" \
	--format '{{.Time}} {{.Action}} {{.Actor.Attributes.name}} project={{index .Actor.Attributes "com.docker.compose.project"}} exit={{.Actor.Attributes.exitCode}}' 2>/dev/null |
	while IFS= read -r line; do
		log_line "$line"
		case "$line" in
		*" die "* | *" kill "* | *" destroy "* | *" stop "*)
			# 通知は固定タイトル（dsh-notify 側のクールダウンで連続分を 1 通に畳む）
			if [ -x "$notify" ]; then
				"$notify" "DSH gate container stopped" high \
					"$line — 意図した操作か確認してください（設定変更なら scripts/gate-reload.sh）" || true
			fi
			;;
		esac
	done

log_line "docker events ended at $(date -Is) (exit=$?)"
exit 1
