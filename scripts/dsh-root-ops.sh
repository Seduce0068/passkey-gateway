#!/usr/bin/env bash
# root所有の固定メンテナンス操作（dsh-root-helper ops <name> から実行）
# 任意コマンド実行は提供しない。引数はサブコマンド名のみ。
set -euo pipefail
cmd="${1:-}"
logdir=/var/log/dsh-root-ops
mkdir -p "$logdir"; chmod 0750 "$logdir"
log() { logger -t dsh-root-ops "$cmd: $*" 2>/dev/null || true; }
case "$cmd" in
  journal-vacuum)
    log "start"
    journalctl --vacuum-size=1G | tail -n 3
    log "done"
    ;;
  smart-check)
    log "start"
    out="$logdir/smart-$(date +%Y%m%d-%H%M%S).txt"
    { date -Is; smartctl -a /dev/sda; echo; smartctl -a /dev/nvme0; } > "$out"
    chown root:adm "$out" 2>/dev/null || true
    chmod 0640 "$out" 2>/dev/null || true
    echo "saved: $out"
    log "saved $out"
    ;;
  warp-key-refresh)
    log "start"
    tmp=$(mktemp)
    curl -fsSL https://releases.warp.dev/linux/keys/warp.asc -o "$tmp"
    gpg --dearmor < "$tmp" > /etc/apt/trusted.gpg.d/warpdotdev.gpg
    rm -f "$tmp"
    apt-get update -qq
    log "done"
    echo "warp-key-refresh: OK"
    ;;
  apt-maintenance)
    log "start"
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get -y -o Dpkg::Options::=--force-confdef upgrade
    apt-get -y autoremove --purge
    log "done"
    ;;
  boot-update-rerun)
    log "start"
    systemctl reset-failed system-all-update-boot.service 2>/dev/null || true
    systemctl start system-all-update-boot.service
    systemctl show system-all-update-boot.service -p Result,ExecMainStatus --value | paste -sd' '
    log "done"
    ;;
  ha-restart)
    log "start"
    docker restart homeassistant
    sleep 3
    systemctl is-active docker >/dev/null 2>&1 || true
    docker inspect -f '{{.State.Status}}' homeassistant
    log "done"
    ;;
  *)
    echo "usage: dsh-root-ops {journal-vacuum|smart-check|warp-key-refresh|apt-maintenance|boot-update-rerun|ha-restart}" >&2
    exit 2
    ;;
esac
