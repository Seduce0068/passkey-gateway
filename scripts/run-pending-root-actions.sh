#!/usr/bin/env bash
# 残ったroot作業を一括実行（既定は乾燥実行、--applyで実行）
# 前提: ${USER}が対話的にsudo（パスワード入力）できること
set -uo pipefail
apply=0
[ "${1:-}" = "--apply" ] && apply=1
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
jr=/home/${USER}/ドキュメント/作業用/jarvis/jarvis
run() { if [ "$apply" -eq 1 ]; then
	echo "+ $*"
	"$@"
else echo "  DRY: $*"; fi; }
if [ "$(id -u)" -eq 0 ]; then
	sudo_run() { if [ "$apply" -eq 1 ]; then
		echo "+ $*"
		"$@"
	else echo "  DRY: $*"; fi; }
else
	sudo_run() { if [ "$apply" -eq 1 ]; then
		echo "+ sudo $*"
		sudo "$@"
	else echo "  DRY: sudo $*"; fi; }
fi
echo "== pending root actions ($([ "$apply" -eq 1 ] && echo APPLY || echo DRY-RUN)) =="

echo "-- 1. Warp署名鍵の更新"
if [ "$apply" -eq 1 ]; then
	curl -fsSL https://releases.warp.dev/linux/keys/warp.asc | gpg --dearmor | sudo_run tee /etc/apt/trusted.gpg.d/warpdotdev.gpg >/dev/null
else
	echo "  DRY: curl ... | sudo tee /etc/apt/trusted.gpg.d/warpdotdev.gpg"
fi

echo "-- 1b. pocketid-sudo の issuer を公開ホストへ同期（Tailscale 退役に追随）"
# passkey sudo は /etc/pocketid-sudo.conf の issuer で discovery を引く。
# 退役した ts.net を指したままだと、sudo は root 判定の直後に即失敗し
# 承認 URL が出ない（2026-12-02 実測: 旧ホスト名は 0.5 秒で名前解決失敗）。
if [ "$apply" -eq 1 ]; then
	id_host=$(sed -n 's/^ID_HOST=//p' "$root/site.env" 2>/dev/null | head -1)
	if sudo test -f /etc/pocketid-sudo.conf && [ -n "$id_host" ]; then
		sudo cp -a /etc/pocketid-sudo.conf "/etc/pocketid-sudo.conf.bak-$(date +%Y%m%d-%H%M%S)"
		sudo sed -i "s#^issuer *=.*#issuer = https://${id_host}#" /etc/pocketid-sudo.conf
		echo "  issuer -> https://${id_host}"
	else
		echo "  SKIP: conf 不在、または site.env に ID_HOST が無い"
	fi
else
	echo "  DRY: sudo cp -a /etc/pocketid-sudo.conf ...bak ; sudo sed -i 's#^issuer *=.*#issuer = https://<ID_HOST>#' /etc/pocketid-sudo.conf"
fi

echo "-- 1c. pocketid-sudo 本体をリポジトリ版に同期（失敗理由を syslog に残す版）"
sudo_run install -o root -g root -m 0700 "$root/scripts/pocketid-sudo" /usr/local/sbin/pocketid-sudo

echo "-- 2. apt update / autoremove"
sudo_run apt-get update
sudo_run apt-get -y autoremove --purge

echo "-- 3. journal整理"
sudo_run journalctl --vacuum-size=1G

echo "-- 3b. 起動時更新の失敗状態をクリア（原因の apt repo 障害は解消済み。再発時は再び failed になる）"
sudo_run systemctl reset-failed system-all-update-boot.service

echo "-- 4. SMART確認（HDD/NVMe）"
if [ "$apply" -eq 1 ]; then
	sda="$root/docs/smart-sda-$(date +%Y%m%d-%H%M%S).txt"
	nvme="$root/docs/smart-nvme-$(date +%Y%m%d-%H%M%S).txt"
	sudo_run /usr/sbin/smartctl -a /dev/sda >"$sda"
	sudo_run /usr/sbin/smartctl -a /dev/nvme0 >"$nvme"
	[ "$(id -u)" -eq 0 ] && chown ${USER}:${USER} "$sda" "$nvme" 2>/dev/null || true
	echo "  saved to $sda / $nvme"
else
	echo "  DRY: sudo smartctl -a /dev/sda && sudo smartctl -a /dev/nvme0"
fi

echo "-- 5. jarvisデプロイ（web.fetch承認必須化込み）"
run bash "$jr/infra/scripts/deploy-mcp-gw-safe.sh" --allow-web-fetch $([ "$apply" -eq 1 ] && echo --apply || true)

echo "-- 6. Home Assistant 認証強化"
if [ "$apply" -eq 1 ]; then
	sudo_run cp -a /home/${USER}/homeassistant/configuration.yaml /home/${USER}/homeassistant/configuration.yaml.bak-$(date +%Y%m%d-%H%M%S)
	sudo_run patch -p1 -d /home/${USER} <"$root/docs/agents-skills-review-proposals/ha-ipban.patch"
	name=$(sudo_run docker ps --format '{{.Names}}' | grep -i -m1 -E 'home|hass' || true)
	[ -n "$name" ] && sudo_run docker restart "$name" || echo "  WARN: HAコンテナ未検出"
else
	echo "  DRY: backup configuration.yaml -> patch ha-ipban.patch -> docker restart <HA>"
fi

echo "-- 7. 確認"
if [ "$apply" -eq 1 ]; then
	"$root/scripts/health-report.sh" | grep -E 'WARN|SUMMARY'
	bash "$jr/infra/scripts/check-deploy-drift.sh" || true
	sudo apt-get -qq update && echo "  apt update: OK"
else
	echo "  DRY: health-report / check-deploy-drift / apt update"
fi
echo "== DONE =="
