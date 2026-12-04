---
type: Reference
title: "拡張候補一覧（プラグイン・スキル 2026-12）"
description: "個人リポジトリと外部のプラグイン・スキル・コマンド・エージェント・MCP 候補を、必要性・保守・上流追従の観点で整理した初期リスト。"
tags:
  - plugins
  - skills
  - candidates
  - review
  - personal-repos
generated: 2026-12-04T12:40:00+09:00
status: draft
---

## 使い方

- 月次で候補を追加し、四半期で採用/却下/退役を決める。
- 判断基準は `docs/plugin-review-policy.md`。
- 候補は「著名だから」ではなく、埋めるギャップを 1 行で書く。
- 使わない候補も理由を残す。

## スキル候補

| 候補 | 種別 | 対象 | 状態 | 判断 | 理由 / 次の行動 |
| --- | --- | --- | --- | --- | --- |
| `~/.agents/skills` の 70 件 | 既存スキル | opencode / DSH | 70 件、旧パス複製 12 | **audit** | 重複・未使用・trigger 未発火を棚卸し。12 件の旧パス複製を整理 |
| 旧パス `~/.config/opencode/skills` | 既存スキル | opencode | 12 件が正本を上書き | **fix / retire** | precedence が `~/.agents/skills` より高い。統合 or 削除 |
| `npx skills` / Agent Skills カタログ | 外部スキル | opencode / Claude 互換 | 未調査 | **watch** | 公式・コミュニティの新着を月次で確認 |
| Gemini Skills | 外部スキル | Gemini | `personal-context` 適用済み | **use / watch** | アプリ全体のカスタム指示と重複しないか確認 |
| 自作スキル（`review-flow` / `test-spec` / `doc-create` など） | 既存スキル | opencode / DSH | 運用中 | **audit** | 使用実績・trigger・記述の鮮度を確認 |
| 新規スキル候補（調査・レビュー・文書・テスト） | 外部/自作 | 全般 | 未調査 | **watch** | ギャップがあるものだけ試す |

## 個人リポジトリ由来のプラグイン候補

個人リポジトリ全体の棚卸しは `docs/personal-repos-review.md`（**別レビュー**）。
ここではプラグイン・スキル・ベースツールとして使うものだけを扱う。

| リポジトリ | 種別 | 状態 | 判断 | 理由 |
| --- | --- | --- | --- | --- |
| `dsh-mobile-maxxing` | DSH plugin | fork の main は上流 1.0.9、release は 1.0.20 | **use / fix** | 1.0.20 は DSH 0.2.3-alpha.3 で動作。配布既定が 1.0.9/1.0.19 のままなので修正する |
| `dsh-gitbash-win` | DSH plugin | Windows 用 | **reject（Linux）** | Windows を使う場合だけ watch |
| `deepseek-harness` (fork) | ベースツール | keep-alive はローカルのみ | **patch / fork** | #3/#4 後、上流追従とセットで push |
| `opencode` (fork) | ベースツール | 2.2.5 / 上流 2.4.4 | **archive / watch** | rebase する価値がなければ archive |
| `OpenCodeRust` | 代替実装 | fork | **watch** | 成熟待ち |

## 外部の候補（これから調査）

| 領域 | 候補の探し方 | 状態 |
| --- | --- | --- |
| DSH | 公式 `packages/*`、GitHub topic `dsh-plugin`、`dsh-mobile-maxxing` の構成 | 公式プラグインは確認済み。コミュニティは継続調査 |
| opencode | 公式 plugin 一覧、GitHub topic `opencode-plugin`、`packages/plugins/*` | 公式は確認済み。外部は未調査 |
| Skills | `npx skills`、GitHub topic `agent-skills`、`SKILL.md`、各ハーネスの公式例 | 既存 70 件の棚卸しが先 |
| Commands / Agents | opencode / DSH の公式例、自作の commands/agents | 15 commands / 5 agents を棚卸し |
| MCP | 公式 MCP servers、各サービスの公式 MCP | 既存の 17 サーバを再評価 |
| Antigravity | 公式 docs の拡張/MCP 対応 | 未調査 |
| Gemini / Muse | Skills、Connected Apps、MCP | Skills は運用中。外部連携は未調査 |
| ブラウザ | Firefox/Edge 拡張、userscript | 別ドメインとして保留 |
| HA | HACS、公式 integrations | 未調査 |
| GitHub | Apps、Actions | 未調査 |

## 直近のアクション

1. `dsh-mobile-maxxing` 1.0.20 は DSH 0.2.3-alpha.3 で動作確認済み。install script と README の既定タグを 1.0.20 に揃え、1.0.21 を出す。
2. 既存 70 スキルを棚卸し、12 件の旧パス複製を統合/削除する。
3. スキルの `description` trigger を新規セッションで試す。
4. 月次の候補追加、四半期の採否決定を AI 環境レビューに組み込む。
5. ベースツールの fork / 個人リポジトリ全体は `docs/personal-repos-review.md` に従う。

## 参照

- `docs/plugin-review-policy.md`
- `docs/ai-env-improvement-log.md`
- `docs/ai-environment-review-checklist.md`
