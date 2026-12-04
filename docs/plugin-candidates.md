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

## 個人リポジトリの候補

| リポジトリ | 種別 | 対象 | 状態 | 判断 | 理由 / 次の行動 |
| --- | --- | --- | --- | --- | --- |
| `dsh-mobile-maxxing` | DSH プラグイン束 | DSH Web UI | v1.0.9 / DSH 0.2.2-rc.4 まで検証 | **test / watch** | PWA・通知・モバイル UX・CJK。現行 0.2.3-alpha.3 で動くか確認。壊れるなら最小パッチ＋上流 PR |
| `dsh-config` | 設定・環境のバックアップ | DSH | サニタイズ済み | **use（参照）** | 新環境の復元・差分確認に使う。ランタイムプラグインではない |
| `jarvis` | 個人 AI システム | OpenCode V2 + Rust sidecar | 活発（12-02） | **use / consolidate** | `jarvis-mcp-gw` などが既存の MCP 中継と重複しないか確認。二重実装を避ける |
| `deepseek-harness` (fork) | ベースツール | DSH | keep-alive 8 コミットはローカルのみ | **patch / fork 維持** | #3/#4 を直し、再ビルド・配備・テスト・ベンチ。上流追従とロールバックを記録 |
| `opencode` (fork) | ベースツール | opencode | v2.2.5、上流は 2.4.4 | **archive / watch** | 1 コミットのローカル差分。上流が進んでおり、保守コストが高い。必要なら 2.4.4 に rebase |
| `dsh-gpui-client-poc` | PoC | DSH GUI | 実験中 | **watch** | ACP/GPUI クライアント。実用前に ACP の安定性を確認 |
| `cordis-rs` | PoC | DSH プラグインランタイム | 実験中 | **watch** | Cordis 互換ランタイム。DSH 本体の置き換えではなく、実験として追う |
| `OpenCodeRust` | 代替実装 | opencode | 開発中 | **watch** | Rust 実装。TUI/サーバ/MCP の成熟を待つ |
| `dsh-gitbash-win` | DSH プラグイン | Windows | 公開済み | **reject（Linux）** | Windows 専用。Windows を使う場合だけ watch |
| `passkey-gateway` | インフラ | Cloudflare/HA | 運用中 | **use** | プラグインではなく基盤。既に使用 |
| `agents` | 設定正本 | 全ハーネス | 運用中 | **use** | プラグインではなく設定正本 |
| `grobalOpencodeSettings` | 設定 | opencode | 運用中 | **use** | プラグインではなく設定 |
| `workflows` | CI | GitHub Actions | 運用中 | **use** | プラグインではなく CI 基盤 |
| `userscript` / `UserScripts` / `ZenzaWatch` | ブラウザ | Firefox/Edge | 別ドメイン | **out of scope** | AI 環境のプラグインではない。ブラウザ UX として別レビュー |
| `gpui-*` / `bitwarden-gpui-poc` / `system-*` / `howdy-notifier` / `openIllustration` / `kaibunshoHokanko` / `openrustbooks` / `rag-poc` / `knowledge` | アプリ/ツール | - | - | **out of scope** | AI 環境のプラグイン候補ではない |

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

1. `dsh-mobile-maxxing` を DSH 0.2.3-alpha.3 で試す。互換性がなければ最小パッチを検討。
2. `deepseek-harness` の keep-alive は #3/#4 を直すまで配備しない。
3. `opencode` fork は上流 2.4.4 との差分を確認し、価値がなければ archive。
4. `jarvis` と `passkey-gateway` の MCP 中継の重複を確認する。
5. 月次の候補追加、四半期の採否決定を AI 環境レビューに組み込む。
6. 既存 70 スキルを棚卸し、12 件の旧パス複製を統合/削除する。
7. スキルの `description` trigger を新規セッションで試す。

## 参照

- `docs/plugin-review-policy.md`
- `docs/ai-env-improvement-log.md`
- `docs/ai-environment-review-checklist.md`
