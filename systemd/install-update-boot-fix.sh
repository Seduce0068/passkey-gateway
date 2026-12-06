#!/usr/bin/env bash
# rootで実行: 起動時更新unitのロック競合を解消
set -euo pipefail
[ "$(id -u)" -eq 0 ] || { echo "rootで実行してください" >&2; exit 1; }
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
install -o root -g root -m 0755 "$root/scripts/system-all-update-wait.sh" /usr/local/sbin/system-all-update-wait.sh
mkdir -p /etc/systemd/system/system-all-update-boot.service.d
install -o root -g root -m 0644 "$root/systemd/system-all-update-boot.override.conf" \
  /etc/systemd/system/system-all-update-boot.service.d/override.conf
systemctl daemon-reload
systemctl reset-failed system-all-update-boot.service 2>/dev/null || true
echo "設定完了: system-all-update-boot はロック解放を待ってから実行します"
