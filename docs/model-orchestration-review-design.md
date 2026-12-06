---
type: Playbook
title: "モデル編成とレビュー設計（Neon / DeepSeek / Claude）"
description: "Gemini 4 Neon をオーケストレーター、DeepSeek をワーカー、Claude を高リスク用途に限定し、クオータと規約を考慮してレビューを設計する。"
tags:
  - models
  - orchestration
  - review
  - quota
  - antigravity
generated: 2026-12-04T10:45:00+09:00
status: approved
---

## 前提（2026-12-04 時点）

| モデル | 位置づけ | 主な事実 |
| --- | --- | --- |
| Gemini 4 Neon | オーケストレーター / プランナー | Antigravity の Orchestrator 既定。1M context（API）/ 512K（Antigravity）。$3/$15 per 1M、cached $0.15。Low〜xhigh の 4 段階 |
| Gemini 4 Carbon | 最深の長期作業 | Neon より深いが高コスト。Pro/Ultra |
| Gemini 4 Hydrogen | 高速エグゼキューター | 全プラン。Antigravity の既定 executor |
| DeepSeek V4.1 Flash | ワーカー / バルク | 1M context、$0.15/$0.60、cache $0.003、training false / ZDR true。ピーク 2 倍 |
| Claude Opus 5.5 | 高リスクの計画・最終レビュー | 長期 agentic coding、コードベース監査、移行、複雑系、vision/computer use。Pro/Ultra、独立枠 |
| Claude Sonnet 5.5 | 整った実装・文書・反復レビュー | スコープの明確な実装、bug fix、資料、デザイン、反復調査。Pro/Ultra、独立枠 |
| Claude Fable 5.2 | 最難関（Antigravity 外） | Anthropic の最上位。Antigravity のモデル表には無い |

## 役割分担

| 役割 | 第一候補 | 代替 | 使わない場面 |
| --- | --- | --- | --- |
| 計画・分解・統合 | **Neon**（high / 必要なら xhigh） | Carbon（最深）、Claude Opus 5.5（高リスク時） | 単純な一問一答 |
| 実装・探索・テスト | **DeepSeek V4.1 Flash** | Hydrogen（Antigravity 内）、Sonnet 5.5（仕上げ） | 長期の設計判断、法務・契約 |
| 広いレビュー | **DeepSeek**（並列・観点別） | Sonnet 5.5（反復レビュー） | 最終責任をモデルだけに持たせる |
| 高リスク最終レビュー | **Claude Opus 5.5** | Sonnet 5.5（軽い場合） | 大量のファイル読み、雑な二重チェック |
| 文書・スライドの仕上げ | **Sonnet 5.5** | Neon | 大量の下書き |
| Vision / computer use | **Claude Opus 5.5** | Neon | DeepSeek 単独 |

## Effort / thinking levels

| モデル | 既定 | 使い分け |
| --- | --- | --- |
| DeepSeek V4.1 Flash | `high` | `low`=50 / `high`=75 / `max`=100。`medium`・`high`・`xhigh` は high に写像、`max` だけ max。ワーカーは high を既定にし、low は検索・整形・再試行可能な探索、max は難所か失敗後だけ |
| Gemini 4 Neon | `high` | Low=単純編集/チャット、Medium=日常、High=コーディング/agent、Extra=難所。xhigh はコストと遅延が増える |
| Claude Opus 5.5 | `medium` | medium=通常、high=難所、xhigh/max=最難関。high を超えると大きいモデルに近いコスト |
| Claude Sonnet 5.5 | `medium`〜`high` | low/medium=会話・明確な実装、high=文書・難しめの実装 |

### DeepSeek の注意

- 公式の既定は high。`medium` / `high` / `xhigh` は high に丸められる。
- max は思考トークンが増え、agent の軌跡が 1.6〜1.8 倍、コストは high の約 2 倍
  （Writing ベンチ）。60〜80 で品質の大部分が取れるという報告もある。
- ワーカーは **High を安定既定**にし、max は「やり直しのコストが高い」場合だけ。
- ピーク（平日 01-04Z / 06-10Z = JST 10:00-13:00 / 15:00-19:00）は 2 倍。

## ワーカーハーネス

- ワーカーは **DSH を既定**にする。理由:
  - `create_goal` / goal rounds、workflow / subagent、fresh context、`reasoningEffort`、ACP。
  - 第三者の `dsh-swarm` は master/worker、fast/standard/smart の tier、reviewer、
    synthesizer、最大 16 タスクの実装例。
