#!/bin/bash
# pc-bridge-mcp 用 OAuth 2.1 MCP 中継（pc-gw.serpent.pp.ua）を汎用 Worker でデプロイする。
# upstream は Cloudflare Access + X-Bridge-Token 保護された pc-bridge.serpent.pp.ua/mcp。
set -euo pipefail

key=$(tr -d '\n' < "$HOME/.config/cloudflare/api-token")
acct=$(tr -d '\n' < "$HOME/.config/cloudflare/account-id")
base="https://api.cloudflare.com/client/v4/accounts/${acct}"
worker="pc-bridge-gw"
domain="pc-gw.serpent.pp.ua"
zone="serpent.pp.ua"
src="$(cd "$(dirname "$0")/.." && pwd)/workers/mcp-gateway/worker.js"

relay_env="$HOME/.config/cloudflare/pc-bridge-gw.env"
cli_env="$HOME/.config/cloudflare/pc-bridge-cli.env"
access_env="$HOME/.config/cloudflare/pc-bridge-access.env"
bridge_tok_file="$HOME/.config/cloudflare/pc-bridge-token"

touch "$relay_env" "$cli_env"
chmod 600 "$relay_env" "$cli_env"
set -a; . "$relay_env"; set +a
if [ -z "${APPROVAL_CODE:-}" ]; then
	APPROVAL_CODE=$(openssl rand -hex 6)
	printf 'APPROVAL_CODE=%s\n' "$APPROVAL_CODE" >>"$relay_env"
fi
if [ -z "${TOKEN_SECRET:-}" ]; then
	TOKEN_SECRET=$(openssl rand -hex 32)
	printf 'TOKEN_SECRET=%s\n' "$TOKEN_SECRET" >>"$relay_env"
fi
set -a; . "$cli_env"; set +a
if [ -z "${CLI_TOKEN:-}" ]; then
	CLI_TOKEN=$(openssl rand -hex 32)
	printf 'CLI_TOKEN=%s\n' "$CLI_TOKEN" >>"$cli_env"
fi
chmod 600 "$relay_env" "$cli_env"

set -a; . "$access_env"; set +a
bridge_tok=$(tr -d '\n' < "$bridge_tok_file")

tools=$(jq -cn '[
  "hub.get_state","hub.memory_search",
  "pc.system_status","pc.list_dir","pc.read_file","pc.git_status","pc.git_diff",
  "pc.dsh_ask","pc.notify","phone.status","phone.list_files","phone.notify"]')

headers=$(jq -cn --arg ci "$CF_ACCESS_CLIENT_ID" --arg cs "$CF_ACCESS_CLIENT_SECRET" --arg bt "$bridge_tok" \
	'{"CF-Access-Client-Id":$ci,"CF-Access-Client-Secret":$cs,"X-Bridge-Token":$bt}')

zid=$(curl -sS -H "Authorization: Bearer $key" "https://api.cloudflare.com/client/v4/zones?name=${zone}" | jq -r '.result[0].id // empty')
[ -n "$zid" ] || { echo "zone id unavailable" >&2; exit 1; }

# 初回デプロイ時のみ Durable Object の migrations を送る（再送すると 10079）。
settings_code=$(curl -sS -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $key" "${base}/workers/scripts/${worker}/settings")
include_mig=false
if [ "$settings_code" != "200" ]; then
	include_mig=true
fi

meta=$(mktemp)
trap 'rm -f "$meta"' EXIT
jq -n --arg url "https://pc-bridge.serpent.pp.ua/mcp" --arg hd "$headers" --arg tl "$tools" \
	--arg ac "$APPROVAL_CODE" --arg ts "$TOKEN_SECRET" --arg ct "$CLI_TOKEN" --argjson mig "$include_mig" \
	'{main_module:"worker.js", compatibility_date:"2026-11-01",
	  observability:{enabled:true, head_sampling_rate:1},
	  bindings:[
		{type:"durable_object_namespace", name:"RATE_LIMITER", class_name:"RateLimiter"},
		{type:"plain_text", name:"UPSTREAM_URL", text:$url},
		{type:"secret_text", name:"UPSTREAM_HEADERS", text:$hd},
		{type:"plain_text", name:"ALLOWED_TOOLS", text:$tl},
		{type:"secret_text", name:"APPROVAL_CODE", text:$ac},
		{type:"secret_text", name:"TOKEN_SECRET", text:$ts},
		{type:"secret_text", name:"CLI_TOKEN", text:$ct}]}
	 + (if $mig then {migrations:{new_tag:"v1", new_sqlite_classes:["RateLimiter"]}} else {} end)' >"$meta"
chmod 600 "$meta"

echo "== deploy $worker (migrations=$include_mig)"
curl -sS -X PUT "${base}/workers/scripts/${worker}" \
	-H "Authorization: Bearer $key" \
	-F "metadata=@${meta};type=application/json" \
	-F "worker.js=@${src};filename=worker.js;type=application/javascript+module" |
	jq -c '{success, errors}'

echo "== custom domain"
curl -sS -X PUT "${base}/workers/domains" \
	-H "Authorization: Bearer $key" -H 'Content-Type: application/json' \
	--data "$(jq -n --arg z "$zid" --arg h "$domain" --arg s "$worker" \
		'{zone_id:$z, hostname:$h, service:$s, environment:"production"}')" |
	jq -c '{success, errors, hostname: .result.hostname}'
