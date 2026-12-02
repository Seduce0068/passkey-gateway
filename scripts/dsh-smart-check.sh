#!/usr/bin/env bash
# 月次SMART取得（root systemd timerから実行）
set -euo pipefail
dir=/var/log/dsh-smart
mkdir -p "$dir"; chown root:adm "$dir" 2>/dev/null || true; chmod 0750 "$dir"
ts=$(date +%Y%m%d-%H%M%S)
out="$dir/smart-$ts.txt"
{
  date -Is
  echo "== /dev/sda =="
  smartctl -a /dev/sda || true
  echo
  echo "== /dev/nvme0 =="
  smartctl -a /dev/nvme0 || true
} > "$out"
chown root:adm "$out" 2>/dev/null || true
chmod 0640 "$out" 2>/dev/null || true
# 直近12回分を保持
ls -1t "$dir"/smart-*.txt 2>/dev/null | tail -n +13 | xargs -r rm -f
echo "saved: $out"
