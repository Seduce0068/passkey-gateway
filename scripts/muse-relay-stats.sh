#!/usr/bin/env bash
# muse-relay の直近 24 時間のリクエスト数とステータス内訳を Cloudflare GraphQL から取得する。
# 秘密の値は出力しない。取得できない場合は理由を 1 行で返し、終了コード 1。
set -uo pipefail

token_file="$HOME/.config/cloudflare/api-token"
[ -r "$token_file" ] || { echo "token missing"; exit 1; }
key=$(tr -d '\n' <"$token_file")

zid=$(curl -sS --max-time 10 -H "Authorization: Bearer $key" \
	"https://api.cloudflare.com/client/v4/zones?name=serpent.pp.ua" |
	jq -r '.result[0].id // empty' 2>/dev/null)
[ -n "$zid" ] || { echo "zone id unavailable"; exit 1; }

now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
start=$(date -u -d '24 hours ago' +%Y-%m-%dT%H:%M:%SZ)

query='query($z:String!,$s:Time!,$e:Time!){viewer{zones(filter:{zoneTag:$z}){httpRequestsAdaptiveGroups(filter:{datetime_geq:$s,datetime_leq:$e,clientRequestHTTPHost:"muse-relay.serpent.pp.ua"},limit:20){count dimensions{edgeResponseStatus}}}}}'
body=$(jq -n --arg q "$query" --arg z "$zid" --arg s "$start" --arg e "$now" \
	'{query:$q, variables:{z:$z, s:$s, e:$e}}')

res=$(curl -sS --max-time 15 -X POST "https://api.cloudflare.com/client/v4/graphql" \
	-H "Authorization: Bearer $key" -H 'Content-Type: application/json' --data "$body")
[ -n "$res" ] || { echo "graphql unreachable"; exit 1; }

printf '%s' "$res" | jq -r '
	[.data.viewer.zones[0].httpRequestsAdaptiveGroups[]?] as $g
	| ($g | map(.count) | add // 0) as $t
	| ([$g[] | select(.dimensions.edgeResponseStatus >= 200 and .dimensions.edgeResponseStatus < 300) | .count] | add // 0) as $ok
	| ([$g[] | select(.dimensions.edgeResponseStatus >= 400 and .dimensions.edgeResponseStatus < 500) | .count] | add // 0) as $c4
	| ([$g[] | select(.dimensions.edgeResponseStatus >= 500) | .count] | add // 0) as $c5
	| "24h total=\($t) 2xx=\($ok) 4xx=\($c4) 5xx=\($c5)"
' 2>/dev/null || { echo "graphql query failed"; exit 1; }
