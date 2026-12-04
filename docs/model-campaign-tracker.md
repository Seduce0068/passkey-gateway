---
type: Playbook
title: "モデルキャンペーンの追跡と活用（無料・高速・枠緩和）"
description: "各プロバイダの一時的な無料・高速・クオータ緩和キャンペーンを発見し、低リスク作業へ限定して活用し、終了時に安全に戻す。"
tags:
  - models
  - campaigns
  - quota
  - routing
  - review
generated: 2026-12-04T13:05:00+09:00
status: approved
---

## 目的

プロバイダは定期的に、次のような**一時的なキャンペーン**を出す。

- 無料・無制限（fair use 付き）
- 枠の緩和、レート制限の引き上げ
- 高速モデルの期間限定提供
- 新モデルのプレビュー無料
- オフピーク割引

これらは**バルク作業のコストを下げる**一方で、終了が急で、品質・データ利用・
規約が通常と異なることがある。発見・検証・活用・撤退を定型化する。

## 原則

1. **キャンペーンは一時的な能力**として扱う。既定モデルにしない。
2. **低リスク・大量・可逆**の作業だけに使う。
3. 秘密情報・認証・決済・破壊的操作・最終判断には使わない。
4. データ利用（学習・保持）と規約を確認する。不明なら使わない。
5. 終了日を先に決め、既定モデルへ戻す手順を用意する。
6. アカウント共有・多重取得・レート制限回避をしない。

## 追跡する項目

| 項目 | 内容 |
| --- | --- |
| プロバイダ | opencode / aihubmix / DeepSeek / Google / Anthropic など |
| キャンペーン名 | 公式の名称 |
| モデル ID | `provider/model`。別名や版も |
| 期間 | 開始・終了・延長の有無 |
| 枠 | 無料 / 無制限 / トークン上限 / レート / fair use |
| 速度 | 体感・p50 / p95 レイテンシ |
| 品質 | 代表タスクのスコア |
| データ | 学習利用・保持・ZDR の有無 |
| 認証 | API キー / OAuth / アプリ / 対象プラン |
| 地域・口座 | 利用可能な国・プラン・年齢 |
| 規約 | 自動化・再販・共有の可否 |
| 代替 | 既定モデル / フォールバック |
| 状態 | watch / test / adopt / reject / ended |
| 根拠 | 公式 URL、確認日、実測ログ |
| 終了対応 | 戻す設定、削除する alias、通知日 |

## ライフサイクル

### 1. 発見（Detect）

- 公式: changelog、pricing、limits、status、model docs、ダッシュボードの告知。
- opencode: `opencode models` の差分（`scripts/model-catalog-snapshot.py`）。
- コミュニティ: X、ZENN、Qiita、GitHub Issues / Discussions、HN。
- アカウント: メール・ダッシュボードのバナー（自動スクレイピングはしない）。

### 2. 検証（Verify）

- 期間、対象、枠、レート、fair use を公式で確認する。
- モデル ID と版を固定する。プレビューは特に変わりやすい。
- データ利用（学習・保持）を確認する。不明なら「機密不可」とする。
- 規約で自動化・共有・再販が許されるか確認する。
- 公式発表とコミュニティ情報が矛盾したら、公式を優先する。

### 3. 試験（Test）

代表タスクを 5 つ程度、同じプロンプトで比較する。

| タスク | 見るもの |
| --- | --- |
| 小さなコード修正 | 正確さ、差分の最小性、テスト通過 |
| ログ要約 | 取りこぼし、幻覚、長文耐性 |
| JSON / 表の抽出 | スキーマ遵守、欠損、型 |
| 日本語の文章 | 文体、指示追従、冗長さ |
| レビュー | 指摘の妥当性、重大度、誤検知 |

測る項目: p50 / p95 レイテンシ、成功率、429、品質 1〜5、トークン消費、コスト。
比較の基準は既定のワーカー（DeepSeek V4.1 Flash）と、必要なら Neon。

### 4. 活用（Adopt during campaign）

- **キャンペーン枠**を 1 つだけ作る。既定モデルは変えない。
- 使う作業:
  - 大量の検索・下読み・ログ要約
  - 下書き、テストデータ、コード検索
  - 一次レビュー（最終承認ではない）
