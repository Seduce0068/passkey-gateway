#!/bin/bash
# HA 用 MCP 中継（mcp.serpent.pp.ua）を汎用 Worker でデプロイする。
set -uo pipefail

key=$(tr -d '\n' < "$HOME/.config/cloudflare/api-token")
acct=$(tr -d '\n' < "$HOME/.config/cloudflare/account-id")
base="https://api.cloudflare.com/client/v4/accounts/${acct}"
worker="mcp-relay"
domain="mcp.serpent.pp.ua"
zone="serpent.pp.ua"
src="$(cd "$(dirname "$0")/.." && pwd)/workers/mcp-gateway/worker.js"

ha_file="$HOME/.config/homeassistant/muse-token"
access_env="$HOME/.config/homeassistant/muse-access.env"
relay_env="$HOME/.config/cloudflare/mcp-relay.env"

set -a; . "$access_env"; set +a
ha=$(tr -d '\n' < "$ha_file")
set -a; . "$relay_env"; set +a
[ -n "${APPROVAL_CODE:-}" ] || { echo "APPROVAL_CODE missing" >&2; exit 1; }
[ -n "${TOKEN_SECRET:-}" ] || { echo "TOKEN_SECRET missing" >&2; exit 1; }

tools=$(jq -cn '[
  "homeassistant__GetLiveContext","llm__GetDateTime","todo__get_items",
  "automation__list_automations","automation__get_config",
  "blueprint__list_blueprints","blueprint__get_blueprint",
  "config__search_integrations","config__get_core_config","config__get_entity_settings",
  "history__get_history","history__search_statistics",
  "homeassistant__render_template","homeassistant__search_actions",
  "repairs__get_issues","scene__list_scenes","scene__get_config",
  "script__list_scripts","script__get_config","search__search",
  "system_health__get_system_info","system_log__get_entries",
  "trace__list_traces","trace__get_trace",
  "intent__HassTurnOn","intent__HassTurnOff","light__HassLightSet",
  "climate__HassClimateSetTemperature","fan__HassFanSetSpeed"]')

headers=$(jq -cn --arg h "$ha" --arg ci "$CF_ACCESS_CLIENT_ID" --arg cs "$CF_ACCESS_CLIENT_SECRET" \
	'{Authorization:("Bearer "+$h),"CF-Access-Client-Id":$ci,"CF-Access-Client-Secret":$cs}')

zid=$(curl -sS -H "Authorization: Bearer $key" "https://api.cloudflare.com/client/v4/zones?name=${zone}" | jq -r '.result[0].id // empty')
[ -n "$zid" ] || { echo "zone id unavailable" >&2; exit 1; }

meta=$(mktemp)
jq -n --arg url "https://ha-api.serpent.pp.ua/api/mcp" --arg hd "$headers" --arg tl "$tools" \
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
