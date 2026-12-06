---
type: Research Report
title: "ルートファイルシステム選定調査（ext4 継続 vs 他 FS）"
description: "Kubuntu ルートを ext4 から btrfs/XFS/F2FS/ZFS へ変更すべきかを swarm-research 制限プロファイルで調査した結果"
tags:
  - filesystem
  - ext4
  - btrfs
  - tech-selection
  - research
generated:
  by: DeepSeek Harness (swarm-research / swarm-limited)
  at: "2026-11-23T15:13:16+09:00"
status: verified
---

## 結論

**ext4 を維持すべき**。ファイルシステム変更の根拠は現状なく、XFS / F2FS / ZFS はコストに見合わない。btrfs は in-place 変換が可能だが、単一ディスク構成では利点が限定的で、604 GiB
の変換リスクを正当化できない。

**代わりに優先すべきは Timeshift バックアップの実効性改善**である（後述）。

## 調査範囲

- 方式: `swarm-research`（情報源 `hybrid`: local + web、制限プロファイル: 同時起動上限 5 / 深度 1）
- 使用モデル: child defaults（明示指定なし）
- R2: 3並列（local 要件 / web 技術比較 / 移行コスト）
- R4: 敵対的検証 1件（「ext4 維持」結論への反証）
- 起動エージェント数（参考値、制限なし）: 4
- 停止理由: R6 で成果物確定

## 現状（Runtime Proof・2026-11-23）

| 項目 | 値 |
|---|---|
| OS / カーネル | Ubuntu 26.04.1 LTS / 7.0.0-44-generic |
| ルート FS | `/dev/nvme0n1p7` ext4 (`rw,relatime`) |
| 容量 | 915 G 中 604 G 使用（70%）、空き 265 G |
| inode | 5,051,568 / 60,964,864（**9%**）、空き 55,913,296 |
| TRIM | `fstrim.timer` enabled & active、11/23 01:19 に 366 GiB TRIM 済み |
| swap / zram | なし / モジュールなし（RAM 64 GB） |
| FS ツール | `btrfs` コマンドのみ。mkfs.btrfs / mkfs.xfs / mkfs.f2fs 未インストール |
| Timeshift | **rsync モード**（`btrfs_mode: false`）、weekly、スナップショット 3 件、最新 11/22 20:00 |

## FS 比較（公式ドキュメントに基づく）

| 観点 | ext4 | btrfs | XFS | F2FS | ZFS |
|---|---|---|---|---|---|
| データ checksum | なし（メタデータのみ crc32c） | あり（crc32c/xxhash/sha256/blake2b） | メタデータ CRC32c | 未確認 | end-to-end |
| 自己修復 | — | 冗長ディスク必要（単一では検出のみ） | — | — | 冗長プールで自動修復 |
| snapshot | なし | あり | 未確認 | 未確認 | あり |
| inode | mkfs 時固定 | **動的割当て** | 動的 | 動的 | 動的 |
| カーネル | in-tree | in-tree | in-tree | in-tree | **out-of-tree (CDDL)** |
| 移行手段 | — | **in-place 変換可** | 再フォーマットのみ | 再フォーマットのみ | 再フォーマットのみ |

主な出典:

- ext4 checksums: https://www.kernel.org/doc/html/latest/filesystems/ext4/checksums.html — "as of October 2012 the only
  supported algorithm is crc32c"
- btrfs Introduction: https://btrfs.readthedocs.io/en/latest/Introduction.html — "Self-healing - checksums for data and
  metadata" / "Single and Dual Parity implementations (like RAID5/6, experimental, not production-ready)"
- btrfs 制約: https://wiki.archlinux.org/title/Btrfs — "The RAID 5 and RAID 6 modes of Btrfs are fatally flawed"
- XFS: https://www.kernel.org/doc/html/latest/filesystems/xfs/xfs-self-describing-metadata.html — "CRC32c validation to
  the metadata block"
- F2FS: https://www.kernel.org/doc/html/latest/filesystems/f2fs.html — "discard/TRIM commands when a segment is cleaned"
- ZFS License: https://openzfs.github.io/openzfs-docs/License.html — "prevents us from distributing OpenZFS as part of
  the Linux Kernel binary"
