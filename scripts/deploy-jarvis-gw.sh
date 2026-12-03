#!/bin/bash
# jarvis-gateway 用 MCP 中継（jarvis-gw.serpent.pp.ua）をデプロイする。
# upstream は Access 保護された jarvis-mcp.serpent.pp.ua。
set -uo pipefail

key=$(tr -d '\n' < "$HOME/.config/cloudflare/api-token")
acct=$(tr -d '\n' < "$HOME/.config/cloudflare/account-id")
base="https://api.cloudflare.com/client/v4/accounts/${acct}"
worker="jarvis-gw"
domain="jarvis-gw.serpent.pp.ua"
zone="serpent.pp.ua"
src="$(cd "$(dirname "$0")/.." && pwd)/workers/mcp-gateway/worker.js"
relay_env="$HOME/.config/cloudflare/jarvis-gw.env"
access_env="$HOME/.config/cloudflare/jarvis-mcp-access.env"

if [ -r "$relay_env" ]; then set -a; . "$relay_env"; set +a; fi
if [ -z "${APPROVAL_CODE:-}" ]; then
	APPROVAL_CODE=$(openssl rand -hex 6)
	printf 'APPROVAL_CODE=%s\n' "$APPROVAL_CODE" >>"$relay_env"
fi
if [ -z "${TOKEN_SECRET:-}" ]; then
	TOKEN_SECRET=$(openssl rand -hex 32)
	printf 'TOKEN_SECRET=%s\n' "$TOKEN_SECRET" >>"$relay_env"
fi
chmod 600 "$relay_env"
set -a; . "$access_env"; set +a

tools=$(jq -cn '[
  "filesystem.list","filesystem.read","git.diff","git.status","homeassistant.get_state"]')

headers=$(jq -cn --arg ci "$ACCESS_CLIENT_ID" --arg cs "$ACCESS_CLIENT_SECRET" \
	'{"CF-Access-Client-Id":$ci,"CF-Access-Client-Secret":$cs}')

zid=$(curl -sS -H "Authorization: Bearer $key" "https://api.cloudflare.com/client/v4/zones?name=${zone}" | jq -r '.result[0].id // empty')
[ -n "$zid" ] || { echo "zone id unavailable" >&2; exit 1; }

meta=$(mktemp)
jq -n --arg url "https://jarvis-mcp.serpent.pp.ua/mcp" --arg hd "$headers" --arg tl "$tools" \
	--arg ac "$APPROVAL_CODE" --arg ts "$TOKEN_SECRET" \
	'{main_module:"worker.js", compatibility_date:"2026-11-01",
	  observability:{enabled:true, head_sampling_rate:1},
	  bindings:[
		{type:"durable_object_namespace", name:"RATE_LIMITER", class_name:"RateLimiter"},
		{type:"plain_text", name:"UPSTREAM_URL", text:$url},
		{type:"secret_text", name:"UPSTREAM_HEADERS", text:$hd},
		{type:"plain_text", name:"ALLOWED_TOOLS", text:$tl},
		{type:"secret_text", name:"APPROVAL_CODE", text:$ac},
		{type:"secret_text", name:"TOKEN_SECRET", text:$ts}]}' >"$meta"
chmod 600 "$meta"

echo "== deploy $worker"
curl -sS -X PUT "${base}/workers/scripts/${worker}" \
	-H "Authorization: Bearer $key" \
	-F "metadata=@${meta};type=application/json" \
	-F "worker.js=@${src};filename=worker.js;type=application/javascript+module" |
	jq -c '{success, errors}'
rm -f "$meta"

echo "== custom domain"
curl -sS -X PUT "${base}/workers/domains" \
	-H "Authorization: Bearer $key" -H 'Content-Type: application/json' \
	--data "$(jq -n --arg z "$zid" --arg h "$domain" --arg s "$worker" \
		'{zone_id:$z, hostname:$h, service:$s, environment:"production"}')" |
	jq -c '{success, errors, hostname: .result.hostname}'
