#!/usr/bin/env bash
# Pocket ID 管理 API の最小操作。キーは ~/.config/pocket-id/api-key（0600）
# または POCKET_ID_API_KEY から読む。
#
# キーは Administration -> API Keys で作成（作成者 admin の権限で動作）。
# ヘッダは X-API-KEY。一覧は pagination[page]/pagination[limit] を受ける。
set -euo pipefail

base="${POCKET_ID_URL:-https://id.serpent.pp.ua}"
key_file="${POCKET_ID_KEY_FILE:-$HOME/.config/pocket-id/api-key}"
key="${POCKET_ID_API_KEY:-}"
if [ -z "$key" ] && [ -r "$key_file" ]; then
	key=$(tr -d '\n' <"$key_file")
fi
die() {
	echo "pocket-id-api: $*" >&2
	exit 1
}
[ -n "$key" ] || die "API key not found ($key_file or POCKET_ID_API_KEY)"

api() { curl -g -sS --max-time 20 -H "X-API-KEY: $key" "$@"; }

# 非 2xx を明示的に失敗させる（jq が無言で空を返すのを防ぐ）
fetch() {
	local tmp code
	tmp=$(mktemp)
	code=$(api -o "$tmp" -w '%{http_code}' "$1" || echo 000)
	if [ "$code" != "200" ]; then
		echo "pocket-id-api: HTTP $code $(jq -r '.code // .error // ""' "$tmp" 2>/dev/null)" >&2
		rm -f "$tmp"
		return 1
	fi
	cat "$tmp"
	rm -f "$tmp"
}

cmd="${1:-verify}"
case "$cmd" in
verify)
	fetch "${base}/api/users?pagination[limit]=1" |
		jq -r 'if .pagination then "ok total_users=\(.pagination.totalItems)" else "error: \(.error // "unknown")" end'
	;;
users)
	fetch "${base}/api/users?pagination[limit]=100" |
		jq -r '.data[] | "\(.email)\tadmin=\(.isAdmin)\tdisabled=\(.disabled)"'
	;;
clients)
	fetch "${base}/api/oidc/clients?pagination[limit]=100" |
		jq -r '.data[] | "\(.id)\t\(.name)\tpublic=\(.isPublic)\tpkce=\(.pkceEnabled)"'
	;;
# OIDC クライアントのセキュリティ設定を監査する（読み取りのみ）。
client-audit)
	out=$(fetch "${base}/api/oidc/clients?pagination[limit]=100")
	printf '%-38s %-14s %-6s %-6s %-4s %-4s %-4s\n' "id" "name" "public" "pkce" "par" "reau" "skip"
	high=0
	while IFS=$'\t' read -r id name is_public pkce par reauth skip cbs; do
		printf '%-38s %-14.14s %-6s %-6s %-4s %-4s %-4s\n' \
			"$id" "$name" "$is_public" "$pkce" "$par" "$reauth" "$skip"
		if [ "$is_public" = "true" ] && [ "$pkce" = "false" ]; then
			echo "HIGH: $name is public without PKCE"; high=1
		fi
		if [ "$par" = "true" ]; then
			echo "HIGH: $name requires PAR (oauth2-proxy is incompatible)"; high=1
		fi
		case "$cbs" in
		*'"http://'*)
			if ! echo "$cbs" | grep -q 'http://127\.0\.0\.1\|http://localhost'; then
				echo "HIGH: $name has a non-local http:// callback"; high=1
			fi
			;;
		esac
	done < <(echo "$out" | jq -r '.data[] | [.id, .name, (.isPublic|tostring), (.pkceEnabled|tostring), (.requiresPushedAuthorizationRequests|tostring), (.requiresReauthentication|tostring), (.skipConsent|tostring), (.callbackUrls|tostring)] | @tsv')
	[ "$high" -eq 0 ] && echo "result: OK" || echo "result: HIGH findings"
	exit "$high"
	;;
api-keys)
	fetch "${base}/api/api-keys?pagination[limit]=100" |
		jq -r '.data[] | "\(.name)\tcreated=\(.createdAt)\tlastUsed=\(.lastUsedAt // "-")\texpires=\(.expiresAt)"'
	;;
audit)
	fetch "${base}/api/audit-logs/all?pagination[limit]=50&sort[column]=createdAt&sort[direction]=desc" |
		jq -r '.data[] | "\(.createdAt)\t\(.event)\t\(.ipAddress // "-")"'
	;;
config)
	fetch "${base}/api/application-configuration/all" | jq .
	;;
*)
	die "usage: $0 {verify|users|clients|client-audit|api-keys|audit|config}"
	;;
esac
