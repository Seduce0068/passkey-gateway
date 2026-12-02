---
type: Report
title: "パスキーとキャッシュの並列監査（2026-12-01）"
description: "エージェントチーム4観点で監査し、修正した2件と未完了1件、確認した安全性の要点をまとめた記録"
tags:
  - passkey
  - cache
  - audit
generated:
  by: dsh-agent
  at: "2026-12-01T22:05:00+09:00"
verified:
  by: dsh-agent
  at: "2026-12-01T22:03:00+09:00"
status: stable
---

## 実施体制

サブエージェント4件を並列起動した。使用モデルは
`opencode-go/beam-free`（無料・設定レビュー2件）と
`opencode-go/deepseek-v4.1-flash`（従量・コード解析2件）。

| 担当 | 観点 | 結果 |
| --- | --- | --- |
| gate-security | ゲート設定の安全性 | **未完了**（コンテキスト枯渇） |
| token-pipeline | トークン自動付与の失敗モード | 完了・重大1件 |
| render-bottleneck | 切替時500msの原因 | 完了・原因特定 |
| cache-correctness | 一覧差分/キャッシュの正しさ | 完了・重大2件 |

## 修正したもの（2件、fork の `session-list-delta`）

### 1. トークンが 2 日間届いていなかった（重大）

`mktemp` + `mv` による置換が、Caddy の bind mount の inode を固定したまま
新しいファイルを作っていた。ホストとコンテナで inode もハッシュも不一致で、
コンテナは **2026-11-29 15:33 のトークン**を配り続けていた。

- 修正: 同一 inode への上書きに変更（`dsh-token-export.sh`）
- 反映: Caddy を再作成して bind mount を解決し直した
- 検証: inode 一致・sha256 一致・`:3081` が公開トークンを 303 で受理
- 記録: `token-bind-mount-stale-2026-12-01.md`

### 2. キャッシュ障害が一覧全体を落としていた（高）

`listDelta` が disposable なスナップショットを `await table.put(...)` で
無防備に書いていた。ディスク満杯・読み取り専用・backend 隔離のいずれかで
**権威データである一覧の read が失敗**する。差分導入前は list に
durable 書き込みが無かったため、このブランチが持ち込んだ退行。

- 修正: put と delete を best-effort 化し、失敗時は `full: true` で返す
  （cursor を渡さないのでクライアントは次回フルを取り直す）
- テスト: ホスト spec に `full` マーカーの検証を追加（未検証だった穴）
- コミット: `eb8ff3d056`

### 3. 差分の新規行が末尾に並んでいた（中）

`applyListDelta` が新規行を配列末尾に push していたが、ホストは
`updatedAt` 降順で返す。他ウィンドウで作ったセッションが一覧の最下部に
現れ、フル取得まで直らなかった。

- 修正: 差分適用後もホストと同じ `updatedAt` 降順に揃える
  （差分の結果がフル応答と一致することを保証する）
- テスト: 順序の回帰テストを追加
- コミット: `bfd07fcfb2`

## 原因を特定したもの（未修正）

セッション切替が遅い原因は **設計上の再マウント**だった。
`scoped-slots.tsx:1114-1121` に「Per-session remount rides this key」と
明記されており、切替のたびにチャット全体が作り直される。
詳細と修正方針は `dsh-session-switch-root-cause-2026-12-01.md`。

## 自分で確認した安全性の要点

`gate-security` が完走しなかったため、認証境界だけは親が確認した。

- `:8445` に**認証を要求しない包括ハンドラは無い**。
  最終 `handle` は `forward_auth` を通る
- 認証なしで通るのは `@publicPwa`（`/sw.js`、`/manifest.webmanifest`、
  `/pwa/*` の画像・フォント・CSS・JS・JSON）だけで、静的アセットに限定
- `/gate-done` は `forward_auth` を通る
- `/` は `@native_passkey` として個別に扱われ、そこでも `forward_auth` を通る

## 未完了・未検証

- **gate-security がコンテキスト枯渇で未完走**。sudo helper の引数検証、
  Caddy のログへのトークン記録、oauth2-proxy の `rd` の扱いは未確認
- ドキュメントと実装の不一致を1件発見: `AGENTS.md` は Cookie を
  `SameSite=None` と書いているが、`compose.trial.yaml:89` は
  `--cookie-samesite=lax`。意図的な変更か記載漏れかは未確認
- キャッシュ側の残りの指摘（cursor の冪等性、TTL の読み取り時判定、
  `removed` の principal 束縛、表示ヒントの行検証）は未着手
- テストスイートには**既存の失敗が28件**ある（`session-controller` 全体で
  1182 件中 28 件）。変更前のコミットでも同数失敗することを確認済みで、
  今回の変更が原因ではない
