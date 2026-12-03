#!/usr/bin/env bash
# Cloudflare API の最小操作（Tunnel ingress の確認・追加）。
# トークンは ~/.config/cloudflare/api-token（0600）か CLOUDFLARE_API_TOKEN から読む。
#
# 必要スコープ:
#   Zone   -> DNS          -> Edit   (serpent.pp.ua)
#   Zone   -> Zone         -> Read
#   Account-> Cloudflare Tunnel -> Edit
set -euo pipefail

zone_name="${CF_ZONE:-serpent.pp.ua}"
token_file="${CLOUDFLARE_TOKEN_FILE:-$HOME/.config/cloudflare/api-token}"
token="${CLOUDFLARE_API_TOKEN:-}"
if [ -z "$token" ] && [ -r "$token_file" ]; then
	token=$(tr -d '\n' <"$token_file")
fi
die() {
	echo "cf-api: $*" >&2
	exit 1
}
[ -n "$token" ] || die "token not found ($token_file or CLOUDFLARE_API_TOKEN)"

api() { curl -sS --max-time 20 -H "Authorization: Bearer $token" -H 'Content-Type: application/json' "$@"; }

zone_id() {
	api "https://api.cloudflare.com/client/v4/zones?name=${zone_name}" |
		jq -r 'if .success then .result[0].id // empty else empty end'
}
account_id() {
	# トークンに Account 読み取りが無い場合は CF_ACCOUNT_ID を環境変数で渡す。
	if [ -n "${CF_ACCOUNT_ID:-}" ]; then
		printf '%s' "${CF_ACCOUNT_ID}"
		return 0
	fi
	api "https://api.cloudflare.com/client/v4/accounts" |
		jq -r '.result[0].id // empty'
}

cmd="${1:-verify}"
case "$cmd" in
verify)
	api https://api.cloudflare.com/client/v4/user/tokens/verify |
		jq -r '"success=\(.success) status=\(.result.status)"'
	;;
zone)
	zone_id
	;;
tunnels)
	acct=$(account_id)
	[ -n "$acct" ] || die "account id unavailable"
	api "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel" |
		jq -r '.result[] | "\(.id)\t\(.name)\t\(.status)"'
	;;
ingress)
	tunnel_id="${2:-}"
	[ -n "$tunnel_id" ] || die "usage: $0 ingress <tunnel-id>"
	acct=$(account_id)
	api "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel/${tunnel_id}/configurations" |
		jq -r '.result.config.ingress[] | "\(.hostname // "*")\t\(.service)"'
	;;
ingress-add)
	tunnel_id="${2:-}"
	host="${3:-}"
	svc="${4:-}"
	apply=0
	[ "${5:-}" = "--apply" ] && apply=1
	[ -n "$tunnel_id" ] && [ -n "$host" ] && [ -n "$svc" ] ||
		die "usage: $0 ingress-add <tunnel-id> <hostname> <service> [--apply]"
	acct=$(account_id)
	cfg=$(api "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel/${tunnel_id}/configurations")
	if echo "$cfg" | jq -e --arg h "$host" '.result.config.ingress[] | select(.hostname == $h)' >/dev/null; then
		echo "already present: $host"
		exit 0
	fi
	body=$(echo "$cfg" | jq --arg h "$host" --arg s "$svc" \
		'{config: (.result.config | .ingress = (.ingress[:-1] + [{hostname: $h, service: $s}] + [.ingress[-1]]))}')
	if [ "$apply" -ne 1 ]; then
		echo "DRY-RUN (add --apply to PUT):"
		echo "$body" | jq .
		exit 0
	fi
	api -X PUT "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel/${tunnel_id}/configurations" \
		--data "$body" | jq -r '"success=\(.success)"'
	;;
dns)
	zid=$(zone_id)
	[ -n "$zid" ] || die "zone id unavailable"
	api "https://api.cloudflare.com/client/v4/zones/${zid}/dns_records?per_page=100" |
		jq -r '.result[] | "\(.type)\t\(.name)\t\(.content)"'
	;;
*)
	die "usage: $0 {verify|zone|tunnels|ingress <id>|ingress-add <id> <host> <svc> [--apply]|dns}"
	;;
esac
