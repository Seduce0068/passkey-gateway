#!/usr/bin/env bash
# Publish the DSH launch token that Caddy injects into "/".
# The token exists only in the dsh-web-agentrouter startup line, so this reads
# the newest one. An empty or malformed extraction keeps the previous file:
# Caddy injects whatever is here, and a bad value makes DSH reject the launch
# (the "Connect to this Host" screen) even for an authenticated browser.
set -uo pipefail

UNIT="${DSH_TOKEN_UNIT:-dsh-web-agentrouter}"
OUT="${DSH_TOKEN_FILE:-/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway/trial/caddy/dsh-token.txt}"

# 現プロセスの起動以降の行だけを見る（再起動直後に旧トークンを拾わない）
start=$(systemctl --user show -p ExecMainStartTimestamp --value "$UNIT" 2>/dev/null)
since=""
if [ -n "$start" ]; then
	since=$(date -d "$start" -Iseconds 2>/dev/null || true)
fi
if [ -n "$since" ]; then
	line=$(journalctl --user -u "$UNIT" --since "$since" --no-pager -o cat --grep 'dsh web:' -n 1 2>/dev/null | tail -1)
else
	line=$(journalctl --user -u "$UNIT" --no-pager -o cat --grep 'dsh web:' -n 1 2>/dev/null | tail -1)
fi
if [ -z "$line" ]; then
	printf 'no launch line for %s yet; keeping the previous token\n' "$UNIT" >&2
	exit 0
fi

token=${line##*token=}
token=${token%%[[:space:]]*}

# DSH tokens are URL-safe. Reject anything else instead of publishing garbage,
# and never publish an empty value.
case "$token" in
	'' | *[!A-Za-z0-9._~-]*)
		printf 'extracted token failed validation; keeping the previous token\n' >&2
		exit 0
		;;
esac
if [ "${#token}" -lt 16 ]; then
	printf 'extracted token is implausibly short; keeping the previous token\n' >&2
	exit 0
fi

# Publish in place, never by rename. The Caddy container bind-mounts this exact
# path, and a bind mount pins the inode it resolved when the container started:
# `mv` would swap in a new inode that the container never sees, so it would keep
# serving a stale token forever (observed 2026-12-01: container served a token
# from two days earlier). Truncating and rewriting keeps the inode stable.
if [ ! -e "$OUT" ]; then
	printf 'token file %s is missing; create it once so the bind mount can see it\n' "$OUT" >&2
	exit 1
fi
# A single small write: the value is ~40 bytes, so the truncate/write window is
# negligible and no reader observes a half-written token.
if ! printf '%s\n' "$token" >"$OUT"; then
	printf 'writing %s failed\n' "$OUT" >&2
	exit 1
fi
chmod 600 "$OUT" 2>/dev/null || printf 'chmod 600 %s failed\n' "$OUT" >&2

printf 'token published: %d chars, inode=%s, sha256=%.12s\n' \
	"${#token}" "$(stat -c %i "$OUT")" "$(sha256sum "$OUT" | cut -d' ' -f1)"
