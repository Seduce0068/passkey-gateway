#!/usr/bin/env bash
# code ホスト専用の OIDC クライアントへ切り替える（引数: CLIENT_ID CLIENT_SECRET）
# 事前に Pocket ID でクライアントを作成し、callback に
#   https://code.serpent.pp.ua/oauth2/callback
# を登録しておくこと。秘密はファイルにのみ書き、標準出力には出さない。
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
envf="$root/trial/oauth2-proxy/oauth2-proxy-code.env"

[ $# -eq 2 ] || { echo "usage: $0 <client_id> <client_secret>" >&2; exit 2; }
id="$1"; secret="$2"
[ -n "$id" ] && [ -n "$secret" ] || { echo "ERROR: 空の値があります" >&2; exit 2; }

umask 077
cat > "$envf" <<EOF
OAUTH2_PROXY_CLIENT_ID=$id
OAUTH2_PROXY_CLIENT_SECRET=$secret
OAUTH2_PROXY_COOKIE_SECRET=$(openssl rand -base64 32 | tr -d '\n')
EOF
chmod 600 "$envf"
echo "作成: $envf (0600)" >&2

python3 - "$root" <<'PY'
import sys, re
root=sys.argv[1]; p=f"{root}/trial/compose.trial.yaml"
s=open(p).read()
i=s.find('  oauth2-proxy-code:'); j=s.find('\n  caddy:', i)
block=s[i:j]
if 'oauth2-proxy-code.env' not in block:
    block=block.replace('env_file: ["./oauth2-proxy/oauth2-proxy.env"]',
                        'env_file: ["./oauth2-proxy/oauth2-proxy-code.env"]')
    s=s[:i]+block+s[j:]
    open(p,'w').write(s)
    print('compose: dedicated env for code proxy')
PY

cd "$root/trial"
docker compose -f compose.trial.yaml -f compose.trial.override.yaml up -d oauth2-proxy-code
sleep 5
docker inspect dsh-passkey-trial-oauth2-proxy-code-1 --format '{{.Config.Env}}' >/dev/null 2>&1 || true
echo "切替完了。https://code.serpent.pp.ua/ でパスキーログインを確認してください。" >&2
