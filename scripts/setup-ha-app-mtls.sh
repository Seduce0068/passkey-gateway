#!/usr/bin/env bash
# ha-app.serpent.pp.ua 向け Cloudflare mTLS（Android Companion App 専用）を構築する。
# 秘密鍵・CSR・P12 パスワードは stdout に出力せず、0600 で ~/.config/cloudflare/ha-app-mtls/ に保存する。
# 証明書発行・Hostname Association・WAF Block の全てが成功するまで DNS/Tunnel は公開しない（fail-closed）。
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CF_API="${SCRIPT_DIR}/cf-api.sh"

ZONE_ID="${CF_ZONE_ID:-eaea9d40b78d6b255929e78855e6b078}"
TUNNEL_ID="${CF_TUNNEL_ID:-9d97b864-8d07-4b6f-a467-d6e48ae5730d}"
HOST="ha-app.serpent.pp.ua"
SUB="ha-app"
TARGET="http://127.0.0.1:8123"
MTLS_DIR="${HOME}/.config/cloudflare/ha-app-mtls"
TOK_FILE="${CLOUDFLARE_TOKEN_FILE:-$HOME/.config/cloudflare/api-token}"
WRITE_TOK_FILE="${CLOUDFLARE_WRITE_TOKEN_FILE:-$HOME/.config/cloudflare/api-token-write}"

if [ -n "${CLOUDFLARE_WRITE_TOKEN:-}" ]; then
  CF_TOK="$CLOUDFLARE_WRITE_TOKEN"
elif [ -r "$WRITE_TOK_FILE" ]; then
  CF_TOK="$(tr -d '\n' < "$WRITE_TOK_FILE")"
elif [ -n "${CLOUDFLARE_API_TOKEN:-}" ]; then
  CF_TOK="$CLOUDFLARE_API_TOKEN"
elif [ -r "$TOK_FILE" ]; then
  CF_TOK="$(tr -d '\n' < "$TOK_FILE")"
else
  echo "FAIL: Cloudflare API token not found" >&2
  exit 1
fi

mkdir -p "$MTLS_DIR"
chmod 700 "$MTLS_DIR"

KEY_FILE="$MTLS_DIR/ha-app-android.key"
CSR_FILE="$MTLS_DIR/ha-app-android.csr"
CRT_FILE="$MTLS_DIR/ha-app-android.crt"
CID_FILE="$MTLS_DIR/cert-id.txt"
PASS_FILE="$MTLS_DIR/p12-pass.txt"
P12_FILE="$MTLS_DIR/ha-app-android.p12"

# 1. 秘密鍵と CSR を準備
if [ ! -s "$KEY_FILE" ] || [ ! -s "$CSR_FILE" ]; then
  openssl req -new -newkey rsa:2048 -nodes \
    -keyout "$KEY_FILE" \
    -out "$CSR_FILE" \
    -subj "/CN=ha-app-android/O=serpent-home" 2>/dev/null
  chmod 600 "$KEY_FILE" "$CSR_FILE"
fi

# 2. Cloudflare Managed Client Certificate 発行
if [ ! -s "$CRT_FILE" ]; then
  echo "== Issuing Cloudflare Client Certificate =="
  RESP=$(jq -Rs '{csr: ., validity_days: 1825}' "$CSR_FILE" | \
    curl -sS -X POST "https://api.cloudflare.com/client/v4/zones/${ZONE_ID}/client_certificates" \
      -H "Authorization: Bearer $CF_TOK" \
      -H 'Content-Type: application/json' \
      --data-binary @-)
  if [ "$(echo "$RESP" | jq -r '.success')" != "true" ]; then
    echo "FAIL: client_certificates create failed (requires Zone -> SSL and Certificates: Edit)" >&2
    echo "$RESP" | jq -c '{success, errors}' >&2
    exit 1
  fi
  echo "$RESP" | jq -r '.result.certificate' > "$CRT_FILE"
  echo "$RESP" | jq -r '.result.id' > "$CID_FILE"
  chmod 600 "$CRT_FILE" "$CID_FILE"
  echo "$RESP" | jq -c '.result | {id, status, expires_on, common_name}'
else
  echo "== Using existing certificate in $CRT_FILE =="
fi

# 3. Android 互換 PKCS#12 バンドル作成
if [ ! -s "$PASS_FILE" ]; then
  openssl rand -base64 24 | tr -d '/+=\n' | head -c 20 > "$PASS_FILE"
  chmod 600 "$PASS_FILE"
fi
openssl pkcs12 -export \
  -inkey "$KEY_FILE" \
  -in "$CRT_FILE" \
  -name "HA-App-mTLS" \
  -certpbe AES-256-CBC -keypbe AES-256-CBC -macalg sha256 \
  -passout "file:${PASS_FILE}" \
  -out "$P12_FILE"
