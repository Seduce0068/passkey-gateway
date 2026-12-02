#!/usr/bin/env bash
# OCI CLIの前提と認証状態を確認（値を表示しない）
set -uo pipefail
cfg="$HOME/.oci/config"
key=$(awk -F= '/^key_file=/{print $2}' "$cfg" 2>/dev/null | tr -d ' ')
fp_cfg=$(awk -F= '/^fingerprint=/{print $2}' "$cfg" 2>/dev/null | tr -d ' ')
export PATH="$HOME/.local/bin:$PATH"
ok=1
echo "== OCI preflight =="
[ -f "$cfg" ] && echo "  config: OK (perms $(stat -c %A "$cfg"))" || { echo "  config: NG"; ok=0; }
[ -n "$key" ] && [ -f "$key" ] && echo "  key_file: OK (perms $(stat -c %A "$key"))" || { echo "  key_file: NG"; ok=0; }
if [ -f "$key" ]; then
  fp_key=$(openssl rsa -in "$key" -pubout -outform DER 2>/dev/null | openssl md5 -c | awk '{print $2}')
  if [ "$fp_key" = "$fp_cfg" ]; then echo "  fingerprint: 一致"; else echo "  fingerprint: 不一致（要修正）"; ok=0; fi
fi
[ "$ok" -eq 1 ] || { echo "== 結果: ローカル設定にNG =="; exit 1; }
echo "  auth test: oci iam region list ..."
out=$(timeout 60 oci iam region list --output json 2>&1); rc=$?
if [ "$rc" -eq 0 ]; then
  echo "== 結果: OK（認証成功） =="
else
  err=$(echo "$out" | grep -oE '"code": *"[^"]+"' | head -n1)
  echo "== 結果: 認証失敗（${err:-code不明}） =="
  echo "  ローカル鍵と設定指紋は一致 → サーバー側でAPIキーが未登録/失効の可能性。"
  echo "  OCIコンソール: Identity → Users → API Keys で公開鍵を再登録し、"
  echo "  oci setup config で fingerprint を更新してください。"
  exit 2
fi
