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

cmd="${1:-verify}"
case "$cmd" in
verify)
	api "${base}/api/users?pagination[limit]=1" |
		jq -r 'if .pagination then "ok total_users=\(.pagination.totalItems)" else "error: \(.error // "unknown")" end'
	;;
users)
	api "${base}/api/users?pagination[limit]=100" |
		jq -r '.data[] | "\(.email)\tadmin=\(.isAdmin)\tdisabled=\(.disabled)"'
	;;
clients)
	api "${base}/api/oidc/clients?pagination[limit]=100" |
		jq -r '.data[] | "\(.id)\t\(.name)\tpublic=\(.isPublic)"'
	;;
api-keys)
	api "${base}/api/api-keys?pagination[limit]=100" |
		jq -r '.data[] | "\(.name)\tcreated=\(.createdAt)\tlastUsed=\(.lastUsedAt // "-")"'
	;;
audit)
	api "${base}/api/audit-logs?pagination[limit]=50" |
		jq -r '.data[] | "\(.createdAt)\t\(.event)\t\(.ipAddress // "-")"'
	;;
config)
	api "${base}/api/application-configuration" | jq .
	;;
*)
	die "usage: $0 {verify|users|clients|api-keys|audit|config}"
	;;
esac
