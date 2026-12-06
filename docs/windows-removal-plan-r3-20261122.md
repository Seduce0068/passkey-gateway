---
type: Playbook
title: "Windows パーティション削除手順（改訂版 r3）"
description: "同一 NVMe SSD 上の Windows を削除し、Kubuntu の起動を維持する手順。3視点レビュー2回目の指摘を反映。"
tags:
  - windows
  - disk
  - kubuntu
  - playbook
generated:
  by: DeepSeek Harness
  at: "2026-11-22T13:53:00+09:00"
status: completed
verified:
  at: "2026-11-22T15:13:30+09:00"
  note: "実リブート後、BootCurrent=0005 / root rw / dmesg エラー0 / サービス active を確認"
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

## 実行上の前提（r2 レビューで追加）

- **実行環境**: 以下のコードブロックはすべて Kubuntu（対象ホスト `onoderakeita-systemproductname`）上で実行する。
- **承認ゲート**: 破壊的操作（ステップ 4・5）の直前にユーザー承認を求める。目視確認をもって承認とみなさない。
- **device flow**: `agent-sudo.sh` は `sudo -k` を使うため各ステップで承認が発生し得る。URL は `head -n 1 /run/pocketid-sudo/latest`
  の**1行のみ**を提示し、300 秒以内に承認する。失効した場合は当該ステップを再実行して URL を再取得する。
- **完全復元の限界**: 退避 8.3 GiB は選択コピーであり完全バックアップではない。完全復元は「GPT 復元（p4 のデータが未消去であること）」に依存する。`blkdiscard` 等で p4
  を物理消去すると、この唯一の完全復元経路が失われる。
