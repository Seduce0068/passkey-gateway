#!/usr/bin/env bash
# Pocket ID device flow を sudo PAM に組み込むインストーラ（既定は乾燥実行）
# 前提: /etc/pocketid-sudo.conf に client_id 等を設定済みであること
set -uo pipefail
apply=0; [ "${1:-}" = "--apply" ] && apply=1
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
src="$script_dir/pocketid-sudo"
conf=/etc/pocketid-sudo.conf
pam=/etc/pam.d/sudo
ts=$(date +%Y%m%d-%H%M%S)
if [ "$apply" -eq 1 ] && [ "$(id -u)" -ne 0 ]; then echo "rootで実行してください（sudo）" >&2; exit 1; fi
[ -f "$src" ] || { echo "ERROR: $src がありません" >&2; exit 1; }
if [ ! -f "$conf" ]; then
  echo "ERROR: $conf がありません。pocketid-sudo.conf.example を元に作成してください" >&2
  exit 1
fi
if grep -q '<CLIENT_ID>' "$conf"; then
  echo "ERROR: client_id が未設定です（<CLIENT_ID>）。Pocket IDで公開クライアントを作成して設定してください" >&2
  exit 1
fi
if ! python3 -c "import jwt, cryptography" 2>/dev/null; then
  echo "ERROR: python3-jwt / cryptography が必要です" >&2
  exit 1
fi

echo "== 1. 配置計画 =="
echo "  install -o root -g root -m 0700 $src /usr/local/sbin/pocketid-sudo"
echo "  backup: $pam -> $pam.bak-$ts"
echo "  add: auth sufficient pam_exec.so seteuid /usr/local/sbin/pocketid-sudo (pam_howdyの直後)"
if [ "$apply" -eq 1 ]; then
  install -o root -g root -m 0700 "$src" /usr/local/sbin/pocketid-sudo
  cp -a "$pam" "$pam.bak-$ts"
  python3 - "$pam" <<'PY'
import sys
p = sys.argv[1]
lines = open(p).read().splitlines()
lines = [line for line in lines if "pocketid-sudo" not in line]
needle = "auth sufficient /usr/lib/security/howdy/pam_howdy.so"
insert = "auth sufficient pam_exec.so seteuid /usr/local/sbin/pocketid-sudo"
for i, line in enumerate(lines):
    if needle in line:
        lines[i+1:i+1] = [insert]
        break
else:
    raise SystemExit("pam_howdy line not found")
open(p, "w").write("\n".join(lines) + "\n")
print("  PAM updated (face -> passkey -> password)")
PY
  echo "== 2. 設定確認 =="
  grep -n 'pam_exec\|pam_howdy' "$pam" | sed 's/^/  /'
  echo "== 3. テスト方法 =="
  echo "  別ターミナルで: sudo -k; sudo true"
  echo "  → URL/コードが表示されるのでスマホでパスキー承認"
else
  echo "乾燥実行のみ。--apply で実行してください。"
fi
