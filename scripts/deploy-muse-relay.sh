#!/bin/bash
# muse-relay Worker をデプロイし、カスタムドメインを割り当てる。
# 秘密は Worker の secret_text として保持し、画面には出さない。
set -uo pipefail
key=$(tr -d '\n' < "$HOME/.config/cloudflare/api-token")
acct=$(tr -d '\n' < "$HOME/.config/cloudflare/account-id")
base="https://api.cloudflare.com/client/v4/accounts/${acct}"
worker="muse-relay"
domain="muse-relay.serpent.pp.ua"
zone="serpent.pp.ua"

access_env="$HOME/.config/homeassistant/muse-access.env"
ha_file="$HOME/.config/homeassistant/muse-token"
relay_env="$HOME/.config/homeassistant/muse-relay.env"
src="$(cd "$(dirname "$0")/.." && pwd)/workers/muse-relay/worker.js"

set -a; . "$access_env"; set +a
ha=$(tr -d '\n' < "$ha_file")

if [ -r "$relay_env" ]; then
	set -a; . "$relay_env"; set +a
fi
if [ -z "${RELAY_TOKEN:-}" ]; then
	relay=$(openssl rand -hex 32)
	printf 'RELAY_TOKEN=%s\n' "$relay" >"$relay_env"
	chmod 600 "$relay_env"
	RELAY_TOKEN="$relay"
fi

zid=$(curl -4 -sS -H "Authorization: Bearer $key" "https://api.cloudflare.com/client/v4/zones?name=${zone}" | jq -r '.result[0].id // empty')
[ -n "$zid" ] || { echo "zone id unavailable" >&2; exit 1; }

aw="${ALLOW_WRITE:-true}"
# migrations は Durable Object 導入時に v1→v2 で適用済み。以後は送らない
# （再送するとタグ不一致で 10079 になる）。
meta=$(mktemp)
jq -n --arg r "$RELAY_TOKEN" --arg ci "$CF_ACCESS_CLIENT_ID" --arg cs "$CF_ACCESS_CLIENT_SECRET" \
	--arg h "$ha" --arg aw "$aw" \
	'{main_module:"worker.js", compatibility_date:"2026-11-01",
	  observability:{enabled:true, head_sampling_rate:1},
	  bindings:[
		{type:"durable_object_namespace", name:"RATE_LIMITER", class_name:"RateLimiter"},
		{type:"secret_text", name:"RELAY_TOKEN", text:$r},
		{type:"secret_text", name:"ACCESS_CLIENT_ID", text:$ci},
		{type:"secret_text", name:"ACCESS_CLIENT_SECRET", text:$cs},
		{type:"secret_text", name:"HA_TOKEN", text:$h},
		{type:"plain_text", name:"ALLOW_WRITE", text:$aw}]}' >"$meta"
chmod 600 "$meta"

echo "== deploy worker"
resp=$(curl -4 -sS -X PUT "${base}/workers/scripts/${worker}" \
	-H "Authorization: Bearer $key" \
	-F "metadata=@${meta};type=application/json" \
	-F "worker.js=@${src};filename=worker.js;type=application/javascript+module")
echo "$resp" | jq -c '{success, errors}' 2>/dev/null || echo "$resp" | head -c 300
rm -f "$meta"

echo "== custom domain"
curl -4 -sS -X PUT "${base}/workers/domains" \
	-H "Authorization: Bearer $key" -H 'Content-Type: application/json' \
	--data "$(jq -n --arg z "$zid" --arg h "$domain" --arg s "$worker" \
		'{zone_id:$z, hostname:$h, service:$s, environment:"production"}')" |
	jq -c '{success, errors, hostname: .result.hostname}' 2>/dev/null

echo "relay token stored at $relay_env"
