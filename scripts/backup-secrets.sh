#!/usr/bin/env bash
# ゲート復元に必要な秘密だけを 1 つの tar にまとめ、GPG の公開鍵で暗号化する。
# 秘密鍵はホストに置かない（~/.config/dsh-backup/recipient の公開鍵のみ）。
#
# 使い方: scripts/backup-secrets.sh <出力パス>
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cfg="${XDG_CONFIG_HOME:-$HOME/.config}/dsh-backup"
recipient_file="$cfg/recipient"
out="${1:-}"
[ -n "$out" ] || {
	echo "usage: $0 <output.gpg>" >&2
	exit 2
}
[ -r "$recipient_file" ] || {
	echo "backup-secrets: recipient not configured ($recipient_file)" >&2
	exit 3
}
fpr=$(tr -d '\n' <"$recipient_file")
command -v gpg >/dev/null || {
	echo "backup-secrets: gpg not found" >&2
	exit 3
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
bundle="$tmp/bundle"
mkdir -p "$bundle"
chmod 700 "$bundle"

add() {
	local src="$1" name="$2"
	[ -r "$src" ] || {
		echo "backup-secrets: missing $src" >&2
		return 1
	}
	cp -p "$src" "$bundle/$name"
}

add "$root/register/pocket-id.env" "pocket-id.env" || true
add "$root/trial/oauth2-proxy/oauth2-proxy.env" "oauth2-proxy.env" || true
add "$HOME/.cloudflared/config.yml" "cloudflared-config.yml" || true
add "$HOME/.config/dsh-notify.env" "dsh-notify.env" || true

cat >"$bundle/README.txt" <<'EOF'
DSH gate secrets (restore bundle)
- pocket-id.env        : ENCRYPTION_KEY（Pocket ID DB の復号に必須）
- oauth2-proxy.env     : CLIENT_SECRET / COOKIE_SECRET
- cloudflared-config.yml : Tunnel token
- dsh-notify.env       : ntfy の URL/トピック
復号: gpg -d secrets.tar.gz.gpg | tar -xz
EOF

tar -C "$bundle" -czf "$tmp/secrets.tar.gz" .
gpg --batch --yes --trust-model always -e -r "$fpr" -o "$out" "$tmp/secrets.tar.gz"
chmod 600 "$out"
echo "backup-secrets: wrote $out ($(stat -c %s "$out") bytes)"