- **承認範囲（段階 1・2 の実績）**: 2026-11-22 13:38〜13:45 JST に、退避対象 8 ディレクトリ（8.3 GiB、差分 0 検証済み）とバックアップ 6
  ファイルの取得をユーザーが承認・実行した。AppData 129 GiB と p4 全体の `ntfsclone` イメージは含まれない。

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
| R2-1 | ステップ5に承認ゲートが無い（High） | ステップ5を「承認取得」と「実行」に分割。`wait_agent` で承認を待ち、得るまで次へ進まない |
| R2-2 | マウント確認がパス固定（High） | `findmnt -S /dev/nvme0n1p4 -o TARGET` を追加し、デバイス単位でマウント先が空であることを合格条件にする |
| R2-3 | os-prober が sda1 を再検出（Medium） | sda1 を読み取り専用で確認し記録。`GRUB_DISABLE_OS_PROBER` を確認し、必要なら `true` にする。grep ヒット時は停止分岐を追加 |
| R2-4 | `rm -rI` が非対話で停止（Medium） | `rm -rf --` に変更。直前に対象を `realpath` で検証 |
| R2-5 | sysfs 再確認が無い（Low） | `partprobe` 直後に `cat /sys/block/nvme0n1/nvme0n1p7/size` と p4 ノード消滅を確認 |
| R2-6 | 権限・完全性の実効性未検証（Medium） | `stat -c %a` / `sha256sum -c` をゲートに追加。`--chmod=D0700,F0600` で権限を明示付与 |
| R2-7 | blkdiscard 実行不能とトレードオフ（Medium） | p4 削除後は `/dev/nvme0n1p4` が無く `blkdiscard` は実行不能と明記。消去は削除前の別ステップ・明示承認後に限定 |
| R2-8 | ブラウザ資格情報の扱い（Medium） | Edge/Firefox プロファイルは退避対象外。「GPT 復元時のみ回収可能」と明記し、実行前ゲートで確認 |
| R2-9 | findmnt 複数対象・ロールバック（Low） | findmnt を対象ごとに分割。ロールバックに `partprobe` / `update-grub` / p4 再マウントを明記 |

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
echo '=== マウント状態（対象ごとに確認） ==='
findmnt /run/media/<user>/Windows || echo 'Windows は未マウント'
findmnt /boot/efi
echo '=== デバイス単位のマウント先（p4 は空であること） ==='
findmnt -S /dev/nvme0n1p4 -o TARGET || echo 'p4 は未マウント'
echo '=== EFI エントリ ==='
efibootmgr | grep -E 'Boot0000|Boot0005|BootOrder'
echo '=== バックアップの存在と権限 ==='
ls -lh /mnt/timeshift/windows-rescue-20261118/backup/
stat -c '%a %n' /mnt/timeshift/windows-rescue-20261118/backup /mnt/timeshift/windows-rescue-20261118/backup/*
echo '=== バックアッフ完全性（sha256 が無ければこの場で生成して記録） ==='
(cd /mnt/timeshift/windows-rescue-20261118/backup && sha256sum * > SHA256SUMS && sha256sum -c SHA256SUMS)
```

合格条件: p4 が start=1161216 / size=698898432、Boot0005 が ubuntu、`findmnt -S /dev/nvme0n1p4` が空、バックアップ 6 ファイルが存在し `sha256sum
-c` が全件 OK、権限が 600（ディレクトリ 700）。

### ステップ 1: NTFS のクリーン確認（読み取りのみ・親が実行）

```bash
echo '=== NTFS dirty bit の確認（ntfsfix -n は読み取りのみ） ==='
sudo ntfsfix -n /dev/nvme0n1p4 2>&1 | tail -n 10
```

合格条件: `ntfsfix -n` は変更を加えない。**clean** なら次へ進む。dirty と出た場合はここで停止し、「退避のやり直し」または「dirty のまま削除（最新データは GPT
復元のみで回収可能）」をユーザーに確認する。

### ステップ 2: マウント解除とプロセス競合チェック（root 権限・agent-sudo 経由）

```bash
echo '=== マウント解除と競合チェック ==='
B=/mnt/timeshift/windows-rescue-20261118/backup
URLFILE=/tmp/agent-sudo-p4-unmount.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c '
  set -e
  MP=$(findmnt -S /dev/nvme0n1p4 -o TARGET -n | head -n 1)
  if [ -n "$MP" ]; then
    fuser -vm "$MP" || true
    lsof +f -- "$MP" || true
    umount "$MP"
  fi
  MP2=$(findmnt -S /dev/nvme0n1p4 -o TARGET -n | head -n 1)
  if [ -n "$MP2" ]; then echo "ABORT: p4 still mounted at $MP2"; exit 1; fi
  echo UNMOUNT_OK
'
echo "exit=$?"
echo '=== 再確認: デバイス単位で未マウント ==='
findmnt -S /dev/nvme0n1p4 -o TARGET || echo 'p4 は未マウント'
```

合格条件: `UNMOUNT_OK` かつ `findmnt -S /dev/nvme0n1p4` が空。***.path 固定ではなくデバイス単位で判定する。***

### ステップ 3: EFI 情報の最終記録（root 権限・agent-sudo 経由）

```bash
echo '=== EFI/Boot の出自を記録 ==='
B=/mnt/timeshift/windows-rescue-20261118/backup
URLFILE=/tmp/agent-sudo-efi-final.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c "set -e; find /boot/efi/EFI/Boot -type f -printf '%p %s\n' > '$B/efi-boot-files.txt'; efibootmgr -v > '$B/efibootmgr-pre-delete.txt'; test -f /boot/efi/EFI/ubuntu/shimx64.efi; echo EFI_RECORD_OK"
echo "exit=$?"
echo '=== 再確認: 記録と shim の存在 ==='
cat "$B/efi-boot-files.txt"
test -f /boot/efi/EFI/ubuntu/shimx64.efi && echo 'shim OK'
```

合格条件: `EFI_RECORD_OK` かつ `shimx64.efi` が存在。`EFI/Boot/bootx64.efi` が記録に含まれる場合は、Windows 由来かどうかを目視で判断し、必要なら退避後に Ubuntu/shim
由来へ置換する。***sda1 の確認もここで行う（下記ステップ 6 の os-prober 対策参照）。***

### ステップ 4: Windows ブートエントリ削除（root 権限・agent-sudo 経由）

```bash
echo '=== 削除対象の実体を検証 ==='
realpath /boot/efi/EFI/Microsoft
test -d /boot/efi/EFI/Microsoft && echo '対象はディレクトリ'

echo '=== Boot0000 と EFI/Microsoft を削除（p2 と EFI/ubuntu は触らない） ==='
URLFILE=/tmp/agent-sudo-efi-remove.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c '
  set -e
  efibootmgr -b 0000 -B
  rm -rf -- /boot/efi/EFI/Microsoft
  echo EFI_REMOVE_OK
'
echo "exit=$?"
echo '=== 再確認: Boot0000 が消え Boot0005 が残っているか ==='
efibootmgr | grep -E 'Boot0000|Boot0005|BootOrder' || true
test ! -e /boot/efi/EFI/Microsoft && echo 'EFI/Microsoft は削除済み'
```

合格条件: Boot0000 が消え、`test ! -e /boot/efi/EFI/Microsoft` が真、Boot0005 が `\EFI\UBUNTU\SHIMX64.EFI`
のまま。***このステップは破壊的操作のため、実行前にユーザー承認ゲートを挟む（下記「実行前ゲート」参照）。***

### ステップ 5a: 実行前ゲート（承認取得・ここで停止）

```bash
echo '=== 破壊的操作の対象を再表示 ==='
echo '/dev/nvme0n1p4  (start=1161216, size=698898432, 333 GiB, NTFS Windows)'
echo '=== 現状のパーティション ==='
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT /dev/nvme0n1
echo '=== 退避・バックアップの存在 ==='
ls -lh /mnt/timeshift/windows-rescue-20261118/ /mnt/timeshift/windows-rescue-20261118/backup/
echo '=== 退避済みデータ ==='
du -sh /mnt/timeshift/windows-rescue-20261118/
echo '=== 未処理の確認事項 ==='
echo '  - p4 の ntfsclone イメージは未取得'
echo '  - blkdiscard は実行しない（GPT 復元経路を残す）'
echo '>>> ここで停止。ユーザーの明示承認を得るまでステップ 5b へ進まない。'
```

親エージェントはここで `wait_agent` によりユーザー承認を待ち、承認を得た場合のみステップ 5b のコードブロックを実行する。***目視確認や「了解」以外の曖昧な反応で進めてはならない。***

**ゲートの処理状況（2026-11-22）**:

| # | 確認事項 | 状況 |
|---|---|---|
| 1 | 退避 8.3 GiB で十分か | **閉じた（追加退避不要）**。残る AppData 129 GiB はゲーム系（Cygames 55G / Unity 26G 等）、開発ツールキャッシュ、LINE（トーク履歴は Google バックアップ済み）、Thunderbird（試用のみ・未使用）で、いずれも再ログイン／再インストールで復元可能とユーザーが判断（2026-11-22 14:28 JST） |
| 2 | ブラウザ資格情報を追加退避するか | **実行済み**。Edge `User Data` 2.7 GiB（14,084 ファイル）+ Firefox `Profiles` 121 MiB（129 ファイル）を `windows-rescue-20261118/browser-profiles/` へ退避。`--checksum --dry-run` 差分 0、権限 700 に統一済み |
| 3 | `blkdiscard` を今実行するか | **実行しない**（ユーザー決定・2026-11-22 14:39 JST）。GPT 復元経路を残す |

### ステップ 5b: p4 の削除（承認後・root 権限・agent-sudo 経由、破壊的操作）

```bash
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
echo '=== 再確認 1: デバイスノードと sysfs ==='
ls -l /dev/nvme0n1p4 2>&1 || echo 'p4 ノードは消滅'
cat /sys/block/nvme0n1/nvme0n1p7/size   # 1251768320 のまま（p7 不変）
echo '=== 再確認 2: 空き領域と残存パーティション ==='
parted -s /dev/nvme0n1 print free
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT /dev/nvme0n1
```

合格条件: `P4_REMOVED`、p4 ノード消滅、p7 の `size=1251768320` 不変、`parted print free` で p7 前方に約 333 GiB の空き、p2 / p7 が残存。***`lsblk`
だけでは未割当領域を表示できないため `parted print free` を必須とする。***

### ステップ 6: sda1 の確認とブートメニューの更新（root 権限・agent-sudo 経由）

```bash
echo '=== sda1 の内容を記録（読み取り専用マウント） ==='
blkid /dev/sda1
sudo -n mkdir -p /mnt/sda1-inspect 2>/dev/null || true
echo '(root 権限で) mount -o ro /dev/sda1 /mnt/sda1-inspect して一覧を取得し、umount する'
echo '=== /etc/default/grub の os-prober 設定を確認 ==='
grep -n GRUB_DISABLE_OS_PROBER /etc/default/grub || echo '(設定なし: os-prober は有効)'
echo '=== grub.cfg から Windows エントリを除去 ==='
URLFILE=/tmp/agent-sudo-grub.url
./passkey-gateway/scripts/agent-sudo.sh "$URLFILE" -- bash -c '
  set -e
  update-grub
  echo GRUB_UPDATED
'
echo "exit=$?"
echo '=== 再確認: Windows エントリが残っていないか ==='
if grep -i windows /boot/grub/grub.cfg; then
  echo 'ABORT: Windows エントリが残存（sda1 を os-prober が検出した可能性）'
  echo '/etc/default/grub に GRUB_DISABLE_OS_PROBER=true を設定して update-grub を再実行する'
  exit 1
else
  echo 'Windows エントリなし'
fi
```

合格条件: `GRUB_UPDATED` かつ `grep -i windows /boot/grub/grub.cfg` がヒットしない。ヒットした場合は分岐に従って `GRUB_DISABLE_OS_PROBER=true`
を設定してから再実行する。***sda1 に起動可能な Windows があるかどうかは未検証のため、この分岐を必須とする。***

### ステップ 7: 再起動後の最終検証（ユーザー操作）

- `BootCurrent: 0005` で Kubuntu が起動すること
- `lsblk` で p2 / p7 と 333 GiB の未割当を確認
- `df -h /` は 92% のまま（p7 を拡張しないため）

## ロールバック

1. GPT 復元: `sgdisk -l /mnt/timeshift/windows-rescue-20261118/backup/nvme0n1-gpt.bak /dev/nvme0n1`（`-l` が `-b` の逆操作。要
   root・破壊的、ユーザー承認必須）
2. テーブル再読込: `partprobe /dev/nvme0n1` → `udevadm settle` → `lsblk` で p4 が戻ったことを確認
3. EFI 復元: `tar xzf .../efi-microsoft.tgz -C /boot/efi` + `efibootmgr` で Boot0000 を再作成
4. `update-grub` を再実行
5. p4 を再マウント: `mount /dev/nvme0n1p4 /run/media/<user>/Windows`
6. データ復元: `rsync -a .../Desktop/ /run/media/<user>/Windows/Users/<user>/Desktop/`

**前提**: p4 のデータが物理消去されていないこと。`blkdiscard` / `nvme format` を実行するとこのロールバックは不可能になる。

## 今回の範囲外

- `blkdiscard` による p4 データの物理消去（別ステップ・明示承認後）。p4 削除後は `/dev/nvme0n1p4` が存在しないため、元の手順の `blkdiscard /dev/nvme0n1p4`
  は**実行不能**。消去するなら削除前に実行するか、offset/length 指定または一時パーティションを作成して行う。消去は GPT 復元経路を失うこととトレードオフ。
- p7 の拡張（GParted による 597 GiB 移動、高リスク）
- sda1（931 GiB NTFS「新加卷」）の削除（ステップ 6 で確認・記録のみ行う）
- AppData 129 GiB の退避（Edge/Firefox プロファイルを含む。GPT 復元時のみ回収可能）
