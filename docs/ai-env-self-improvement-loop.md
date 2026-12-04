---
type: Playbook
title: "AI 環境の自己改善ループ"
description: "週単位で進化する AI 環境のベストプラクティスとアンチパターンを、観測・実験・採用・測定・退役のループで取り込む。"
tags:
  - ai-environment
  - self-improvement
  - loop
  - best-practices
  - anti-patterns
generated: 2026-12-04T11:00:00+09:00
status: approved
---

## 目的

AI 環境のベストプラクティスとアンチパターンは週単位で変わる。
ニュースを追うだけでは環境が散らかり、取り込まないと陳腐化する。
**小さく試し、測って採用し、使わなければ退役する**ループを回す。

## 信号とテレメトリ

- **信号（signal）**: 判断を変えうる観測すべて。公式 release、Issue、コミュニティ、
  インシデント、レビュー指摘、インベントリの警告、テレメトリの異常を含む。
- **テレメトリ（telemetry）**: 実行時に継続生成される計測（logs / metrics / traces）。
  信号の一部であり、信号全体ではない。
- 外部信号: release notes、docs、changelog、GitHub Issues、コミュニティ、セキュリティ勧告。
- 内部信号: テレメトリ、インシデント、レビュー指摘、インベントリ差分、ユーザーの不快感。
- ループでの役割:
  - Observe は外部信号と内部信号の両方を見る。
  - Measure はテレメトリを主に使い、実験の before/after を定量化する。
- 現状のテレメトリ: 日次ヘルス、設定監査、systemd ログ、usage API、WAF イベント、
  MCP の失敗。統一パイプラインは未構築で、各レポートを突き合わせている。

## ループ

| 段階 | 頻度 | 内容 | 成果物 |
| --- | --- | --- | --- |
| 1. Observe | 週次 30 分 | 公式・コミュニティ・内部のシグナルを集める（`docs/ai-info-collection-method.md`） | シグナルダイジェスト |
| 2. Triage | 週次 15 分 | 公式/コミュニティ/誇大/アンチパターンに分類し、watch/test/adopt/reject を決める | 改善ログの行 |
| 3. Experiment | 1〜2 週間 | 1 変更だけ試す。仮説・指標・ロールバックを先に書く | 実験ノート |
| 4. Adopt / Reject | 月次 | 結果を見て採用・却下。設定・文書・チェックリストへ反映 | コミット、改善ログ |
| 5. Measure | 月次 | 品質・コスト・レイテンシ・快適さの before/after | 指標 |
| 6. Retire | 四半期 | 使われないルール・スキル・設定をアーカイブ | 退役記録 |
| 7. Meta-review | 四半期 | ループ自体を見直す | 運用変更 |

## 情報源と証拠の階層

収集の具体的な手順・クエリ・RSS・台帳は `docs/ai-info-collection-method.md` に従う。
ここでは証拠としての強さだけを定義する。

1. 公式 docs / spec / changelog / release notes
2. 自分のリポジトリでの再現テスト
3. メンテナの明示的な発言（Issue / Discussion）
4. コミュニティの再現報告（手順と結果があるもの）
5. ブログ・意見（ポインタとしてのみ。単独で採用しない）

- 公式とコミュニティが矛盾したら、公式を優先し、差分を記録する。
- 「1 週間で変わった」ものは、まず **watch** に置き、1 週間後に再評価する。
- セキュリティ・認証・決済・データ破壊に関わる変更は、実験ではなくレビューを通す。

## 実験のルール

- 1 実験 = 1 変更。同時に走らせる実験は最大 3 つ。
- 仮説、指標、成功条件、ロールバック、期限を先に書く。
- 指標は 1〜2 個に絞る（例: 受け入れタスクの成功率、1 タスクのコスト、会話トークン、
  応答時間、指示追従の主観評価）。
- 2 週間で差が出なければ「保留」または「却下」。惰性で残さない。
- 失敗した実験も記録する。同じ提案を繰り返さないため。

## アンチパターン（ループ自体）

- 新しさだけで採用する（hype-driven）
- 複数の変更を同時に入れて、何が効いたか分からなくする
- ベースラインを取らない
- ロールバックを用意しない
- ブログの引用を一次情報として扱う（source laundering）
- ルールを追加する速度が、退役する速度を上回る
- 実験の期限を決めず、ずっと watch に置く
- 効果のない設定を「念のため」で残す

## 成果物

- 改善ログ: `docs/ai-env-improvement-log.md`
- 週次シグナル: `~/.local/share/ai-env-review/signals/YYYY-WW.md`
- 実験ノート: `docs/ai-env-experiments/YYYY-MM-DD-<name>.md`
- 月次・四半期レビュー: `docs/ai-environment-review-*`

## 既存レビューとの関係

- セキュリティレビュー: 露出・認証・権限・資格情報（週次/月次）
- AI 環境レビュー: 快適さ・整頓・効率・品質・標準との乖離（月次/四半期）
- 自己改善ループ: 上記レビューへ **入力** を渡す。採用判断は月次、観点の見直しは四半期。

## 週次シグナル収集の例

- 自動収集: `scripts/ai-env-signal-scan.py`（`ai-env-signal-weekly.timer`、毎週月曜 08:00）。
  出力: `~/.local/share/ai-env-review/signals/YYYY-Www.md`。
- 自動化するのは収集まで。Triage と採用は人間 / エージェントが行う。

```bash
python3 scripts/ai-env-signal-scan.py
gh release list -R sst/opencode --limit 5
gh release list -R deepseek-ai/deepseek-harness --limit 5
gh release list -R modelcontextprotocol/modelcontextprotocol --limit 5
gh search issues --repo sst/opencode "best practice" --limit 5
gh search issues --repo deepseek-ai/deepseek-harness "anti-pattern" --limit 5
```

- 公式 changelog / docs の「What's new」「Deprecations」を確認する。
- モデル提供元（Google / Anthropic / DeepSeek / OpenAI）の release notes を確認する。
- 気になったものは、その場で採用せず改善ログに 1 行で残す。

## 指標

- watch → test → adopt の変換率
- 実験の成功率と平均所要時間
- 採用後のロールバック率
- AGENTS.md の行数・バイト、スキル数、MCP 数
- 1 タスクのコスト・時間・成功率
- 「同じ失敗の再発」件数

## 開始時の運用

- 週次: 30 分の Observe + Triage。シグナルは 0〜3 件に絞る。
- 月次: 実験の採用/却下を 1 回だけ決める。
- 四半期: ループと観点をまとめて見直す。
- 最初の 1 か月は「採用 0 件」でもよい。watch と却下の記録が資産になる。
