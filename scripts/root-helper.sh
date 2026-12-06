#!/usr/bin/env bash
# root-helper: ゲート運用に必要な固定操作だけを提供する。
# sudoers では本スクリプト1本のみ許可する想定（引数は検証する）。
set -euo pipefail
UUID="4011f2a9-a538-4b6e-ac04-7a0fa58a6559"   # sdb1 ext4 (TS-BACKUP)
MNT="/mnt/timeshift"
DEV="/dev/disk/by-uuid/$UUID"
BKROOT="dsh-passkey-backup"
KEEP=14
# The backup script stages here. sudo-rs rejects wildcards in command arguments,
# so the helper resolves the staging directory itself instead of taking it as an
# argument; that keeps every sudoers rule a literal command line.
STAGING="/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway/backup"

die() { echo "dsh-root-helper: $*" >&2; exit 1; }

stage_dir() {
	local newest
	newest=$(ls -1dt "$STAGING"/.stage.* 2>/dev/null | head -1) || true
	[ -n "$newest" ] || die "no staging directory under $STAGING"
	[ -d "$newest" ] || die "staging directory is not a directory"
	[ "$(stat -c %u "$newest")" = "${SUDO_UID:-0}" ] || die "staging dir must be owned by the caller"
	printf '%s' "$newest"
}

MOUNTED_BY_US=0
ensure_mounted_rw() {
	[ -e "$DEV" ] || die "device not present"
	mkdir -p "$MNT"
	if ! mountpoint -q "$MNT"; then
		mount "$DEV" "$MNT"; MOUNTED_BY_US=1
	fi
}
ensure_mounted_ro() {
	[ -e "$DEV" ] || die "device not present"
	mkdir -p "$MNT"
	if ! mountpoint -q "$MNT"; then
		mount -o ro,nosuid,nodev,noexec "$DEV" "$MNT"; MOUNTED_BY_US=1
	fi
}
umount_if_mounted() { [ "$MOUNTED_BY_US" = 1 ] && mountpoint -q "$MNT" && umount "$MNT" || true; }

case "${1:-}" in
mount-disk) ensure_mounted_rw ;;
umount-disk) umount_if_mounted ;;
block-tailnet)
	for port in 49374 49375; do
		iptables -C INPUT -i tailscale0 -p tcp --dport "$port" -j DROP 2>/dev/null || \
			iptables -I INPUT 1 -i tailscale0 -p tcp --dport "$port" -j DROP
		ip6tables -C INPUT -i tailscale0 -p tcp --dport "$port" -j DROP 2>/dev/null || \
			ip6tables -I INPUT 1 -i tailscale0 -p tcp --dport "$port" -j DROP
	done
	;;
publish-backup)
	# 引数なし。ステージは最新の .stage.*、名前は .backup-name から取る。
	src=$(stage_dir)
	name=$(cat "$src/.backup-name" 2>/dev/null) || die "staging dir has no .backup-name"
	[[ "$name" =~ ^[A-Za-z0-9._-]+$ ]] || die "invalid name"
	ensure_mounted_rw
	trap umount_if_mounted EXIT
	dest="$MNT/$BKROOT/$name"
	mkdir -p "$dest"
	cp -a "$src"/. "$dest"/
	sync
	( cd "$dest" && sha256sum -c SHA256SUMS >/dev/null ) || die "hash mismatch"
	# 世代管理（auto-* のみ）
	ls -1dt "$MNT/$BKROOT"/auto-* 2>/dev/null | tail -n +$((KEEP+1)) | xargs -r rm -rf
	;;
collect-sudoers)
	# 引数なし。最新のステージへ sudoers 方針を退避する。
	dest=$(stage_dir)
	mkdir -p "$dest/sudoers.d"
	chown ${USER}:${USER} "$dest/sudoers.d"
	for f in 50-dsh-root-helper 51-system-update 99-${USER}-nopasswd 99-${USER}-nopasswd.disabled; do
		[ -f "/etc/sudoers.d/$f" ] || continue
		install -o ${USER} -g ${USER} -m 0600 "/etc/sudoers.d/$f" "$dest/sudoers.d/$f"
	done
	;;
restart-stack)
	systemctl restart dsh-passkey-stack.service
	;;
check-block)
	iptables -C INPUT -i tailscale0 -p tcp --dport 49374 -j DROP 2>/dev/null
	;;
ufw-status)
	ufw status numbered
	;;
verify-backup)
	# 引数なし。$MNT/$BKROOT の最新世代を検証する。
	dir=$(ls -1dt "$MNT/$BKROOT"/auto-* 2>/dev/null | head -1) || true
	[ -n "$dir" ] || die "no backup generation to verify"
	dir=${dir##*/}
	[[ "$dir" =~ ^[A-Za-z0-9._-]+$ ]] || die "invalid backup name"
	ensure_mounted_ro
	trap umount_if_mounted EXIT
	( cd "$MNT/$dir" && sha256sum -c SHA256SUMS )
	;;
sudoers-audit)
	# 読み取り専用: sudoers のファイルと NOPASSWD 行を表示（秘密は含まない）
	for f in /etc/sudoers /etc/sudoers.d/*; do
		[ -f "$f" ] || continue
		printf '%s mode=%s\n' "$f" "$(stat -c %a "$f")"
		grep -hE 'NOPASSWD' "$f" 2>/dev/null | sed 's/^/  /' || true
	done
	;;
pocketid-sudo-audit)
	# 読み取り専用: issuer/timeout と、値の有無だけを表示（client_id/email は出さない）
	conf=/etc/pocketid-sudo.conf
	[ -r "$conf" ] || { echo "missing $conf"; exit 0; }
	grep -E '^[[:space:]]*(issuer|timeout)[[:space:]]*=' "$conf"
	grep -qE '^[[:space:]]*client_id[[:space:]]*=[[:space:]]*[^[:space:]]' "$conf" && echo "client_id=set" || echo "client_id=missing"
	grep -qE '^[[:space:]]*allowed_email[[:space:]]*=[[:space:]]*[^[:space:]]' "$conf" && echo "allowed_email=set" || echo "allowed_email=missing"
	;;
*) die "usage: $0 <mount-disk|umount-disk|block-tailnet|check-block|ufw-status|restart-stack|collect-sudoers|publish-backup|verify-backup|sudoers-audit|pocketid-sudo-audit> (no arguments)" ;;
esac