- 親は opencode（TUI・対話・統合）を使い、長い並列作業は DSH worker に渡す。
- ローカルの DSH profile は `reasoningEffort: high` を設定済み。
- 注意: DSH は alpha。profile の drift、goal の暴走、MCP の二重管理に注意し、
  `maxTotalAgents` / goal rounds / 停止条件を決める。

## クオータ規律

### Antigravity / Google AI Pro

- Gemini 枠は **5 時間ごとに回復 + 週次上限**。複雑なタスクほど多く消費する。
- Claude は **別枠**で、公式はサイズを公開していない。二次計測では Pro で約 $5/週、
  Gemini 枠の約 1/20 という報告がある（**二次情報**。公式値として扱わない）。
- Claude は **非トライアルの有料 Pro** で利用可。トライアルでは使えない。
- Orchestrator の既定は **Neon planner + Hydrogen executor**。Pro/Ultra では
  planner を Carbon / Claude Opus 5.5、executor を Neon / Claude Sonnet 5.5 に変更できる。
- 枠が尽きた後の AI credits は、設定が `Always` だと自動消費する。意図しない限り `Never`。

### Neon / Carbon

- 既定は **high**。xhigh は「難しい移行・設計・デバッグ」に限定する。
- Carbon は「Neon high/xhigh でも足りない最深の長期作業」だけ。
- Antigravity の 512K context を超える場合は API の 1M を検討する。

### DeepSeek

- バルクの探索・実装・テスト・ログ要約に使う。1M context、ZDR、training false。
- ピーク（平日 01-04Z / 06-10Z = JST 10:00-13:00 / 15:00-19:00）は 2 倍。
  コスト重視の大量処理は避ける。

### Claude

- **1 タスク 1〜2 回**を目安にする。計画レビュー 1 回、最終レビュー 1 回。
- 大量のファイル読み、網羅的な探索、単純な修正には使わない。
- 「念のため」「とりあえず」のレビューを禁止する。
- 残量が少ないときは、高リスク（認証・決済・公開 API・データ破壊・大規模移行）だけに温存する。

## キャンペーン枠（一時的な無料・高速・枠緩和）

プロバイダの一時的な無料・無制限・高速・枠緩和は、**キャンペーン枠**として扱う。
既定モデルを置き換えず、追加の並列枠として使う。

- 使う: 大量の検索・下読み・ログ要約、下書き、テストデータ、コード検索、一次レビュー。
- 使わない: 秘密情報、認証・決済・公開 API、削除・移行、法務・契約、最終承認。
- 「無制限」でも同時実行数と総トークンに上限を置く。fair use を守る。
- 429・タイムアウト・品質低下時は、既定モデルへ自動フォールバックする。
- 終了日と撤退手順を先に決める。alias を 1 箇所で切り替える。
- データ利用（学習・保持）と規約を確認する。不明なら機密を送らない。
- 発見と評価の詳細: `docs/model-campaign-tracker.md`

### キャンペーンを見るときの順序

1. 公式の changelog / pricing / limits / status で期間・枠・対象を確認。
2. `opencode models` の差分で新着の `free` / `flash` / `preview` を確認。
3. 代表 5 タスクで latency・品質・失敗率を測る。
4. 低リスク作業だけ campaign レーンへ流す。
5. 終了 3 日前に通知し、既定へ戻す。

## レビュー設計

### Step 0: トリアージ

- リスク: 公開面、認証、決済、データ破壊、契約・法務
- 複雑さ: 曖昧さ、ファイル数、依存、未知の仕様
- コンテキスト: 読む量、長期セッション、圧縮の必要性
- クオータ: Claude 残量、Gemini 枠、DeepSeek のピーク

### Step 1: 計画

- Neon が計画・受け入れ条件・変更対象・検証方法を書く。
- 高リスクなら Claude Opus 5.5 に計画レビューを 1 回だけ依頼する。
- 計画には「触らないファイル」「完了条件」「ロールバック」を含める。

### Step 2: 実行

- DeepSeek ワーカーを観点別に並列起動する。
- 書き込みを伴うワーカーは worktree を分ける。
- 親が統合し、決定論的テストを実行する。

### Step 3: クロスレビュー

