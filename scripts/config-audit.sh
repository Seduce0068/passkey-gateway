#!/usr/bin/env bash
# 横断的な設定監査（読み取り専用）。各システムの設定を 1 コマンドで棚卸しする。
# 秘密の値は出力しない（キー名・フラグ・件数のみ）。
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root" || exit 1

issues=0
# systemd の timer は root で動くため、ユーザー側の設定は $HOME ではなく実ユーザーの
# ホームを参照する（root 実行時のみ切り替える）。
uhome="$HOME"
if [ "$(id -u)" -eq 0 ]; then
	if [ -n "${SUDO_USER:-}" ] && [ -d "/home/${SUDO_USER}" ]; then
		uhome="/home/${SUDO_USER}"
	elif [ -d /home/${USER} ]; then
		uhome="/home/${USER}"
	fi
fi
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
	kv "capabilities" "各 API の可否"
	./scripts/cf-api.sh capabilities 2>/dev/null | sed 's/^/  - /'
else
	bad "Cloudflare token" "$(tail -1 /tmp/ca.cf)"
fi
rm -f /tmp/ca.cf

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
	entries=$(docker exec homeassistant sh -c 'cat /config/.storage/core.config_entries' 2>/dev/null)
	kv "integrations" "$(printf '%s' "$entries" | jq -r '.data.entries | length' 2>/dev/null)"
	kv "disabled integrations" "$(printf '%s' "$entries" | jq -r '[.data.entries[] | select(.disabled_by != null)] | length' 2>/dev/null)"
	kv "domains" "$(printf '%s' "$entries" | jq -r '[.data.entries[].domain] | unique | join(",")' 2>/dev/null | cut -c1-140)"
	auth=$(docker exec homeassistant sh -c 'cat /config/.storage/auth' 2>/dev/null)
	kv "users" "$(printf '%s' "$auth" | jq -r '.data.users | length' 2>/dev/null)"
	kv "refresh tokens" "$(printf '%s' "$auth" | jq -r '.data.refresh_tokens | length' 2>/dev/null)"
	tok="$uhome/.config/homeassistant/muse-token"
	if [ -r "$tok" ]; then
		t=$(tr -d '\n' <"$tok")
		code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 -H "Authorization: Bearer $t" http://127.0.0.1:8123/api/)
		kv "API token (muse)" "configured (HTTP $code)"
	else
		kv "API token (muse)" "not configured"
	fi
	relay="$uhome/.config/homeassistant/muse-relay.env"
	if [ -r "$relay" ]; then
		rt=$(sed -n 's/^RELAY_TOKEN=//p' "$relay")
		rcode=$(curl -s -o /dev/null -w '%{http_code}' --max-time 8 -H "Authorization: Bearer $rt" https://muse-relay.serpent.pp.ua/api/)
		kv "relay (muse)" "configured (HTTP $rcode)"
	else
		kv "relay (muse)" "not configured"
	fi
	stats=$(HOME="$uhome" "$root/scripts/muse-relay-stats.sh" 2>/dev/null)
	[ -n "$stats" ] && kv "relay 24h" "$stats"
else
	bad "Home Assistant" "not running"
fi

sec "AI ハーネス（MCP）"
if [ -r "$uhome/.gemini/config/mcp_config.json" ]; then
	kv "Antigravity MCP" "$(jq -r '.mcpServers | length' "$uhome/.gemini/config/mcp_config.json" 2>/dev/null)"
	kv "Antigravity skills" "$(ls "$uhome/.gemini/config/skills" 2>/dev/null | wc -l)"
else
	bad "Antigravity" "not configured"
fi
if [ -x "$uhome/.local/bin/agy" ]; then
	kv "Antigravity CLI" "$(timeout 5 "$uhome/.local/bin/agy" --version 2>/dev/null | head -1)"
else
	kv "Antigravity CLI" "not installed"
fi
kv "opencode MCP" "$(grep -cE '"(type)": "(remote|local)"' "$uhome/.config/opencode/opencode.jsonc" 2>/dev/null)"
kv "DSH MCP clients" "$(grep -c 'dsh-mcp-client' "$uhome/.dsh/cordis.patch.yml" 2>/dev/null)"
# llm-pi-ai の各モデル input は "text" | "image" のみ許可される (2026-12-10 障害の再発防止)。
# cordis.patch.yml には !!js タグが含まれるため YAML では読まず、llm-pi-ai 行を JSON として解析する。
if [ -r "$uhome/.dsh/cordis.patch.yml" ]; then
	input_audit=$(python3 - "$uhome/.dsh/cordis.patch.yml" <<'PY' 2>&1
import json
import sys

path = sys.argv[1]
allowed = {"text", "image"}
entries = []
for line in open(path, encoding="utf-8"):
    if '"id":"llm-pi-ai"' not in line:
        continue
    text = line.lstrip()
    if text.startswith("- "):
        text = text[2:]
    try:
        entries.append(json.loads(text))
    except Exception as exc:
        print(f"invalid: llm-pi-ai entry parse failed: {exc}")
        sys.exit(1)
if not entries:
    print("invalid: llm-pi-ai entry not found")
    sys.exit(1)

total = 0
with_input = 0
bad = []
for obj in entries:
    providers = obj.get("config", {}).get("providers", {})
    if not isinstance(providers, dict):
        continue
    for provider_name, provider in providers.items():
        if not isinstance(provider, dict):
            continue
        for model in provider.get("models", []) or []:
            total += 1
            inp = model.get("input")
            if inp is None:
                continue
            with_input += 1
            if not isinstance(inp, list) or any(v not in allowed for v in inp):
                bad.append(f"{provider_name}/{model.get('id')} input={inp!r}")
if bad:
    print(f"invalid models={total} with_input={with_input} bad={len(bad)}")
    for item in bad:
        print(f"BAD {item}")
    sys.exit(1)
print(f"valid models={total} with_input={with_input} bad=0")
PY
)
	if [ $? -eq 0 ]; then
		kv "DSH llm-pi-ai input" "$input_audit"
	else
		bad "DSH llm-pi-ai input" "$(printf '%s' "$input_audit" | head -1)"
		printf '%s' "$input_audit" | tail -n +2 | sed 's/^/  - /'
	fi
else
	bad "DSH llm-pi-ai input" "cordis.patch.yml not readable"
fi
kv "Antigravity launcher" "$(grep -c 'ozone-platform=x11' /usr/local/bin/antigravity 2>/dev/null)"

sec "コンテナ"
docker ps --format '{{.Names}}\t{{.Status}}' 2>/dev/null | sed 's/^/  - /'

sec "sudo / pocketid-sudo"
sua=$(sudo -n /usr/local/sbin/dsh-root-helper sudoers-audit 2>/dev/null)
if [ -n "$sua" ]; then
	kv "sudoers" "$(printf '%s' "$sua" | grep -c 'NOPASSWD') NOPASSWD lines"
	printf '%s' "$sua" | grep 'NOPASSWD' | sed 's/^/  - /' | head -10
else
	bad "sudoers" "helper sudoers-audit unavailable"
fi
psa=$(sudo -n /usr/local/sbin/dsh-root-helper pocketid-sudo-audit 2>/dev/null)
kv "pocketid-sudo" "$(printf '%s' "$psa" | tr '\n' ' ')"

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
kv "HA のエンティティ状態 / API" "長期トークン未発行（設定は .storage から読める）"

printf '\n== 結果: %s (issues=%d) ==\n' "$([ "$issues" -eq 0 ] && echo OK || echo ATTENTION)" "$issues"
exit 0
