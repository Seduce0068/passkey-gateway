#!/usr/bin/env bash
# Cloudflare API の最小操作（Tunnel ingress / DNS の確認・追加）。
#
# 既定は 1 本のトークン（読み取り+書き込み）: ~/.config/cloudflare/api-token
#   Zone: Zone Read / DNS Edit, Account: Cloudflare Tunnel Edit
# 分離したい場合のみ ~/.config/cloudflare/api-token-write を置くと書き込みで優先される。
# 環境変数 CLOUDFLARE_API_TOKEN / CLOUDFLARE_WRITE_TOKEN があればそちらを優先。
set -euo pipefail

zone_name="${CF_ZONE:-serpent.pp.ua}"
read_file="${CLOUDFLARE_TOKEN_FILE:-$HOME/.config/cloudflare/api-token}"
write_file="${CLOUDFLARE_WRITE_TOKEN_FILE:-$HOME/.config/cloudflare/api-token-write}"

read_token="${CLOUDFLARE_API_TOKEN:-}"
[ -z "$read_token" ] && [ -r "$read_file" ] && read_token=$(tr -d '\n' <"$read_file")
write_token="${CLOUDFLARE_WRITE_TOKEN:-}"
[ -z "$write_token" ] && [ -r "$write_file" ] && write_token=$(tr -d '\n' <"$write_file")

die() {
	echo "cf-api: $*" >&2
	exit 1
}
[ -n "$read_token" ] || die "read token not found ($read_file or CLOUDFLARE_API_TOKEN)"

api_read() {
	curl -sS --max-time 20 -H "Authorization: Bearer $read_token" \
		-H 'Content-Type: application/json' "$@"
}
api_write() {
	# 書き込み専用トークンがあればそれを使い、無ければ共通トークンで実行する。
	local t="${write_token:-$read_token}"
	[ -n "$t" ] || die "token not configured"
	curl -sS --max-time 20 -H "Authorization: Bearer $t" \
		-H 'Content-Type: application/json' "$@"
}

zone_id() {
	api_read "https://api.cloudflare.com/client/v4/zones?name=${zone_name}" |
		jq -r 'if .success then .result[0].id // empty else empty end'
}
account_id() {
	# トークンに Account 読み取りが無い場合は CF_ACCOUNT_ID か
	# ~/.config/cloudflare/account-id（非秘密）を使う。
	if [ -n "${CF_ACCOUNT_ID:-}" ]; then
		printf '%s' "${CF_ACCOUNT_ID}"
		return 0
	fi
	if [ -r "$HOME/.config/cloudflare/account-id" ]; then
		tr -d '\n' <"$HOME/.config/cloudflare/account-id"
		return 0
	fi
	api_read "https://api.cloudflare.com/client/v4/accounts" |
		jq -r '.result[0].id // empty'
}

cmd="${1:-verify}"
case "$cmd" in
verify)
	api_read https://api.cloudflare.com/client/v4/user/tokens/verify |
		jq -r '"read: success=\(.success) status=\(.result.status)"'
	;;
verify-write)
	t="${write_token:-$read_token}"
	[ -n "$t" ] || die "token not configured"
	curl -sS --max-time 20 -H "Authorization: Bearer $t" \
		https://api.cloudflare.com/client/v4/user/tokens/verify |
		jq -r '"write: success=\(.success) status=\(.result.status)"'
	;;
zone)
	zone_id
	;;
tunnels)
	acct=$(account_id)
	[ -n "$acct" ] || die "account id unavailable (set CF_ACCOUNT_ID)"
	api_read "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel" |
		jq -r '.result[] | "\(.id)\t\(.name)\t\(.status)"'
	;;
ingress)
	tunnel_id="${2:-}"
	[ -n "$tunnel_id" ] || die "usage: $0 ingress <tunnel-id>"
	acct=$(account_id)
	[ -n "$acct" ] || die "account id unavailable (set CF_ACCOUNT_ID)"
	api_read "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel/${tunnel_id}/configurations" |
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
	[ -n "$acct" ] || die "account id unavailable (set CF_ACCOUNT_ID)"
	cfg=$(api_read "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel/${tunnel_id}/configurations")
	if echo "$cfg" | jq -e --arg h "$host" '.result.config.ingress[] | select(.hostname == $h)' >/dev/null; then
		echo "already present: $host"
		exit 0
	fi
	body=$(echo "$cfg" | jq --arg h "$host" --arg s "$svc" \
		'{config: (.result.config | .ingress = (.ingress[:-1] + [{hostname: $h, service: $s}] + [.ingress[-1]]))}')
	if [ "$apply" -ne 1 ]; then
		echo "DRY-RUN (add --apply to PUT; requires write token):"
		echo "$body" | jq .
		exit 0
	fi
	api_write -X PUT "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel/${tunnel_id}/configurations" \
		--data "$body" | jq -r '"success=\(.success)"'
	;;
capabilities)
	zid=$(zone_id)
	acct=$(account_id)
	probe() {
		local label="$1" url="$2" code
		code=$(api_read -o /dev/null -w '%{http_code}' "$url")
		printf '%-28s %s\n' "$label" "$([ "$code" = 200 ] && echo OK || echo "DENIED ($code)")"
	}
	probe "zone read" "https://api.cloudflare.com/client/v4/zones?name=${zone_name}"
	[ -n "$zid" ] && probe "dns read" "https://api.cloudflare.com/client/v4/zones/${zid}/dns_records?per_page=1"
	[ -n "$zid" ] && probe "zone settings read" "https://api.cloudflare.com/client/v4/zones/${zid}/settings"
	[ -n "$zid" ] && probe "zone waf read" "https://api.cloudflare.com/client/v4/zones/${zid}/rulesets?per_page=1"
	[ -n "$acct" ] && probe "tunnel read" "https://api.cloudflare.com/client/v4/accounts/${acct}/cfd_tunnel"
	[ -n "$acct" ] && probe "account settings read" "https://api.cloudflare.com/client/v4/accounts"
	[ -n "$acct" ] && probe "access apps read" "https://api.cloudflare.com/client/v4/accounts/${acct}/access/apps"
	;;
dns-add)
	# 使い方: dns-add <name> <target> [--apply]  （CNAME, proxied）
	name="${2:-}"
	target="${3:-}"
	apply=0
	[ "${4:-}" = "--apply" ] && apply=1
	[ -n "$name" ] && [ -n "$target" ] || die "usage: $0 dns-add <name> <target> [--apply]"
	zid=$(zone_id)
	[ -n "$zid" ] || die "zone id unavailable"
	if [ "$apply" -ne 1 ]; then
		echo "DRY-RUN: CNAME $name.$zone_name -> $target (proxied)"
		exit 0
	fi
	api_write -X POST "https://api.cloudflare.com/client/v4/zones/${zid}/dns_records" \
		--data "$(jq -n --arg n "$name" --arg t "$target" --arg z "$zone_name" \
			'{type:"CNAME", name:($n+"."+$z), content:$t, proxied:true}')" |
		jq -r 'if .success then "created \(.result.name) -> \(.result.content)" else "error: \(.errors[0].message)" end'
	;;
dns)
	zid=$(zone_id)
	[ -n "$zid" ] || die "zone id unavailable"
	api_read "https://api.cloudflare.com/client/v4/zones/${zid}/dns_records?per_page=100" |
		jq -r '.result[] | "\(.type)\t\(.name)\t\(.content)"'
	;;
*)
	die "usage: $0 {verify|verify-write|capabilities|zone|tunnels|ingress <id>|ingress-add <id> <host> <svc> [--apply]|dns|dns-add <name> <target> [--apply]}"
	;;
esac
