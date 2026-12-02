---
type: Playbook
title: "Windows パーティション削除手順（改訂版 r2）"
description: "同一 NVMe SSD 上の Windows を削除し、Kubuntu の起動を維持する手順。3視点レビュー指摘を反映。"
tags:
  - windows
  - disk
  - kubuntu
  - playbook
generated:
  by: DeepSeek Harness
  at: "2026-11-22T13:50:00+09:00"
status: draft
---

## 目的

nvme0n1 上の Windows（p4）を削除し、333 GiB の未割当領域を確保する。Kubuntu（p7）と EFI ブートは維持する。**p7 は拡張しない**（段階 4A）。

## 前提となる実測事実（2026-11-22）

| 項目 | 値 | 出典 |
|---|---|---|
| パーティション | p1(450M,WinRE) / p2(100M,EFI) / p3(16M,MSR) / p4(333G,NTFS) / p5(826M,NTFS) / p7(597G,ext4) | `lsblk` |
| p4 の位置 | start=1161216, end=700059648（**p7 の前方**） | `/sys/block/nvme0n1/nvme0n1p4/start` |
| p5 の位置 | start=1951827968（**p7 の後方・ディスク末尾**） | 同 p5/start |
| p7 の位置 | start=700059648, size=1251768320 | 同 p7/start,size |
| EFI エントリ | Boot0000=Windows / Boot0005=ubuntu（現役） | `efibootmgr` |
| ルート領域 | 92% / 空き 45 GiB | `df -h /` |
| 退避先 | `/mnt/timeshift/windows-rescue-20261118/`（8.3 GiB、差分 0 検証済み） | 段階 1 の実行結果 |
| バックアップ | 同ディレクトリ `backup/`（GPT / sfdisk / EFI / efibootmgr / grub / shim、19 MB） | 段階 2 の実行結果 |

## 前回レビュー指摘の反映状況

| ID | 指摘 | 反映 |
|---|---|---|
| C1 | p7 拡張手順の誤り | **方針を変更**: p7 は拡張せず、p4 削除で生じる前方の空きは未割当のまま残す。GParted による 597 GiB 移動は行わない |
| C2 | ロールバック手段欠如 | 段階 2 で GPT / sfdisk / EFI / efibootmgr / grub / shim を保存済み。p4 の `ntfsclone` イメージは**取得していない**（ユーザーは退避 8.3 GiB で承認済み） |
| C3 | AppData 未検証除外 | 走査済み: LocalLow 84G（Valheim 等）/ Local 31G / Roaming 15G。`.pst` `.ost` `.kdbx` は検出されず。Firefox / Edge プロファイルは退避対象外のまま（ユーザー承認済み） |
| C4 | parted 構文ミス | `parted -s /dev/nvme0n1 rm 4` に修正 |
| H1 | partprobe 欠落 | 削除後に `partprobe` + `udevadm settle` + `/sys/block/.../size` 確認を挿入 |
| H2 | Windows dirty bit | NTFS が clean か `ntfsfix -n` で確認（読み取り専用）。dirty なら退避のやり直しを検討 |
| H3 | 退避先の平文 | 退避先は 700 / 600 で作成済み |
| H4 | umount 競合 | `mountpoint -q` で失敗時停止、`fuser -vm` / `lsof +f --` を挿入 |
| H5 | p4 データ残存 | `blkdiscard` は**別ステップ・ユーザー明示承認後**に限定。今回の削除手順には含めない |
| M1 | update-grub | 削除後に `sudo update-grub` を挿入 |
| M2 | EFI/Boot の出自 | 削除前に `EFI/Boot/` のファイル一覧を記録し、Boot0005 が shim のままであることを確認 |
| M3 | 退避検証 | 段階 1 で `--checksum --dry-run` 差分 0 を確認済み |
| M4 | p5 / sda1 未確認 | p5 は後方と判明。**p5 は削除しない**。sda1 は今回の対象外（未マウントのまま） |
| L1 | p6 欠番 / 不要な削除 | **削除対象を p4 のみに限定**。p1 / p3 / p5 は残す |
| L2 | コマンド提示形式 | 「確認 → 実行 → 再確認」を1ブロックにまとめ、各コマンドに `echo` 見出しを付ける |

## 実行手順（まだ実行しない）

### ステップ 0: 事前確認（読み取りのみ・親が実行）

```bash
echo '=== デバイス名とサイズの再確認 ==='
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT,LABEL,UUID /dev/nvme0n1
echo '=== パーティション境界 ==='
for p in 1 2 3 4 5 7; do
  printf 'p%s start=%s size=%s\n' "$p" \
    "$(cat /sys/block/nvme0n1/nvme0n1p$p/start)" \
    "$(cat /sys/block/nvme0n1/nvme0n1p$p/size)"
done
echo '=== マウント状態 ==='
findmnt /run/media/<user>/Windows /boot/efi
echo '=== EFI エントリ ==='
efibootmgr | grep -E 'Boot0000|Boot0005|BootOrder'
echo '=== バックアップの存在 ==='
ls -lh /mnt/timeshift/windows-rescue-20261118/backup/
```