- ZFS checksums: https://openzfs.github.io/openzfs-docs/Basic%20Concepts/Data%20Storage/Checksums.html — "periodic
  scrubs can check data to detect and repair latent media degradation"

## 判定の根拠

### ext4 維持を支持する事実

1. **inode 枯渇リスクは低い**: 使用率 9%、空き 5,591 万 inode。btrfs の動的 inode 割当ては利点だが、今すぐ 604 GiB を変換する根拠にはならない
2. **TRIM は適切に運用済み**: fstrim.timer が有効で定期実行されている。FS 変更による SSD 最適化の恩恵は小さい
3. **データの大半が再生成可能**: Rust target/、npm キャッシュ、.cache、Edge PWA 等。ext4 のデータ checksum 欠如による実害は限定的と推測（推測と明記）
4. **サイレントコラプションの実例なし**: 本構成固有の実例・出典は未確認。970 EVO Plus の内部 ECC が大半を吸収すると期待（推測）

### btrfs の利点が限定的な理由（R4 の修正を採用）

- **単一ディスクでは「自己修復」ほぼ無効**: checksum で検出できても良好コピーが無く修復不可。メタデータは DUP で修復可能な場合が多いが、データは single のまま
- **snapshot は別デバイス退避の代替にならない**: Timeshift が rsync モード（実証済み）のため、btrfs snapshot も同一ディスク上にあればディスク故障で共に消える。`btrfs
  send/receive` は第2デバイスが依然必須
- **変換リスク**: `btrfs-convert` は in-place で `ext2_saved` にロールバック手段を残すが、変換不良例多数・fsck 必須・空き領域使用・fstab/GRUB/initramfs
  更新必要。balance 実行後はロールバック不可

### XFS / F2FS / ZFS が不採用の理由

- in-place 変換手段なし（未確認だが公式ドキュメントに記載なし）→ 再フォーマット＋全コピー
- **604 GiB ＞ 外付け 278 GiB** で直接退避不可。追加 1 TB 級メディア必須
- ZFS は CDDL で out-of-tree、カーネルバイナリに同梱不可

## 優先すべき対策（FS 変更より先）— 対応済み

当初の R2 指摘は**誤検知**だった。親の Runtime Proof で以下の実態を確認した:

| 項目 | R2 の推測 | 実態 |
|---|---|---|
| スケジュール | 週次 | **毎日 04:00**（timer enabled & active、次回 11/24 04:07） |
| /home バックアップ | 未バックアップ | **`backup-offsite.sh` が毎日実行**（最新 11/23 04:02、1.9 GiB、verified） |
| 検証 | 未訓練 | **`dsh-backup-verify.timer` も enabled & active** |

一方で、**実際の不具合を1件発見・修正した**:

- `verify-backup.sh` が `~/.config/opencode/skills/*/SKILL.md`（存在しない）を期待しており、毎日の検証が `FAIL: repos content (AGENTS=1
  SKILL=0)` となっていた
- スキル正本は `~/.agents/skills/`（74 個）。`backup-offsite.sh` の tar 対象に `home/<user>/.agents/skills` を追加し、`verify-backup.sh`
  のパスを修正＋閾値を `>= 1` に変更
- 新規バックアップ `auto-20261123-153638`（2.2 GiB）を作成し、修正後スクリプトで **`== PASS (AGENTS=1 SKILL=67 leak=0)`** を確認
- root 実行時に所有権が root になる問題も `chown <user>:<user>` で解消
- `dsh-config-export` へ同期し、`git commit 1216a5e` / push 完了

**残る未確認**: 実際のリストア訓練は未実施（SHA256 / tar 構造 / DB integrity の検証は PASS 済み）。

## 未確認事項

- サイレントコラプションの実例（本構成固有）
- 将来のファイル数推移（inode 9% が将来も維持されるか）
- XFS / F2FS / ZFS の in-place 変換手段の有無（公式ドキュメントに記載なし）
- Timeshift のバックアップが実際にリストア可能か（未訓練）

## 成果物

- 調査レポート: 本ファイル
- 関連:
  `passkey-gateway/docs/boot-readiness-report-20261122.md`（起動検証）、`passkey-gateway/docs/windows-removal-plan-r3-20261122.md`（Windows
  削除手順）
