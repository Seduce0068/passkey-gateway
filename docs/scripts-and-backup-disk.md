---
type: Reference
title: "スクリプト正本一覧とオフサイトバックアップディスク識別子"
description: "監視・バックアップスクリプトの正本パスと退避済み旧ファイルの置き場所、外付けディスクの識別子を記録する。"
tags:
  - scripts
  - backup
  - operations
generated:
  by: agent
  at: "2026-11-29T14:58:00+09:00"
status: approved
---

## 目的

`scripts/` 内の正本ファイルと、旧 `.bak` / `.preserve` ファイルのアーカイブ先を明確にする。
あわせてオフサイトバックアップ先ディスクの識別子を記録し、復元時の参照先を固定する。

## 正本ファイル一覧

| 正本 | 役割 |
| --- | --- |
| `../scripts/watchdog.sh` | ゲート死活監視・異常時復旧（systemd unit） |
| `../scripts/backup-offsite.sh` | オフサイトバックアップ取得（毎日04:00） |
| `../scripts/verify-backup.sh` | バックアップ深部検証（毎週月曜05:00） |
| `../scripts/health-report.sh` | 21項目の日次点検（毎日08:00） |

## アーカイブ済み旧ファイル

以下は `docs/archive/` へ**移動のみ**行い、削除していない。
編集・実行の対象にしないこと。

- `archive/backup-offsite.sh.bak-20261110-194206`
- `archive/backup-offsite.sh.prehelper-164000`
- `archive/watchdog.sh.bak-20261122`
- `archive/watchdog.sh.preserve-164203`
- `archive/verify-backup.sh.bak-20261110-194848`

## オフサイトバックアップディスク識別子

| 項目 | 値 |
| --- | --- |
| デバイス（USB接続時） | `/dev/sdb1` |
| UUID | `4011f2a9-a538-4b6e-ac04-7a0fa58a6559` |
| ラベル | `TS-BACKUP` |
| ファイルシステム | ext4 |
| マウント先 | `/mnt/timeshift`（fstab に `nofail`） |
| 保存先 | `/mnt/timeshift/dsh-passkey-backup/auto-<日時>/` |

`backup-offsite.sh` は `/dev/disk/by-uuid/$uuid` の存在でディスク接続を判定する。
詳細は [timeshift-decision.md](timeshift-decision.md) と
[backup-restore.md](backup-restore.md) を参照。

## 関連

- [INDEX.md](INDEX.md)
- [backup-restore.md](backup-restore.md)
- [timeshift-decision.md](timeshift-decision.md)