合格条件: p4 が start=1161216 / size=698898432、Boot0005 が ubuntu、バックアップ 6 ファイルが存在。

### ステップ 1: NTFS のクリーン確認（読み取りのみ・親が実行）

```bash
echo '=== NTFS dirty bit の確認（ntfsfix -n は読み取りのみ） ==='
sudo ntfsfix -n /dev/nvme0n1p4 2>&1 | tail -n 10
```

`ntfsfix -n` は変更を加えない。dirty と出た場合は一度ここで停止し、ユーザーに判断を仰ぐ。

### ステップ 2: マウント解除とプロセス競合チェック（root 権限・agent-sudo 経由）

```bash
echo '=== マウント解除と競合チェック ==='
B=/mnt/timeshift/windows-rescue-20261118/backup
URLFILE=/tmp/agent-sudo-p4-unmount.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c '
  set -e
  if mountpoint -q /run/media/<user>/Windows; then
    fuser -vm /run/media/<user>/Windows || true
    lsof +f -- /run/media/<user>/Windows || true
    umount /run/media/<user>/Windows
  fi
  mountpoint -q /run/media/<user>/Windows && { echo "ABORT: still mounted"; exit 1; } || true
  echo UNMOUNT_OK
'
echo "exit=$?"
```

合格条件: `UNMOUNT_OK`。

### ステップ 3: EFI 情報の最終記録（root 権限・agent-sudo 経由）

```bash
echo '=== EFI/Boot の出自を記録 ==='
B=/mnt/timeshift/windows-rescue-20261118/backup
URLFILE=/tmp/agent-sudo-efi-final.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c "set -e; find /boot/efi/EFI/Boot -type f -printf '%p %s\n' > '$B/efi-boot-files.txt'; efibootmgr -v > '$B/efibootmgr-pre-delete.txt'; echo EFI_RECORD_OK"
echo "exit=$?"
```

### ステップ 4: Windows ブートエントリ削除（root 権限・agent-sudo 経由）

```bash
echo '=== Boot0000 と EFI/Microsoft を削除（p2 と EFI/ubuntu は触らない） ==='
URLFILE=/tmp/agent-sudo-efi-remove.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c '
  set -e
  efibootmgr -b 0000 -B
  rm -rI /boot/efi/EFI/Microsoft
  echo EFI_REMOVE_OK
'
echo "exit=$?"
echo '=== 再確認: Boot0005 が残っているか ==='
efibootmgr | grep -E 'Boot0005|BootOrder'
```

合格条件: Boot0000 が消え、Boot0005 が `\EFI\UBUNTU\SHIMX64.EFI` のまま。

### ステップ 5: p4 の削除（root 権限・agent-sudo 経由、破壊的操作）

```bash
echo '=== 削除対象の絶対パスを再表示 ==='
echo '/dev/nvme0n1p4  (start=1161216, size=698898432, 333 GiB, NTFS Windows)'
echo '=== 最終確認 ==='
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT /dev/nvme0n1
echo '=== p4 を削除 ==='
URLFILE=/tmp/agent-sudo-p4-rm.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c '
  set -e
  parted -s /dev/nvme0n1 rm 4
  partprobe /dev/nvme0n1
  udevadm settle
  echo P4_REMOVED
'
echo "exit=$?"
echo '=== 再確認: p4 が消え、p7 が残っているか ==='
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT /dev/nvme0n1
```

合格条件: p4 が消え、p2 / p7 が残り、空き 333 GiB が p7 の前方に存在。

### ステップ 6: ブートメニューの更新（root 権限・agent-sudo 経由）

```bash
echo '=== grub.cfg から Windows エントリを除去 ==='
URLFILE=/tmp/agent-sudo-grub.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c 'set -e; update-grub; echo GRUB_UPDATED'
echo "exit=$?"
echo '=== 再確認 ==='
grep -i windows /boot/grub/grub.cfg || echo 'Windows エントリなし'
```

### ステップ 7: 再起動後の最終検証（ユーザー操作）

- `BootCurrent: 0005` で Kubuntu が起動すること
- `lsblk` で p2 / p7 と 333 GiB の未割当を確認
- `df -h /` は 92% のまま（p7 を拡張しないため）

## ロールバック

1. GPT 復元: `sgdisk -l /mnt/timeshift/windows-rescue-20261118/backup/nvme0n1-gpt.bak /dev/nvme0n1`（要 root・破壊的、ユーザー承認必須）
2. EFI 復元: `tar xzf .../efi-microsoft.tgz -C /boot/efi` + `efibootmgr` で Boot0000 を再作成
3. データ復元: `rsync -a .../Desktop/ /run/media/<user>/Windows/Users/<user>/Desktop/`（マウント先が無ければ新規作成）

## 今回の範囲外

- `blkdiscard` による p4 データの物理消去（別ステップ・明示承認後）
- p7 の拡張（GParted による 597 GiB 移動、高リスク）
- sda1（931 GiB NTFS「新加卷」）の扱い
- AppData 129 GiB の退避