- 広さ: DeepSeek を観点別に並列（設計・運用・セキュリティ・テスト）。
- 深さ: Claude Opus 5.5 は高リスクの論点だけに 1 回。
- 統合: Neon が重複・矛盾を吸収し、採用/却下を決める。
- 同じモデルに自分の成果を最終承認させない。

### Step 4: 検証

- build / lint / test / 実機確認を親が実行する。
- モデルの「完了しました」は仮説として扱う。
- Claude のレビューはテストの代替にしない。

### Step 5: クオータと学習

- 使用モデル、回数、概算コスト、残量を記録する。
- Claude を high-value 以外に使った回数を振り返る。
- 月次でクオータ消費、四半期で品質・コスト・レイテンシを比較する。

## タスク別の開始構成

| タスク | 計画 | 実行 | レビュー |
| --- | --- | --- | --- |
| 日常の bug fix / 小機能 | Neon high | DeepSeek high | DeepSeek high + 親のテスト |
| 曖昧な設計 / 中規模移行 | Neon xhigh | DeepSeek high | DeepSeek high + Claude Opus medium/high 1 回 |
| 大規模移行 / 監査 | Carbon xhigh または Claude Opus high | DeepSeek high / Hydrogen | Claude Opus high + Neon 統合 |
| 認証・決済・公開 API | Neon high + Claude Opus medium | DeepSeek high | Claude Opus high + 人間 |
| 文書・スライド | Neon medium | DeepSeek high 下書き → Sonnet high 仕上げ | 親 + Sonnet medium |
| 大量探索・ログ要約 | Neon low/medium | DeepSeek low/high | 親のスポットチェック |

## 規約・データの確認項目

- 利用面: Antigravity の app / CLI / IDE / API など公式の面だけを使う。Consumer UI の自動操作や
  レート制限の回避をしない。
- アカウント: 共有・多重取得でクオータを回避しない。
- 課金: AI credits の自動消費設定を確認する。オーバージのみ承認制にする。
- 第三者モデル: Claude は Antigravity の partner model。Enterprise では管理者の opt-in と
  トークン課金。個人 Pro でも Google One / Antigravity の規約に従う。
- データ: 秘密情報・個人情報を送らない。DeepSeek は training false / ZDR true を確認。
  Google / Anthropic のデータ利用設定を定期的に確認する。
- 出力: モデル名・バージョン・thinking level をレビュー記録に残す。
- 法務: 契約・法務・コンプライアンスはモデルに最終判断させない。人間が確認する。

## 評価と見直し

- 月次: クオータ消費、失敗、レイテンシ、コスト、Claude の high-value 比率。
- 週次（キャンペーン中）: 対象モデルの p50 / p95、成功率、429、品質 1〜5。
- キャンペーン終了時: 既定モデルへ戻したか、alias を削除したかを確認する。
- 四半期: 5〜10 個の代表タスクで Neon / DeepSeek / Claude を比較し、役割を更新する。
- 比較は公開ベンチだけでなく、自分のリポジトリの受け入れ条件で行う。
- モデルの入れ替わりが速いため、四半期ごとにこの表を更新する。

## 参照

- [Gemini 4 Neon（Google
  Blog）](https://blog.google/innovation-and-ai/models-and-research/gemini-models/introducing-gemini-4-neon/)
- [Neon in Antigravity](https://antigravity.google/blog/gemini-4-neon-in-google-antigravity/)
- [Antigravity Models](https://antigravity.google/docs/models/)
- [Antigravity Plans](https://antigravity.google/docs/plans/)
- [Antigravity Pricing](https://antigravity.google/pricing/)
- [Claude Opus 5.5](https://www.anthropic.com/claude-opus-5-5)
- [Claude Sonnet 5.5](https://www.anthropic.com/claude-sonnet-5-5)
- [Claude model selection guide（コミュニティ）](https://claude.dev/blog/which-claude-model-should-you-build-with/)
- [DeepSeek Thinking Mode（公式）](https://api-docs.deepseek.com/guides/thinking_mode/)
- [DeepSeek V4.1 Flash（Hugging Face）](https://huggingface.co/deepseek-ai/DeepSeek-V4.1-Flash)
- [DeepSeek V4.1 Flash effort
  ベンチ（Writing）](https://benchmark.towardsai.com/thinking/openrouter-deepseek-deepseek-v4-1-flash.html)
- [dsh-swarm（DSH の master/worker 実装例）](https://github.com/aaroncarry/dsh-swarm)
- [DSH Workflow（公式 docs）](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/workflow.md)
