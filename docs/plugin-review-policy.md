---
type: Playbook
title: "プラグイン・スキル・拡張の提案・採用・フォーク維持"
description: "各サービスのプラグイン・スキル・コマンド・エージェント・MCP を発見・評価し、不要なら却下し、OSS は公式追従と最小パッチで維持する。"
tags:
  - plugins
  - skills
  - extensions
  - review
  - fork
  - upstream
  - supply-chain
generated: 2026-12-04T12:40:00+09:00
status: approved
---

## 目的

各サービスで使える**プラグイン・スキル・コマンド・エージェント・MCP**を定期的に発見し、
必要性・保守性・安全性で採否を決める。
OSS は公式追従を維持し、必要な場合だけ最小のセルフ改修を行う。
ベースツール自体の改修も、上流追従を壊さない最小フォークに限定する。

## 対象

| 領域 | 例 |
| --- | --- |
| opencode | plugins、skills、commands、agents、MCP、TUI 拡張 |
| DSH | Cordis plugins、skills、commands、subagents、MCP、client UI |
| Antigravity | 拡張、MCP、モデル/effort 設定 |
| Gemini / Muse | Skills、Connected Apps、MCP |
| ブラウザ | Firefox / Edge 拡張、userscript |
| インフラ | Cloudflare Workers、HA integrations、GitHub Apps/Actions |
| ローカル | CLI、Rust crates、npm パッケージ、gcalcli など |

## 発見

- 公式 marketplace / plugin 一覧 / release notes
- Skill カタログ: `npx skills`、Agent Skills 仕様、GitHub topic `agent-skills`、`SKILL.md`
- opencode / DSH / Gemini の公式 skill 例
- GitHub Topics、Awesome リスト、trending、Issue/Discussion
- コミュニティの比較記事（一次情報で裏取り）
- 自分のリポジトリ（fork、PoC、過去の実験）
- 既存ツールの changelog（新機能がプラグイン不要にする場合がある）

## 評価

| 観点 | 問い |
| --- | --- |
| 必要性 | 既存機能で足りないか。重複していないか |
| 発見性 | スキルの description が発火するか、trigger が具体的か |
| 重複/上書き | 既存スキルと重複しないか、source precedence で上書きしないか |
| 評価 | 代表タスクで品質・誤発火・トークンコストを測れるか |
| 成熟度 | リリース、テスト、利用実績、破壊的変更の頻度 |
| 保守 | 最終更新、メンテナ、Issue 対応、アーカイブ有無 |
| 安全 | 権限、秘密の扱い、外部送信、sandbox、既知脆弱性 |
| ライセンス | 互換性、再配布、改修時の条件 |
| 統合コスト | 設定、依存、バージョン固定、アップグレード |
| 組み合わせ | 既存のツール/サービス/認証/データと衝突しないか |
| データ | 会話・コード・個人情報の扱い |
| 可搬性 | ハーネス間で移行できるか、lock-in しないか |

### 即却下

- 出所不明、ライセンス不明、メンテ停止
- 既存機能と重複し、価値が説明できない
- 過剰な権限、秘密の外部送信、sandbox なし
- バージョン固定できず、上流追従の見通しがない
- 自分の環境で再現・検証できない

## 試行と採用

- 1 プラグイン = 1 実験。仮説、指標、期限、ロールバックを先に書く。
- サンドボックスまたは隔離した profile で試す。
- **単体ではなく、実際の組み合わせ**（ハーネス + MCP + 認証 + データ）で試す。
- スキルは**新しいセッション**で trigger を試す（作成セッションは評価に使わない）。
- 誤発火・未発火・出力品質・トークン消費を記録する。
- 2 週間で価値が説明できなければ却下。
- 採用時はバージョン/コミットを固定し、設定とアップグレード手順を記録する。
- 採用/却下は `docs/ai-env-improvement-log.md` に残す。

## OSS プラグイン / スキルの追従

1. 上流を正とし、タグ/コミットを固定する。
2. 変更は 1 関心 1 コミットの最小パッチにする。
3. 上流に PR を出せるなら出す。却下された場合だけ fork を維持する。
4. fork には `upstream` remote を置き、四半期ごとに rebase する。
5. パッチ、テスト、差分理由、アップグレード手順を文書化する。
6. 上流の破壊的変更を検知したら、追従 or 退役を決める。
7. スキルは upstream の `SKILL.md` を正とし、差分は最小の追記/修正にする。
8. `description` の変更は trigger に影響するため、前後で発火率を測る。

## ベースツールの最小フォーク

- まず上流の設定・プラグイン・フックで解決できないか確認する。
- 解決できない場合だけ fork する。
- `upstream` ブランチと `patch` ブランチを分ける。
- パッチは小さく、テストとベンチを添える。
- 配備物とソースの差分を記録する（ビルド日時、コミット、バージョン）。
- ロールバック手順を用意する。
- 上流に取り込まれたら fork を畳む。

### DSH keep-alive の事例

- ローカルの `.scratch/dsh-source` に 8 コミットの keep-alive がある。
- 配備済み `0.2.3-alpha.3` には keep-alive が入っていない（12-01 ビルド）。
- 次に必要なこと:
  1. `#3`（portal 復活防止）と `#4`（reveal の focus 強奪）を潰す
  2. `lib/client.js` を再ビルドして配備
  3. `keepAliveViews` を 2〜3 に上げる
  4. `#6`（既存テスト）と `#7`（ベンチ検出）を同時更新
- fork の remote は `bfd07fcfb2` のまま。パッチを push するなら、
  上流追従とロールバックをセットで記録する。

## レビュー頻度

| 頻度 | 内容 |
| --- | --- |
| 月次 | 新着プラグインの候補出し、試行中の状態確認 |
| 四半期 | 採用/却下/退役の決定、fork の rebase、上流追従の確認 |
| 随時 | 新サービス、上流の破壊的変更、セキュリティ勧告 |

## 成果物

- 候補一覧: `docs/plugin-candidates.md`
- 改善ログ: `docs/ai-env-improvement-log.md`
- fork パッチ記録: `docs/fork-patches/<tool>.md`
- 月次/四半期レビュー: `docs/ai-environment-review-*`

## アンチパターン

- 著名だから入れる（必要性の説明がない）
- 単体で動いたから採用する（組み合わせ未検証）
- 重複プラグインを入れる
- スキルを増やしすぎる（skill sprawl）
- `description` が発火しない、または曖昧
- 旧パスの複製で正本を上書きする
- すべてのスキルを AGENTS.md に貼る
- バージョンを固定しない
- fork を放置し、上流との差分が分からなくなる
- 配備物とソースの差分を記録しない
- 秘密情報をプラグインに渡す
- 使っていないプラグインを「念のため」で残す