- 使わない作業:
  - 秘密情報・個人情報
  - 認証・決済・公開 API
  - 削除・移行・本番設定
  - 法務・契約・最終判断
- 同時実行数と総トークンに上限を置く。「無制限」を無限消費と解釈しない。
- 429・タイムアウト・品質低下時は、自動で既定モデルへフォールバックする。

### 5. 監視（Monitor）

- キャンペーン中は週次で、レイテンシ、失敗率、429、品質を確認する。
- 終了 3 日前に通知し、延長の有無を確認する。
- 予算・枠の消費が想定を超えたら、即座に停止する。

### 6. 撤退（Revert / Retire）

- 終了日以降は alias を削除し、既定モデルへ戻す。
- 設定・ドキュメント・テストからキャンペーン名を外す。
- 結果を台帳に残す（adopt / reject / ended）。
- 同じキャンペーンが再開したときのために、評価結果を再利用する。

## ルーティング

| レーン | 用途 | モデル例 | 制約 |
| --- | --- | --- | --- |
| campaign | 低リスクのバルク | 無料・高速・枠緩和モデル | 上限、フォールバック、秘密禁止 |
| baseline | 通常の実装・テスト | DeepSeek V4.1 Flash | 安定既定 |
| high-risk | 認証・決済・監査 | Claude Opus 5.5 | 回数制限、人間確認 |

- キャンペーン枠は **baseline を置き換えない**。並列の追加枠として使う。
- タスクの入口で「秘密を含むか」「破壊的か」「最終判断か」を判定し、
  該当するなら campaign レーンに流さない。
- モデル名は設定の alias に寄せ、切り替えを 1 箇所で行う。

## 既知の候補

| キャンペーン | モデル | 状態 | 根拠 / 次の行動 |
| --- | --- | --- | --- |
| opencode の hy4 flash free（無制限） | `console-openrouter/tencent/hy4-flash` / `console-deepinfra/tencent/Hy4-flash` / `aihubmix/hy4-preview` | **ended / 未確認** | ユーザー報告。現行の無制限キャンペーンは未確認。公式告知と `opencode models` を確認 |
| aihubmix の `*-free` 群 | `aihubmix/*-free` | **watch** | 現行カタログに複数。無料の条件・期間・データ利用は未確認 |
| DeepSeek オフピーク | `deepseek-v4.1-flash` | **watch** | ピーク時間は 2 倍。時間帯をずらすと安い（キャンペーンではなく価格差） |

> 2026-12-04 時点の `opencode models` では 52 件が `free` を含む。
> すべてがキャンペーンではない。公式の期間・条件を確認してから登録する。
>
> `hy4` の正式名・提供元・期間は未確認。推測で断定しない。

## 自動化

- `scripts/model-catalog-snapshot.py`
  - `opencode models` を snapshot し、前回との差分を Markdown にする。
  - `free` / `flash` / `preview` / `trial` / `unlimited` を含むモデルを強調する。
  - 出力: `~/.local/share/ai-env-review/models/YYYY-MM-DD-HHMMSS{-diff.md,.txt}`
- 週次: `ai-env-signal-weekly.timer`（月曜 08:00）の前後で実行する。
- 公式の期間・枠は自動取得しない。**必ず公式ページで確認**する。

## アンチパターン

- キャンペーン模型を既定モデルに固定する。
- 「無制限」を理由に無限ループ・大量並列を走らせる。
- 秘密情報を無料枠へ送る。
- 期間・データ利用を確認せずに採用する。
- アカウントを増やして枠を回避する。
- 終了日を管理せず、ある日突然失敗する。
- 品質を測らずに速度だけで採用する。
- キャンペーン名をコードに直書きする。

## 関連

- `docs/model-orchestration-review-design.md`
- `docs/ai-info-collection-method.md`
- `docs/ai-env-improvement-log.md`
- `docs/ai-env-self-improvement-loop.md`

## 参照

- [opencode](https://opencode.ai/)
- [DeepSeek API Pricing](https://api-docs.deepseek.com/quick_start/pricing)
- [Google AI Studio Pricing](https://ai.google.dev/pricing)
- [Anthropic Pricing](https://www.anthropic.com/pricing)
