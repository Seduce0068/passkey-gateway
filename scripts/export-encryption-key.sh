#!/usr/bin/env bash
# ENCRYPTION_KEY をパスフレーズで暗号化し、別媒体へ移せる形で出力する。
# 値は標準出力・履歴・ログに出さない（パスフレーズは対話入力）。
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
src="$root/register/pocket-id.env"
out="${1:-$HOME/ENCRYPTION_KEY.age}"

[ -r "$src" ] || { echo "ERROR: $src が読めません" >&2; exit 1; }
key=$(grep -E '^ENCRYPTION_KEY=' "$src" | head -n1 | cut -d= -f2-)
[ -n "$key" ] || { echo "ERROR: ENCRYPTION_KEY が見つかりません" >&2; exit 1; }

pass1=""; pass2=""
read -rsp "パスフレーズ（12 文字以上）: " pass1; echo >&2
read -rsp "確認のため再入力: " pass2; echo >&2
[ "$pass1" = "$pass2" ] || { echo "ERROR: 一致しません" >&2; exit 1; }
[ "${#pass1}" -ge 12 ] || { echo "ERROR: 短すぎます" >&2; exit 1; }

printf 'ENCRYPTION_KEY=%s\n' "$key" \
  | age --passphrase --output "$out" 2>/dev/null \
  || { echo "ERROR: age が必要です（sudo apt install age）" >&2; exit 1; }
chmod 600 "$out"
echo "暗号化ファイルを作成: $out" >&2
echo "次に、このファイルをこのマシン以外の媒体（USB・クラウド・パスワードマネージャ）へ移してください。" >&2
echo "復号: age --decrypt $out" >&2
