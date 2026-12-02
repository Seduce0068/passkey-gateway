#!/usr/bin/env bash
# DSHパスキーゲート一式を「正しい順序」で起動する。
# 起動順: Pocket ID(register) → 入口Caddy(login) → 試用/本番ゲート(trial)
# 失敗しても既存のDSH(:3080/:3081)には触れない。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
wait_docker() {
	for _ in $(seq 1 60); do
		docker info >/dev/null 2>&1 && return 0
		sleep 2
	done
	return 1
}
wait_http() {
	local url="$1"
	for _ in $(seq 1 60); do
		curl -q --noproxy '*' -fsS --max-time 2 "$url" >/dev/null 2>&1 && return 0
		sleep 2
	done
	return 1
}

# compose up を数回再試行する（一時的なDocker/Pocket ID遅延に耐える）
retry_up() {
	for attempt in 1 2 3; do
		if docker compose "$@" up -d; then
			return 0
		fi
		sleep 5
	done
	return 1
}

# opencode ゲート(:18891)用に、Caddy の必要な Basic 認証情報を生成する。
# opencode service.json は opencode service 起動時に password を含めて書かれる。
# この値はローカルで HTTP Basic 認証を通すためだけに使われ、
# ドキュメントやログには書き込まない。
gen_opencode_auth() {
	local service_json="/home/<user>/.local/state/opencode/service.json"
	local env_file="$root/trial/caddy/caddy.env"
	local tmp
	command -v python3 >/dev/null 2>&1 || return 0  # 未生成でもゲート全体は起動する
	[ -f "$service_json" ] || return 0
	tmp="$(mktemp)" || return 0
	chmod 0600 "$tmp"
	if python3 - "$service_json" "$tmp" <<'PY' 2>/dev/null
import json, base64, sys
src, dst = sys.argv[1], sys.argv[2]
d = json.load(open(src))
pw = d.get('password')
if not pw:
    sys.exit(1)
with open(dst, 'w') as f:
    f.write('OPENCODE_AUTH=Basic %s\n' %
            base64.b64encode(('opencode:%s' % pw).encode()).decode())
PY
	then
		mv "$tmp" "$env_file"
		chmod 0600 "$env_file"
		# caddy コンテナは UID 1000 なので所有者を合わせる。
		chown 1000:1000 "$env_file" 2>/dev/null || true
		echo "opencode auth: generated for gate"
	else
		rm -f "$tmp"
		# opencode が未起動でも compose は env_file を要求するため空プレースホルダーを置く。
		printf 'OPENCODE_AUTH=\n' > "$env_file"
		chmod 0600 "$env_file"
		chown 1000:1000 "$env_file" 2>/dev/null || true
		echo "opencode auth: placeholder generated (opencode not running)" >&2
	fi
}

wait_docker

# 1. 本人確認サービス（Pocket ID）
retry_up -p dsh-passkey-register \
	--project-directory "$root/register" \
	-f "$root/register/compose.register.yaml"
wait_http "http://127.0.0.1:14111/.well-known/openid-configuration"

# opencode ゲート用の Basic 認証情報を env ファイルに事前生成
# （ opencode service が起動していれば ）
gen_opencode_auth

# 2. :8443 と :8445 の入口Caddy
retry_up -p dsh-passkey-login \
	--project-directory "$root/login-entry" \
	-f "$root/login-entry/compose.login.yaml"

# 3. 認証ゲート（oauth2-proxy 2台 + 内部Caddy）
retry_up -p dsh-passkey-trial \
	--project-directory "$root/trial" \
	-f "$root/trial/compose.trial.yaml" \
	-f "$root/trial/compose.trial.override.yaml"

# 4. opencode ゲートの公開（Tailscale 稼働時のみ。撤去後はスキップ）
if systemctl is-active --quiet tailscaled 2>/dev/null; then
	tailscale serve --bg --https=8446 http://127.0.0.1:18891 >/dev/null 2>&1 || true
fi
curl -q --noproxy '*' -s -o /dev/null -w 'opencode gate:  %{http_code}\n' --max-time 5 http://127.0.0.1:18891/ || true

# 5. 起動後の確認（ログに出すだけ。失敗してもDSHは無傷）
curl -q --noproxy '*' -s -o /dev/null -w 'register /setup: %{http_code}\n' --max-time 5 http://127.0.0.1:14443/setup || true
curl -q --noproxy '*' -s -o /dev/null -w 'agent gate:      %{http_code}\n' --max-time 5 http://127.0.0.1:14445/ || true
