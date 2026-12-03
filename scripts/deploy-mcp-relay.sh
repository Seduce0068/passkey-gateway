#!/bin/bash
# mcp-relay Worker をデプロイし、mcp.serpent.pp.ua を割り当てる。
set -uo pipefail

key=$(tr -d '\n' < "$HOME/.config/cloudflare/api-token")
acct=$(tr -d '\n' < "$HOME/.config/cloudflare/account-id")
base="https://api.cloudflare.com/client/v4/accounts/${acct}"
worker="mcp-relay"
domain="mcp.serpent.pp.ua"
zone="serpent.pp.ua"
src="$(cd "$(dirname "$0")/.." && pwd)/workers/mcp-relay/worker.js"

ha_file="$HOME/.config/homeassistant/muse-token"
access_env="$HOME/.config/homeassistant/muse-access.env"
relay_env="$HOME/.config/cloudflare/mcp-relay.env"

set -a; . "$access_env"; set +a
ha=$(tr -d '\n' < "$ha_file")

if [ -r "$relay_env" ]; then
	set -a; . "$relay_env"; set +a
fi
if [ -z "${APPROVAL_CODE:-}" ]; then
	APPROVAL_CODE=$(openssl rand -hex 6)
	printf 'APPROVAL_CODE=%s\n' "$APPROVAL_CODE" >>"$relay_env"
fi
if [ -z "${TOKEN_SECRET:-}" ]; then
	TOKEN_SECRET=$(openssl rand -hex 32)
	printf 'TOKEN_SECRET=%s\n' "$TOKEN_SECRET" >>"$relay_env"
fi
chmod 600 "$relay_env"

zid=$(curl -sS -H "Authorization: Bearer $key" "https://api.cloudflare.com/client/v4/zones?name=${zone}" | jq -r '.result[0].id // empty')
[ -n "$zid" ] || { echo "zone id unavailable" >&2; exit 1; }

meta=$(mktemp)
jq -n --arg ha "$ha" --arg ci "$CF_ACCESS_CLIENT_ID" --arg cs "$CF_ACCESS_CLIENT_SECRET" \
	--arg ac "$APPROVAL_CODE" --arg ts "$TOKEN_SECRET" \
	'{main_module:"worker.js", compatibility_date:"2026-11-01",
	  observability:{enabled:true, head_sampling_rate:1},
	  bindings:[
		{type:"durable_object_namespace", name:"RATE_LIMITER", class_name:"RateLimiter"},
		{type:"secret_text", name:"HA_TOKEN", text:$ha},
		{type:"secret_text", name:"ACCESS_CLIENT_ID", text:$ci},
		{type:"secret_text", name:"ACCESS_CLIENT_SECRET", text:$cs},
		{type:"secret_text", name:"APPROVAL_CODE", text:$ac},
		{type:"secret_text", name:"TOKEN_SECRET", text:$ts},
		{type:"plain_text", name:"UPSTREAM", text:"https://ha-api.serpent.pp.ua"}]}' >"$meta"
chmod 600 "$meta"

echo "== deploy worker"
resp=$(curl -sS -X PUT "${base}/workers/scripts/${worker}" \
	-H "Authorization: Bearer $key" \
	-F "metadata=@${meta};type=application/json" \
	-F "worker.js=@${src};filename=worker.js;type=application/javascript+module")
echo "$resp" | jq -c '{success, errors}' 2>/dev/null || echo "$resp" | head -c 300
rm -f "$meta"

echo "== custom domain"
curl -sS -X PUT "${base}/workers/domains" \
	-H "Authorization: Bearer $key" -H 'Content-Type: application/json' \
	--data "$(jq -n --arg z "$zid" --arg h "$domain" --arg s "$worker" \
		'{zone_id:$z, hostname:$h, service:$s, environment:"production"}')" |
	jq -c '{success, errors, hostname: .result.hostname}' 2>/dev/null

echo "relay env: $relay_env"
