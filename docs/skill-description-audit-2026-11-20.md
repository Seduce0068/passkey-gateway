---
type: Report
title: "スキル description 監査（2026-11-20）"
description: "~/.agents/skills の 67 スキルを仕様準拠と起動トリガーの観点で静的監査した結果"
tags:
  - agent-skills
  - skill-audit
  - description
generated:
  by: "dsh-skill-audit"
  at: "2026-11-20T23:55:37+09:00"
verified:
  by: "dsh-skill-audit"
  at: "2026-11-20T23:55:37+09:00"
status: "approved"
---

## 監査範囲と方法

- 対象: `~/.agents/skills` 配下の 67 スキル（`tdd` 導入後の数）。
- 方法: 各 `SKILL.md` の frontmatter を `serde_yaml` で解析し、`name` /
  `description` / 行数を機械的に検査した。
- 基準: [agentskills.io の仕様](https://agentskills.io/specification) と
  [description の最適化ガイド](https://agentskills.io/skill-creation/optimizing-descriptions)。
- 実行スクリプト: `/tmp/skill_audit.rs`（1 回限りの監査用、定置しない）。
- 基準時刻: 2026-11-20T23:55:37+09:00（`date` コマンドで確認）。

## 結果サマリ

| 項目 | 件数 | 判定 |
| --- | ---: | --- |
| 監査対象 | 67 | — |
| name 仕様違反 | 0 | すべて 1〜64 文字・小文字英数字とハイフン |
| name とディレクトリ名の不一致 | 0 | すべて一致 |
| description 長違反 | 0 | すべて 1〜1024 文字 |
| 500 行超 | 1 | `create-skill`（504 行）。推奨値のため必須違反ではない |
| 起動トリガーの静的検出なし | 11 | うち 4 件は誤検知と却下（後述） |

## 誤検知の却下

静的監査は `Use when` / `When:` / `Use for` 等の表現を探すだけであり、
実際の起動設計を考慮しない。次の 4 件は根拠を記録して却下した。

| スキル | 却下根拠 |
| --- | --- |
| `canvas` | 本文に使用条件を明記。空白の検出漏れによる誤検知 |
| `review` | `disable-model-invocation: true` で自動起動を意図的に無効化 |
| `review-bugbot` | 本文に明示呼び出しの記述あり。自動起動は想定外 |
| `review-security` | 本文に明示呼び出しの記述あり。自動起動は想定外 |

## 真の改善候補

残る 7 件は、description が「何をするか」だけを述べ、「いつ使うか」が
読み取れない。発動漏れのリスクがあるため、`Use when ...` 形の追記を推奨する。

| スキル | 現在の description（要約） | 推奨される起動条件 |
| --- | --- | --- |
| `ai-selection` | クラウドAI・LLM・RAG の調査・選定を標準化 | AI モデル、RAG、推論エンジンの選定を依頼されたとき |
| `babysit` | PR をマージ可能な状態に保つ | PR のコメント対応・競合解消・CI 修正を依頼されたとき |
| `doc-create` | 仕様書・設計書をテンプレートから生成 | ADR / RFC / Runbook / 仕様書の作成を依頼されたとき |
| `loop` | プロンプトやスキルを繰り返し実行 | 定期実行・繰り返し実行の設定を依頼されたとき |
| `review-flow` | PR 作成からマージまでの工程管理 | レビュー工程の設計やマージゲートの変更を依頼されたとき |
| `tech-selection` | 技術・ライブラリ・サービスの選定を標準化 | 技術やライブラリの選定・比較を依頼されたとき |
| `test-spec` | テスト仕様書・コード・エビデンスの標準化 | テスト設計やテスト仕様書の作成を依頼されたとき |

`create-skill` は 504 行で推奨値（500 行）をわずかに超過している。
詳細の一部を `references/` へ移すことを検討するが、必須違反ではないため
優先度は低い。

## 推奨される次の一手

- 上記 7 件の description に `Use when ...` を追記する。スキルの変更にあたるため、
  実行前にユーザーの承認を得る。
- 監査を定期化する場合は、この静的検査を `~/.agents` リポジトリの CI に組み込む。
  ただし起動トリガーの有無は静的検査では完全に判定できないため、四半期ごとに
  代表クエリでの trigger rate 計測を併用する。
- trigger rate の計測方法は
  [評価ガイド](https://agentskills.io/skill-creation/evaluating-skills) に従い、
  should / should-not のクエリを各 3 回ずつ走らせて発動率を求める。
  今回は実行していない。

## 適用結果（2026-11-21T00:07:30+09:00）

- ユーザーの承認を得て、真の改善候補 7 件すべての `description` に
  `Use when ...` を追記した。
- 再監査の結果、`no_trigger` は 11 から 4 に減少し、残る 4 件はすべて
  「誤検知の却下」に記載したものだけになった。`with_issues` は 12 から 5
  （誤検知 4 件と `create-skill` の行数 1 件）に減少した。
- 追跡済みの 5 件をコミット `eddf515` として push した。
- 2026-11-21T00:20:07+09:00 に、追跡外だった `babysit` と `loop` も
  `git add -f` で追加し、コミット `25398ca` として push した。
  これにより 7 件すべてが git 管理下にある。
- trigger rate の実測は未実施のままである。

## 変更したファイル

- `~/.agents/AGENTS.md` に「オーケストレーション既定（自動スキル利用）」を追記。
  スキルはエージェントが `name` と `description` で自動選択し、
  複数スキルが関係する場合は `swarm-limited` / `swarm-coding` でゴールを立ててから
  順に適用する方針を明記した。
- 既存の yomiyasu 追記（未コミット差分）は保持し、今回のコミットには含めない。
