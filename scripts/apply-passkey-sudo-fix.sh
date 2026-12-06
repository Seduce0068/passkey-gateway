#!/usr/bin/env bash
# 顔認証→パスキー→パスワードの順に直し、howdy timeoutを20秒へ。
# 既定は乾燥実行。--apply で実行（要root）。
set -uo pipefail
apply=0; [ "${1:-}" = "--apply" ] && apply=1
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
pam=/etc/pam.d/sudo
howdy=/etc/howdy/config.ini
ts=$(date +%Y%m%d-%H%M%S)
[ "$apply" -eq 1 ] && [ "$(id -u)" -ne 0 ] && { echo "rootで実行してください" >&2; exit 1; }
echo "== 1. howdy timeout 120 -> 20 =="
if [ "$apply" -eq 1 ]; then
  cp -a "$howdy" "$howdy.bak-$ts"
  sed -i 's/^timeout = 120/timeout = 20/' "$howdy"
  grep -n '^timeout' "$howdy"
else
  echo "  DRY: sed -i 's/^timeout = 120/timeout = 20/' $howdy"
fi
echo "== 2. スクリプト更新（リクエスト公開・syslog対応） =="
if [ "$apply" -eq 1 ]; then
  install -o root -g root -m 0700 "$root/scripts/pocketid-sudo" /usr/local/sbin/pocketid-sudo
  echo "  installed /usr/local/sbin/pocketid-sudo"
else
  echo "  DRY: install -o root -g root -m 0700 $root/scripts/pocketid-sudo /usr/local/sbin/pocketid-sudo"
fi
echo "== 3. PAM: face -> passkey(seteuid) -> password =="
if [ "$apply" -eq 1 ]; then
  cp -a "$pam" "$pam.bak-$ts"
  python3 - "$pam" <<'PY'
import sys
p = sys.argv[1]
lines = [l for l in open(p).read().splitlines() if "pocketid-sudo" not in l]
insert = "auth sufficient pam_exec.so seteuid /usr/local/sbin/pocketid-sudo"
for i, line in enumerate(lines):
    if "pam_howdy.so" in line:
        lines[i+1:i+1] = [insert]
        break
else:
    raise SystemExit("pam_howdy line not found")
open(p, "w").write("\n".join(lines) + "\n")
PY
  echo "  --- 結果"
  grep -n 'pam_exec\|pam_howdy' "$pam"
else
  echo "  DRY: pocketid行を削除し、pam_howdyの直後に seteuid 付きで追加"
fi
echo "== 4. 確認方法 =="
echo "  sudo -k; sudo true   # 顔認証(20s) -> パスキーURL -> パスワード の順"
echo "  # 出先/SSHでは顔認証が失敗した後、Pocket IDのURLとコードが表示される"