chmod 600 "$P12_FILE"
openssl pkcs12 -info -noout -in "$P12_FILE" -passin "file:${PASS_FILE}"
echo "== Built verified Android PKCS#12: $P12_FILE =="

# 4. Hostname Association 登録
echo "== Enabling mTLS Hostname Association for $HOST =="
CUR_HOSTS=$(curl -sS -H "Authorization: Bearer $CF_TOK" \
  "https://api.cloudflare.com/client/v4/zones/${ZONE_ID}/certificate_authorities/hostname_associations")
ASSOC_BODY=$(echo "$CUR_HOSTS" | jq -c --arg h "$HOST" '{hostnames: (((.result.hostnames // []) + [$h]) | unique)}')
ASSOC_RESP=$(curl -sS -X PUT \
  "https://api.cloudflare.com/client/v4/zones/${ZONE_ID}/certificate_authorities/hostname_associations" \
  -H "Authorization: Bearer $CF_TOK" \
  -H 'Content-Type: application/json' \
  --data "$ASSOC_BODY")
echo "$ASSOC_RESP" | jq -c '{success, errors, hostnames: .result.hostnames}'
if [ "$(echo "$ASSOC_RESP" | jq -r '.success')" != "true" ]; then
  echo "FAIL: hostname_associations failed; aborting before DNS/Tunnel exposure" >&2
  exit 1
fi

# 5. WAF Custom Rules (mTLS block + BIC skip) 更新
echo "== Updating WAF Custom Ruleset (Rule 1: block without mTLS cert) =="
WAF_BODY=$(jq -cn '{
  rules: [
    {
      action: "block",
      description: "Require mTLS client certificate for ha-app",
      enabled: true,
      expression: "(http.host eq \"ha-app.serpent.pp.ua\" and not cf.tls_client_auth.cert_verified)"
    },
    {
      action: "skip",
      action_parameters: { products: ["bic"] },
      description: "Skip BIC for machine-to-machine endpoints",
      enabled: true,
      logging: { enabled: true },
      expression: "(http.host eq \"mcp.serpent.pp.ua\" or http.host eq \"memory-gw.serpent.pp.ua\" or http.host eq \"memory-mcp.serpent.pp.ua\" or http.host eq \"jarvis-gw.serpent.pp.ua\" or http.host eq \"jarvis-mcp.serpent.pp.ua\" or http.host eq \"ha-api.serpent.pp.ua\" or http.host eq \"ha-app.serpent.pp.ua\" or http.host eq \"muse-relay.serpent.pp.ua\" or http.host eq \"pc-gw.serpent.pp.ua\" or http.host eq \"pc-bridge.serpent.pp.ua\" or http.host eq \"ssh.serpent.pp.ua\")"
    }
  ]
}')
WAF_RESP=$(curl -sS -X PUT \
  "https://api.cloudflare.com/client/v4/zones/${ZONE_ID}/rulesets/phases/http_request_firewall_custom/entrypoint" \
  -H "Authorization: Bearer $CF_TOK" \
  -H 'Content-Type: application/json' \
  --data "$WAF_BODY")
echo "$WAF_RESP" | jq -c '{success, errors, rules: [.result.rules[]? | {id, description, action, enabled}]}'
if [ "$(echo "$WAF_RESP" | jq -r '.success')" != "true" ]; then
  echo "FAIL: WAF ruleset update failed; aborting before DNS/Tunnel exposure" >&2
  exit 1
fi

# 6. Tunnel Ingress + DNS CNAME 追加（mTLS + WAF 保護確立後のみ）
echo "== Configuring Tunnel ingress and DNS CNAME =="
"$CF_API" ingress-add "$TUNNEL_ID" "$HOST" "$TARGET" --apply
if ! "$CF_API" dns | grep -q "^CNAME[[:space:]]\+${HOST}[[:space:]]"; then
  "$CF_API" dns-add "$SUB" "${TUNNEL_ID}.cfargotunnel.com" --apply
else
  echo "DNS CNAME already exists: $HOST"
fi

# 7. E2E ライブ検証
echo "== Waiting 8s for edge propagation =="
sleep 8
NO_CERT=$(curl -sS --max-time 15 -o /dev/null -w '%{http_code}' "https://${HOST}/")
WITH_CERT=$(curl -sS --max-time 15 --cert "$CRT_FILE" --key "$KEY_FILE" -o /dev/null -w '%{http_code}' "https://${HOST}/")
echo "Live check: without_cert=$NO_CERT (expect 403), with_cert=$WITH_CERT (expect 200)"
test "$NO_CERT" = "403"
test "$WITH_CERT" = "200"
echo "DONE: https://${HOST} mTLS verified."
