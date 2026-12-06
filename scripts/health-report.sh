#!/usr/bin/env bash
# 日常点検レポート。読み取りのみ。結果を docs/health.log に追記する。
set -uo pipefail
root="/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway"
log="$root/docs/health.log"
# ホスト名は site.env を正とする（無ければ既定値）
[ -r /home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway/site.env ] && . /home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway/site.env
H="${PUBLIC_HOST:-app.serpent.pp.ua}"
ID_HOST="${ID_HOST:-id.serpent.pp.ua}"
S="${SEARCH_HOST:-search.serpent.pp.ua}"

warn=0
fail=0
line() { printf '  %-42s %s\n' "$1" "$2"; }
ok() { line "$1" "OK ($2)"; }
wrn() {
	line "$1" "WARN ($2)"
	warn=$((warn + 1))
}
ng() {
	line "$1" "FAIL ($2)"
	fail=$((fail + 1))
}
code() { curl -q --noproxy '*' -s -o /dev/null -w '%{http_code}' --max-time 4 "$1" 2>/dev/null; }
codeh() { curl -q --noproxy '*' -s -o /dev/null -w '%{http_code}' --max-time 4 -H "Host: $2" "$1" 2>/dev/null; }

report="$(mktemp)"
{
	printf '\n===== %s =====\n' "$(date -Is)"
	# ゲート
	for p in 14181; do
		c=$(code "http://127.0.0.1:$p/ping")
		[ "$c" = 200 ] && ok "gate ping :$p" "$c" || ng "gate ping :$p" "$c"
	done
	# 入口
	for pair in "https://$H/|302" "https://$S/|302" "https://$ID_HOST/.well-known/openid-configuration|200"; do
		u="${pair%|*}"
		want="${pair#*|}"
		c=$(code "$u")
		case "$u" in
		https://"$S"/*) label="search" ;;
		https://"$ID_HOST"/*) label="id ${u#https://$ID_HOST}" ;;
		*) label="${u#https://$H}" ;;
		esac
		[ "$c" = "$want" ] && ok "entry $label" "$c" || ng "entry $u" "$c"
	done
	c=$(codeh "http://127.0.0.1:14443/setup" "$ID_HOST")
	[ "$c" = 404 ] && ok "setup blocked" "$c" || wrn "setup status" "$c"
	# ホスト検証
	for pair in "18889 $H" "18891 $S" "14443 ${ID_HOST:-id.serpent.pp.ua}" "14445 $H" "14446 ${CODE_HOST:-code.serpent.pp.ua}"; do
		set -- $pair
		c=$(codeh "http://127.0.0.1:$1/" "attacker.invalid")
		[ "$c" = 400 ] && ok "host check :$1" "$c" || ng "host check :$1" "$c"
	done
	# DSH 本体と opencode ゲート（未認証の 401/302 は正常）
	c=$(code http://127.0.0.1:3081/)
	[ "$c" != 000 ] && ok "dsh :3081" "$c" || ng "dsh :3081" "$c"
	# RustXNG（search.serpent.pp.ua の上流）
	c=$(code http://127.0.0.1:29484/config)
	[ "$c" = 200 ] && ok "rustxng :29484" "$c" || ng "rustxng :29484" "$c"
	# opencode 遮断
	if sudo -n /usr/local/sbin/dsh-root-helper check-block 2>/dev/null; then ok "opencode tailnet block" "rule"; else wrn "opencode tailnet block" "missing"; fi
	if ss -lntH '( sport = :49374 )' 2>/dev/null | grep -q '127.0.0.1:49374'; then
		ok "opencode bind" "loopback"
	elif ! ss -lntH '( sport = :49374 )' 2>/dev/null | grep -q ':49374'; then
		ok "opencode bind" "stopped"
	else
		wrn "opencode bind" "not loopback"
	fi
	# Serve
	rc=$(curl -q --noproxy '*' -s --max-time 3 http://127.0.0.1:20242/ready 2>/dev/null |
		python3 -c 'import json,sys;print(json.load(sys.stdin).get("readyConnections",-1))' 2>/dev/null || echo -1)
	if [ "${rc:--1}" -ge 1 ]; then ok "tunnel ready connections" "$rc"; else ng "tunnel ready connections" "${rc:--1}"; fi
	# 証明書
	if [ -f "$root/../.dsh/certs/cert.pem" ]; then :; fi
	cert=/home/${USER}/.dsh/certs/cert.pem
	if [ -f "$cert" ]; then
		end=$(openssl x509 -in "$cert" -noout -enddate 2>/dev/null | cut -d= -f2)
		days=$((($(date -d "$end" +%s 2>/dev/null || echo 0) - $(date +%s)) / 86400))
		if [ "$days" -gt 30 ]; then ok "tls cert expiry" "${days}d"; else wrn "tls cert expiry" "${days}d"; fi
	else wrn "tls cert expiry" "missing"; fi
	# ディスク/メモリ
	use=$(df --output=pcent / | tail -n1 | tr -dc '0-9')
	[ "$use" -lt 90 ] && ok "root disk used" "${use}%" || wrn "root disk used" "${use}%"
	mem=$(free | awk '/^Mem:/{printf "%d", $3/$2*100}')
	[ "$mem" -lt 90 ] && ok "memory used" "${mem}%" || wrn "memory used" "${mem}%"
	# セッション一覧スナップショットのディスク使用量（4GB超で警告、5GB超で失敗）
	snap=/home/${USER}/.dsh/storages/session_list_cache/snapshots
	if [ -d "$snap" ]; then
		sb=$(du -sm "$snap" 2>/dev/null | awk '{print $1}')
		if [ -n "$sb" ] && [ "$sb" -ge 5120 ]; then
			ng "session list snapshots" "${sb}MB (5GB超過 - 保持件数/TTLを見直す)"
		elif [ -n "$sb" ] && [ "$sb" -ge 4096 ]; then
			wrn "session list snapshots" "${sb}MB (4GB超過)"
		else
			ok "session list snapshots" "${sb:-?}MB"
		fi
	else
		ok "session list snapshots" "none"
	fi
	# バックアップ
	blog="$root/docs/backup-offsite.log"
	if [ -f "$blog" ]; then
		# 最新の記録行で判定する（OK の探し直しはしない）
		blast=$(grep -E '^[0-9]{4}-[0-9]{2}-[0-9]{2}T' "$blog" | tail -n1)
		bwhen=$(printf '%s' "$blast" | cut -d' ' -f1)
		ageh=$((($(date +%s) - $(date -d "${bwhen:-@0}" +%s 2>/dev/null || echo 0)) / 3600))
		if printf '%s' "$blast" | grep -q 'FAIL'; then
			ng "last offsite backup" "FAIL ($(printf '%s' "$blast" | grep -oE 'step=[a-z-]+' | head -1))"
		elif [ -z "$bwhen" ]; then
			wrn "last offsite backup" "no record"
		elif [ "$ageh" -le 26 ]; then
			ok "last offsite backup" "${ageh}h ago"
		elif [ "$ageh" -le 54 ]; then
			wrn "last offsite backup" "${ageh}h ago"
		else ng "last offsite backup" "${ageh}h ago"; fi
	else
		wrn "last offsite backup" "no log"
	fi
	# オフサイトバックアップの深部検証（週次verify-backup）
	vlog="$root/docs/backup-verify.log"
	if [ -f "$vlog" ]; then
		vline=$(grep -E '^[0-9]{4}-[0-9]{2}-[0-9]{2}T.*(PASS|FAIL)' "$vlog" | tail -n1)
		vwhen=$(printf '%s' "$vline" | cut -d' ' -f1)
		vage=$((($(date +%s) - $(date -d "${vwhen:-@0}" +%s 2>/dev/null || echo 0)) / 86400))
		if printf '%s' "$vline" | grep -q 'FAIL'; then
			ng "backup verify" "FAIL ($(printf '%s' "$vwhen" | cut -c1-10))"
		elif [ -z "$vwhen" ]; then
			wrn "backup verify" "no record"
		elif [ "$vage" -le 8 ]; then
			ok "backup verify" "$(printf '%s' "$vwhen" | cut -c1-10) (${vage}d)"
		else wrn "backup verify" "${vage}d"; fi
	else
		wrn "backup verify" "no log"
	fi
	# Timeshift
	if mountpoint -q /mnt/timeshift 2>/dev/null; then
		tu=$(df --output=pcent /mnt/timeshift | tail -n1 | tr -dc '0-9')
		[ "$tu" -lt 90 ] && ok "timeshift disk used" "${tu}%" || wrn "timeshift disk used" "${tu}%"
		latest=$(ls -1d /mnt/timeshift/timeshift/snapshots/*/ 2>/dev/null | sort | tail -n1)
		if [ -n "$latest" ]; then
			hd=$(date -d "@$(stat -c %Y "$latest")" +%Y-%m-%d 2>/dev/null)
			age=$((($(date +%s) - $(stat -c %Y "$latest")) / 86400))
			[ "$age" -le 15 ] && ok "timeshift snapshot" "${hd} (${age}d)" || wrn "timeshift snapshot" "${hd} (${age}d)"
		else wrn "timeshift snapshot" "none"; fi
	else wrn "timeshift mount" "not mounted"; fi

	# 露出・認証の設定確認（読み取りのみ）
	if grep -q '^DEFAULT_INPUT_POLICY="DROP"' /etc/default/ufw 2>/dev/null; then
		ok "ufw default policy" "DROP"
	else
		wrn "ufw default policy" "not DROP"
	fi
	if grep -rqiE '^PasswordAuthentication\s+no' /etc/ssh/sshd_config.d/ 2>/dev/null || grep -qiE '^PasswordAuthentication\s+no' /etc/ssh/sshd_config 2>/dev/null; then
		ok "ssh password auth" "disabled"
	else
		wrn "ssh password auth" "not confirmed"
	fi
	if ss -lntH '( sport = :8123 )' 2>/dev/null | grep -q '0.0.0.0:8123'; then
		ok "homeassistant exposed" "lan (auth required)"
	else
		ok "homeassistant exposed" "not listening"
	fi

	# ディスク健全性（smartdの未読セクター検知）
	# smartd repeats one message every ~30min, so count distinct device+count
	# pairs rather than raw lines, and name the device the log actually reports.
	sdc=$(journalctl -t smartd --since '24 hours ago' --no-pager -o cat 2>/dev/null |
		sed -nE 's|^Device: (/dev/[a-z0-9]+).*, ([0-9]+) Currently unreadable.*|\1(\2)|p' |
		sort -u | paste -sd, -)
	if [ -n "$sdc" ]; then
		wrn "disk pending sectors" "$sdc"
	else
		ok "disk pending sectors" "none"
	fi
	# 起動時更新の成否（oneshotの失敗はfailed unitsに出ないため個別確認）
	bus=$(systemctl show system-all-update-boot.service -p ExecMainStatus --value 2>/dev/null || echo 0)
	if [ "${bus:-0}" -ne 0 ] 2>/dev/null; then
		bstart=$(systemctl show system-all-update-boot.service -p ExecMainStartTimestamp --value 2>/dev/null)
		bstamp=$(date -d "${bstart:-@0}" +%s 2>/dev/null || echo 0)
		boots=$(date -d "$(uptime -s 2>/dev/null || echo '1970-01-01')" +%s 2>/dev/null || echo 0)
		if [ "$bstamp" -gt 0 ] && [ "$bstamp" -lt "$boots" ]; then
			ok "boot update" "stale from previous boot"
		else
			wrn "boot update" "failed (status=$bus)"
		fi
	else
		ok "boot update" "ok"
	fi

	# 依存advisoryの月次結果
	alog="$root/docs/advisory-check.log"
	if [ -f "$alog" ]; then
		bad=$(awk '/^== advisory check/{blk=""} {blk=blk $0 "\n"} END{printf "%s", blk}' "$alog" |
			grep -E 'advisory=' | grep -vc 'advisory=none' || true)
		if grep -q "SKIP:" "$alog" 2>/dev/null; then
			wrn "advisory check" "SKIP (token 無し等)"
		elif [ "${bad:-0}" -eq 0 ]; then
			ok "advisory check" "none"
		else ng "advisory check" "${bad} non-none"; fi
	else
		wrn "advisory check" "no log"
	fi

	# watchdog の heartbeat（timer の最終発火が 10 分以内か）
	wt=$(systemctl --user show -p LastTriggerUSec --value dsh-passkey-watchdog.timer 2>/dev/null)
	case "$wt" in
	"" | n/a) wrn "watchdog heartbeat" "n/a" ;;
	*)
		wage=$((($(date +%s) - $(date -d "$wt" +%s 2>/dev/null || echo 0)) / 60))
		[ "$wage" -le 10 ] && ok "watchdog heartbeat" "${wage}m" || ng "watchdog heartbeat" "${wage}m"
		;;
	esac
	# 公開ホスト名と Cloudflare ingress の整合（ホスト→サービス対応まで比較）
	ing=$(curl -q --noproxy '*' -s --max-time 5 http://127.0.0.1:20242/config 2>/dev/null |
		python3 -c 'import json,sys;d=json.load(sys.stdin);print(",".join(sorted("%s->%s" % (i.get("hostname"), i.get("service")) for i in d.get("config",{}).get("ingress",[]) if i.get("hostname"))))' 2>/dev/null)
	want="app.serpent.pp.ua->http://127.0.0.1:14445,code.serpent.pp.ua->http://127.0.0.1:14446,ha-api.serpent.pp.ua->http://127.0.0.1:8123,ha.serpent.pp.ua->http://127.0.0.1:14447,id.serpent.pp.ua->http://127.0.0.1:14443,jarvis-mcp.serpent.pp.ua->http://127.0.0.1:8082,pc-bridge.serpent.pp.ua->http://127.0.0.1:8088,search.serpent.pp.ua->http://127.0.0.1:14445,ssh.serpent.pp.ua->ssh://localhost:22"
	if [ "$ing" = "$want" ]; then
		ok "ingress hosts" "9 hosts mapped"
	else
		wrn "ingress hosts" "unexpected mapping"
	fi

	# watchdog 自身の直近結果（timer が動いていても失敗している場合を拾う）
	wres=$(systemctl --user show -p Result --value dsh-passkey-watchdog.service 2>/dev/null)
	wcode=$(systemctl --user show -p ExecMainStatus --value dsh-passkey-watchdog.service 2>/dev/null)
	if [ "${wres:-success}" != success ] || { [ -n "${wcode:-0}" ] && [ "${wcode}" != 0 ]; }; then
		ng "watchdog result" "${wres:-?}/${wcode:-?}"
	else
		ok "watchdog result" "ok"
	fi

	# 秘密スキャンの鮮度（最終実行が 40 日以内か）
	slog="$root/docs/security-scan.log"
	if [ -f "$slog" ]; then
		sline=$(grep -E 'secrets=' "$slog" | tail -n1)
		sstamp=$(printf '%s' "$sline" | grep -oE '^[0-9]{4}-[0-9]{2}-[0-9]{2}T[^ ]+' | head -1)
		sage=$((($(date +%s) - $(date -d "${sstamp:-@0}" +%s 2>/dev/null || echo 0)) / 86400))
		if [ "$sage" -gt 40 ]; then
			ng "security scan freshness" "${sage}d"
		elif printf '%s' "$sline" | grep -q 'FAIL'; then
			wrn "security scan" "findings (${sage}d)"
		else ok "security scan" "PASS (${sage}d)"; fi
	else
		wrn "security scan" "no log"
	fi

	# 起動トークンの鮮度（公開中の値が現プロセスの起動行に含まれるか）
	tfile="$root/trial/caddy/dsh-token.txt"
	if [ -f "$tfile" ]; then
		tval=$(tr -d '\n' <"$tfile" 2>/dev/null)
		if [ -n "$tval" ] && tstart=$(systemctl --user show -p ExecMainStartTimestamp --value dsh-web-agentrouter 2>/dev/null); then
			tsince=$(date -d "$tstart" -Iseconds 2>/dev/null || echo "-24h")
			# `set -o pipefail` 下の `journalctl | grep -q` は、grep が先に終了して
			# journalctl が SIGPIPE(141) になると一致していても偽 FAIL になる。
			# 出力を変数に受けてから照合する（2026-12-02 に断続 FAIL を実測）。
			jl=$(journalctl --user -u dsh-web-agentrouter --since "$tsince" --no-pager -o cat 2>/dev/null || true)
			case "$jl" in
			*"$tval"*) ok "token freshness" "matches current process" ;;
			*) ng "token freshness" "stale or unknown" ;;
			esac
		else
			ng "token freshness" "stale or unknown"
		fi
	else
		wrn "token freshness" "no token file"
	fi

	# token ファイルの不変条件（非空・0600）
	tf="$root/trial/caddy/dsh-token.txt"
	if [ -f "$tf" ]; then
		tm=$(stat -c %a "$tf" 2>/dev/null)
		ts=$(stat -c %s "$tf" 2>/dev/null)
		if [ "$tm" = "600" ] && [ "${ts:-0}" -gt 30 ]; then
			ok "token file" "0600 / ${ts}B"
		else
			ng "token file" "mode=$tm size=$ts"
		fi
	else
		wrn "token file" "missing"
	fi

	# 秘密ファイルのパーミッション（600 であること）
	bad=""
	for f in "$root/trial/caddy/dsh-token.txt" "$root/register/pocket-id.env" \
	         "$root/trial/oauth2-proxy/oauth2-proxy.env" "$root/trial/oauth2-proxy/oauth2-proxy-code.env" \
	         "$HOME/.cloudflared/config.yml" "$HOME/.config/dsh-notify.env"; do
		[ -f "$f" ] || continue
		m=$(stat -c %a "$f" 2>/dev/null)
		[ "$m" = "600" ] || bad="$bad $(basename "$f")=$m"
	done
	[ -z "$bad" ] && ok "secret file modes" "all 600" || ng "secret file modes" "$bad"

	# リポジトリselftest（週次）の直近結果
	tlog="$root/docs/selftest.log"
	if [ -f "$tlog" ]; then
		tline=$(grep -E 'RESULT: (PASS|FAIL)' "$tlog" | tail -n1)
		tstamp=$(printf '%s' "$tline" | grep -oE '^[0-9]{4}-[0-9]{2}-[0-9]{2}T[^ ]+' | head -1)
		if [ -n "$tstamp" ]; then age_ref=$(date -d "$tstamp" +%s 2>/dev/null || echo 0); else age_ref=$(stat -c %Y "$tlog"); fi
		tage=$((($(date +%s) - ${age_ref:-0}) / 86400))
		if echo "$tline" | grep -q 'RESULT: PASS' && [ "$tage" -le 15 ]; then
			ok "selftest" "PASS (${tage}d)"
		elif [ "$tage" -gt 15 ]; then
			ng "selftest" "stale ${tage}d"
		else
			wrn "selftest" "check selftest.log"
		fi
	else
		wrn "selftest" "no log"
	fi

	# systemd journalのサイズ（大きすぎる場合は整理を促す）
	jline=$(journalctl --disk-usage 2>/dev/null)
	if echo "$jline" | grep -q 'take up'; then
		jsize=$(echo "$jline" | sed -E 's/.*take up ([0-9.]+[GM]).*/\1/')
		jnum=$(echo "$jsize" | tr -d 'GM')
		if echo "$jsize" | grep -q 'G$' && awk -v n="$jnum" 'BEGIN{exit !(n>2)}'; then
			wrn "journal size" "${jsize} (vacuum推奨)"
		else
			ok "journal size" "${jsize:-?}"
		fi
	else
		ok "journal size" "unknown"
	fi

	# 再起動待ち
	[ -f /var/run/reboot-required ] && wrn "reboot required" "pending" || ok "reboot required" "no"
	# 失敗unit
	fu=$(systemctl --failed --no-legend 2>/dev/null | wc -l)
	[ "$fu" -eq 0 ] && ok "failed system units" "$fu" || wrn "failed system units" "$fu"
	uf=$(systemctl --user list-units --state=failed --no-legend --plain 2>/dev/null |
		awk '{print $1}' | grep -E '^(dsh-|cloudflared)' | grep -vc 'dsh-passkey-stack' || true)
	if [ "${uf:-0}" -eq 0 ]; then
		others=$(systemctl --user list-units --state=failed --no-legend --plain 2>/dev/null | grep -vcE '^(dsh-|cloudflared)' || true)
		ok "DSH関連の failed user units" "0 (他 ${others:-0} は対象外)"
	else
		names=$(systemctl --user list-units --state=failed --no-legend --plain 2>/dev/null |
			awk '{print $1}' | grep -E '^(dsh-|cloudflared)' | paste -sd, - | cut -c1-90)
		ng "DSH関連の failed user units" "${uf} (${names})"
	fi
} >"$report" 2>&1

cat "$report"
printf 'SUMMARY: warn=%d fail=%d\n' "$warn" "$fail" | tee -a "$report"
# ローテーション（最大512KB）
if [ -f "$log" ] && [ "$(stat -c %s "$log")" -gt 524288 ]; then tail -n 300 "$log" >"$log.tmp" && mv "$log.tmp" "$log"; fi
cat "$report" >>"$log"
# 通知（fail または WARN 多発時）。通知失敗は健康点検の結果を変えない。
if [ "$fail" -gt 0 ] || [ "$warn" -ge 3 ]; then
	"$HOME/.local/bin/dsh-notify.sh" "DSH health fail=$fail warn=$warn" high \
		"$(grep -E 'FAIL|WARN' "$report" | head -6 | tr '\n' ';' | cut -c1-400)" || true
fi
rm -f "$report"
# 状況ダッシュボード更新（失敗しても健康点検は継続）
if [ "${DSH_DASHBOARD_IN_PROGRESS:-0}" != "1" ] && [ -x "$root/scripts/status-dashboard.sh" ]; then
	DSH_HEALTH_IN_PROGRESS=1 "$root/scripts/status-dashboard.sh" >/dev/null 2>&1 || true
fi

[ "$fail" -eq 0 ] && exit 0 || exit 1
