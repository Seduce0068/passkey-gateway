#!/usr/bin/env bash
# 横断的な設定監査（読み取り専用）。各システムの設定を 1 コマンドで棚卸しする。
# 秘密の値は出力しない（キー名・フラグ・件数のみ）。
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root" || exit 1

issues=0
sec() { printf '\n## %s\n\n' "$1"; }
kv() { printf -- '- %s: %s\n' "$1" "$2"; }
bad() {
	printf -- '- **%s**: %s\n' "$1" "$2"
	issues=$((issues + 1))
}

printf '# 設定監査レポート\n\n生成: %s\n' "$(date -Is)"

sec "Pocket ID"
if ./scripts/pocket-id-api.sh verify >/tmp/ca.pid 2>&1; then
	kv "API" "$(cat /tmp/ca.pid)"
	kv "clients" "$(./scripts/pocket-id-api.sh client-audit 2>/dev/null | tail -1)"
	kv "api keys" "$(./scripts/pocket-id-api.sh api-keys 2>/dev/null | wc -l)"
else
	bad "Pocket ID API" "$(tail -1 /tmp/ca.pid)"
fi
rm -f /tmp/ca.pid
if docker inspect dsh-passkey-register-pocket-id >/dev/null 2>&1; then
	envs=$(docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' dsh-passkey-register-pocket-id 2>/dev/null)
	kv "TRUST_PROXY" "$(printf '%s' "$envs" | sed -n 's/^TRUST_PROXY=//p')"
	kv "signups" "$(printf '%s' "$envs" | sed -n 's/^ALLOW_USER_SIGNUPS=//p')"
	kv "synced passkeys" "$(printf '%s' "$envs" | sed -n 's/^WEBAUTHN_ALLOW_SYNCED_PASSKEYS=//p')"
	kv "audit retention (days)" "$(printf '%s' "$envs" | sed -n 's/^AUDIT_LOG_RETENTION_DAYS=//p')"
else
	bad "Pocket ID container" "not running"
fi

sec "Cloudflare"
if ./scripts/cf-api.sh verify >/tmp/ca.cf 2>&1; then
	kv "token" "$(cat /tmp/ca.cf)"
	tid=$(./scripts/cf-api.sh tunnels 2>/dev/null | awk 'NR==1{print $1}')
	if [ -n "${tid:-}" ]; then
		kv "tunnel" "$tid"
		kv "ingress" "$(./scripts/cf-api.sh ingress "$tid" 2>/dev/null | wc -l) rules"
		./scripts/cf-api.sh ingress "$tid" 2>/dev/null | sed 's/^/  - /'
	else
		bad "Cloudflare tunnel" "not listed"
	fi
	kv "dns records" "$(./scripts/cf-api.sh dns 2>/dev/null | wc -l)"
else
	bad "Cloudflare token" "$(tail -1 /tmp/ca.cf)"
fi
rm -f /tmp/ca.cf
kv "未取得スコープ" "Zone Settings / WAF / Access（トークン未付与。必要なら追加）"

sec "ゲート（Caddy / oauth2-proxy）"
if ./scripts/gate-reload.sh --check >/tmp/ca.gate 2>&1; then
	kv "Caddy" "設定有効・reload 可能"
else
	bad "Caddy" "$(tail -1 /tmp/ca.gate)"
fi
rm -f /tmp/ca.gate
for c in dsh-passkey-login-caddy dsh-passkey-trial-oauth2-proxy-agent-1 dsh-passkey-trial-oauth2-proxy-code-1 dsh-passkey-trial-oauth2-proxy-ha-1; do
	state=$(docker inspect -f '{{.State.Status}}' "$c" 2>/dev/null || echo missing)
	kv "$c" "$state"
	[ "$state" = running ] || bad "$c" "$state"
done
args=$(docker inspect -f '{{range .Config.Cmd}}{{println .}}{{end}}' dsh-passkey-trial-oauth2-proxy-agent-1 2>/dev/null)
kv "oauth2 cookie" "$(printf '%s' "$args" | sed -n 's/^--cookie-name=//p') / $(printf '%s' "$args" | sed -n 's/^--cookie-expire=//p') / samesite=$(printf '%s' "$args" | sed -n 's/^--cookie-samesite=//p')"

sec "Home Assistant"
if docker inspect homeassistant >/dev/null 2>&1; then
	kv "version" "$(docker exec homeassistant cat /config/.HA_VERSION 2>/dev/null)"
	http=$(docker exec homeassistant sh -c 'cat /config/.storage/http' 2>/dev/null)
	kv "use_x_forwarded_for" "$(printf '%s' "$http" | jq -r '.data.stable.use_x_forwarded_for // "unset"' 2>/dev/null)"
	kv "trusted_proxies" "$(printf '%s' "$http" | jq -c '.data.stable.trusted_proxies // []' 2>/dev/null)"
	kv "ip_ban / threshold" "$(printf '%s' "$http" | jq -r '"\(.data.stable.ip_ban_enabled) / \(.data.stable.login_attempts_threshold)"' 2>/dev/null)"
	kv "integrations" "$(docker exec homeassistant sh -c 'grep -o "\"domain\":\"[a-z0-9_]*\"" /config/.storage/core.config_entries 2>/dev/null | wc -l')"
else
	bad "Home Assistant" "not running"
fi

sec "コンテナ"
docker ps --format '{{.Names}}\t{{.Status}}' 2>/dev/null | sed 's/^/  - /'

sec "systemd / ホスト"
failed=$(systemctl --failed --no-legend 2>/dev/null | wc -l)
kv "failed system units" "$failed"
[ "$failed" -eq 0 ] || bad "failed units" "$failed"
kv "dsh timers" "$(systemctl --user list-timers --all --no-pager 2>/dev/null | grep -c 'dsh-')"
kv "kernel" "$(uname -r)"
kv "uptime" "$(uptime -p 2>/dev/null)"
kv "root fs" "$(df -h / | awk 'NR==2{print $4" free ("$5" used)"}')"
ufw=$(sudo -n /usr/local/sbin/dsh-root-helper ufw-status 2>/dev/null)
kv "ufw" "$(printf '%s' "$ufw" | grep -m1 '状態' || echo 'unavailable')"
kv "ufw rules" "$(printf '%s' "$ufw" | grep -c '^\[ ')"
ssh=$(grep -E '^(PermitRootLogin|PasswordAuthentication|PubkeyAuthentication)' /etc/ssh/sshd_config 2>/dev/null | tr '\n' ' ')
kv "sshd" "${ssh:-既定（明示設定なし）}"

sec "監査できない設定（ギャップ）"
kv "Cloudflare Zone Settings / WAF / Access" "トークンに Read を追加すれば取得可能"
kv "HA の API 設定（統合の詳細）" "長期トークンが無いため .storage の生 JSON のみ"
kv "sudoers / pocketid-sudo.conf" "root 専用（helper の collect-sudoers で退避のみ）"

printf '\n== 結果: %s (issues=%d) ==\n' "$([ "$issues" -eq 0 ] && echo OK || echo ATTENTION)" "$issues"
exit 0
