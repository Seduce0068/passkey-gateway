#!/usr/bin/env bash
# SMART月次タイマー / KEEP=14 / QPM3自動更新停止 / 18555遮断 を適用（既定は乾燥実行）
set -uo pipefail
apply=0; [ "${1:-}" = "--apply" ] && apply=1
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
ts=$(date +%Y%m%d-%H%M%S)
run() { if [ "$apply" -eq 1 ]; then echo "+ $*"; "$@"; else echo "DRY: $*"; fi; }
[ "$apply" -eq 1 ] && [ "$(id -u)" -ne 0 ] && { echo "rootで実行してください" >&2; exit 1; }
echo "== 1. SMART月次タイマー =="
run install -o root -g root -m 0700 "$root/scripts/dsh-smart-check.sh" /usr/local/sbin/dsh-smart-check
run install -o root -g root -m 0644 "$root/systemd/dsh-smart-check.service" /etc/systemd/system/dsh-smart-check.service
run install -o root -g root -m 0644 "$root/systemd/dsh-smart-check.timer" /etc/systemd/system/dsh-smart-check.timer
if [ "$apply" -eq 1 ]; then systemctl daemon-reload; systemctl enable --now dsh-smart-check.timer; systemctl start dsh-smart-check.service; fi
echo "== 2. バックアップKEEP=14（root-helper） =="
run cp -a /usr/local/sbin/dsh-root-helper "/usr/local/sbin/dsh-root-helper.bak-$ts"
run install -o root -g root -m 0700 "$root/scripts/root-helper.sh" /usr/local/sbin/dsh-root-helper
echo "== 3. QPM3自動アップグレード停止（cronバックアップ） =="
if [ "$apply" -eq 1 ]; then
  cp -a /etc/cron.d/qpm3cronjob "/etc/cron.d/qpm3cronjob.bak-$ts"
  if grep -q '^# .*--upgrade --auto' /etc/cron.d/qpm3cronjob; then
    echo "  既に停止済み"
  else
    sed -E -i 's@^(2 \*/2 \* \* \* root sleep.*--upgrade --auto.*)$@# [disabled 2026-11-11: vendor auto-upgrade -> manual monthly] \1@' /etc/cron.d/qpm3cronjob
    echo "  自動アップグレード行をコメントアウト"
  fi
else
  echo "DRY: qpm3cronjobの --upgrade --auto 行をコメントアウト"
fi
echo "== 4. QPM3待受18555の遮断 =="
if [ "$apply" -eq 1 ]; then
  if ufw status 2>/dev/null | grep -q '^18555/tcp.*DENY'; then echo "  既にDENY"; else ufw deny 18555/tcp && echo "  ufw deny追加"; fi
else
  echo "DRY: ufw deny 18555/tcp"
fi
echo "== 5. 確認 =="
if [ "$apply" -eq 1 ]; then
  systemctl list-timers dsh-smart-check.timer --no-pager | head -n 4
  systemctl is-enabled dsh-smart-check.timer; systemctl is-active dsh-smart-check.timer
  ls -1t /var/log/dsh-smart/smart-*.txt 2>/dev/null | head -n 2
  grep -n 'upgrade --auto' /etc/cron.d/qpm3cronjob || true
  ufw status numbered 2>/dev/null | grep 18555 || true
fi
echo "== DONE =="
