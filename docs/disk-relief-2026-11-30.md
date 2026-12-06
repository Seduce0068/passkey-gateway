---
type: Runbook
title: "ディスク逼迫の解消（2026-11-30）"
description: "root 使用率 93% の原因を特定し、再生成可能な Rust ビルドキャッシュを解放して 77% まで下げた記録"
tags:
  - ops
  - disk
  - health
generated:
  by: dsh-agent
  at: "2026-11-30T02:00:00+09:00"
verified:
  by: dsh-agent
  at: "2026-11-30T01:59:00+09:00"
status: stable
---

## 症状

ヘルスレポートが `root disk used WARN (92%)`、`memory used WARN (91%)` を出していた。

## 原因

`/home/<user>/document/deepseek-harness/default-workspace/work` が 209 GB を占め、
そのうち `work/dsh-gpui-client-poc/target` が **142 GB** だった。
同ディレクトリのソースは 536 KB、`.git` は 2.9 MB しかなく、
実体は Rust のビルド成果物だけである。

## 実施

```sh
cd /home/<user>/document/deepseek-harness/default-workspace/work/dsh-gpui-client-poc
cargo clean
```

- 495,480 ファイル / 140.1 GiB を削除、所要 14 秒
- ソースと git 履歴は無傷（`git log` で 9fbb5c0 を確認）
- `target/` は再ビルドで復元できる。次回ビルドは時間がかかる

## 結果

| 指標 | 前 | 後 |
| --- | ---: | ---: |
| root 使用率 | 93% | **77%** |
| 空き | 66 GB | **208 GB** |
| memory used | 91% | **59〜60%** |
| ヘルス警告数 | 7 | **5** |

メモリも同時に下がったのは、ビルド時のページキャッシュと Rust の
ワークセットが解放されたためと考えられる（因果は未検証）。

## 併せて直した偽陽性

`serve mappings WARN (4)` は期待値が 3 のまま古かった。
実際の 4 件は 443（旧 `/agent`）、8443（Pocket ID）、8445（DSH）、
8446（opencode ゲート）で、すべて `compose.trial.yaml` に定義がある。
`scripts/health-report.sh` の期待値を 4 に更新し、内訳をコメントに残した。

## 残った警告と対応方針

| 警告 | 状態 |
| --- | --- |
| journal size 4G | 要 root。空き 208 GB で緊急性なし |
| disk pending sectors (smartd 48) | `/dev/sda` のハードウェア兆候。要経過観察 |
| failed system units (1) | 未特定。次回調査対象 |
| boot update failed (status=1) | 未特定。次回調査対象 |
| security scan | `security-scan.log` を確認する必要あり |

## 注意

今後この領域を消す場合は、必ず `target/` のように再生成可能な成果物だけを対象にする。
`~/downloads`（21 GB）や `~/ドキュメント/作業用`（178 GB）は資料の可能性があるため
確認なしに削除しない。
