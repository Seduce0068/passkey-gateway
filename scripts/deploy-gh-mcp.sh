#!/bin/bash
# GitHub 用 MCP 中継（gh-mcp.serpent.pp.ua）をデプロイする。
set -uo pipefail

key=$(tr -d '\n' < "$HOME/.config/cloudflare/api-token")
acct=$(tr -d '\n' < "$HOME/.config/cloudflare/account-id")
base="https://api.cloudflare.com/client/v4/accounts/${acct}"
worker="gh-mcp"
domain="gh-mcp.serpent.pp.ua"
zone="serpent.pp.ua"
src="$(cd "$(dirname "$0")/.." && pwd)/workers/mcp-gateway/worker.js"
relay_env="$HOME/.config/cloudflare/gh-mcp.env"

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
if [ -z "${GH_TOKEN:-}" ]; then
	GH_TOKEN=$(gh auth token)
	printf 'GH_TOKEN=%s\n' "$GH_TOKEN" >>"$relay_env"
fi
chmod 600 "$relay_env"

tools=$(jq -cn '[
  "get_commit","get_file_contents","get_label","get_latest_release","get_release_by_tag","get_tag",
  "issue_read","list_branches","list_commits","list_issue_fields","list_issue_types",
  "list_issues","list_pull_requests","list_releases","list_repository_collaborators","list_tags",
  "pull_request_read","search_code","search_commits","search_issues","search_pull_requests",
  "search_repositories"]')

headers=$(jq -cn --arg t "$GH_TOKEN" '{Authorization:("Bearer "+$t),"X-MCP-Toolsets":"repos,pull_requests,issues"}')

zid=$(curl -sS -H "Authorization: Bearer $key" "https://api.cloudflare.com/client/v4/zones?name=${zone}" | jq -r '.result[0].id // empty')
[ -n "$zid" ] || { echo "zone id unavailable" >&2; exit 1; }

meta=$(mktemp)
jq -n --arg url "https://api.githubcopilot.com/mcp/" --arg hd "$headers" --arg tl "$tools" \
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
