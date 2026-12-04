---
type: Report
title: "個人リポジトリ棚卸し（2026-12）"
description: "Seduce0068 の個人リポジトリ 30 件を、目的・ライセンス・CI・fork・issue・公開範囲の観点で棚卸しした。"
tags:
  - personal-repos
  - inventory
  - maintenance
  - security
generated: 2026-12-04T13:00:00+09:00
status: approved
---

## 方法

- `gh repo list --json` で 30 件を列挙
- 各リポジトリの metadata（visibility / fork / archived / pushed / license / issues）
- 直近コミット、最新リリース、root のファイル、workflow の有無
- 公開リポジトリの `opencode.jsonc` を秘密パターンで走査（値は表示しない）

## 全体

| 項目 | 値 |
| --- | --- |
| リポジトリ数 | 30 |
| 自分のリポジトリ | 24 |
| fork | 6 |
| archived | 0 |
| ライセンスなし | 1（`passkey-gateway`） |
| fork 以外の主なライセンス | AGPL-3.0 |
| open issue | 5（`gpui-task-manager` 2、`bitwarden-gpui-poc` 3） |
| CI なし | 8（うち fork / 小物 / config を含む） |

## 棚卸し

| リポジトリ | 種別 | 最終 push | ライセンス | CI | issue | 判断 / 次の行動 |
| --- | --- | --- | --- | --- | --- | --- |
| `userscript` | 本番 | 12-03 | AGPL | 1 | 0 | 維持。テストと配布を継続 |
| `grobalOpencodeSettings` | 設定 | 12-03 | AGPL | 1 | 0 | 維持 |
| `agents` | 設定正本 | 12-03 | AGPL | 1 | 0 | 維持。`mcp.json` / skills の正本 |
| `rag-poc` | 実験 | 12-03 | AGPL | 1 | 0 | 維持（RAG の検証） |
| `Policy_...` | 文書 | 12-03 | AGPL | 1 | 0 | 維持 |
| `passkey-gateway` | **本番** | 12-02 | **AGPL-3.0-or-later 追加済み** | **1** | 0 | ライセンスと shell CI を追加（`d5fa0943`）。push は履歴確認後 |
| `jarvis` | 本番/実験 | 12-02 | AGPL | 2 | 0 | 維持。`passkey-gateway` の MCP 中継と重複を整理 |
| `system_all_update` | 小物 | 12-01 | AGPL | 0 | 0 | 低優先。CI は必要になったら |
| `deepseek-harness` | fork | 12-01 | MIT | 36 | 0 | 上流追従。keep-alive はローカルのみ、#3/#4 後に push |
| `dsh-config` | 設定 | 12-01 | AGPL | 1 | 0 | 維持。復元資料として使う |
| `gpui-task-manager` | アプリ | 11-29 | AGPL | 1 | 2 | issue 2 件を triage |
| `dsh-mobile-maxxing` | fork/plugin | 11-29 | MIT | 0 | 0 | **fork の main は上流 1.0.9、release は 1.0.20**。1.0.20 は DSH 0.2.3 で動作。配布既定の修正が必要 |
| `bitwarden-gpui-poc` | PoC | 11-28 | AGPL | 1 | 3 | issue 3 件を triage。不要なら archive |
| `dsh-gpui-client-poc` | PoC | 11-28 | AGPL | 1 | 0 | watch（ACP/GPUI） |
| `openrustbooks` | アプリ | 11-28 | AGPL | 1 | 0 | watch |
| `openIllustration` | アプリ | 11-28 | AGPL | 1 | 0 | watch |
| `knowledge` | 知識 | 11-27 | AGPL | 1 | 0 | 維持。`index.md` がある |
| `system-diagnostics` | 小物 | 11-27 | AGPL | 1 | 0 | 維持 |
| `OpenCodeRust` | fork/代替 | 11-27 | MIT | 1 | 0 | watch。`api_key` は env 参照で安全 |
| `ZenzaWatch` | fork | 11-26 | AGPL | 0 | 0 | 不要なら archive（公開面を減らす） |
| `cordis-rs` | PoC | 11-26 | AGPL | 1 | 0 | watch |
| `gpui-file-explorer` | アプリ/PoC | 11-25 | AGPL | 1 | 0 | watch |
| `opencode` | fork | 11-25 | MIT | 22 | 0 | **2.2.5 で上流 2.4.4**。archive か rebase |
| `dsh-gitbash-win` | plugin | 11-25 | AGPL | 4 | 0 | Windows 用に維持 |
| `kaibunshoHokanko` | 小物 | 11-24 | AGPL | 0 | 0 | 低優先 |
| `UserScripts` | fork | 11-24 | MIT | 5 | 0 | 不要なら archive |
| `KubuntuStrageCleanRustscript` | 小物 | 11-24 | AGPL | 0 | 0 | 低優先 |
| `howdy-notifier` | 小物 | 11-24 | AGPL | 0 | 0 | 低優先 |
| `workflows` | CI | 12-04 | AGPL | 3 | 0 | **public**。共通 CI。vendoring を外して共有参照に戻した |
| `openclaw-workspace` | 設定 | 11-24 | AGPL | 0 | 0 | watch。設定のみ |

## 所見

### 1. ライセンス

- `passkey-gateway` に AGPL-3.0-or-later を追加済み（`d5fa0943`）。
- fork は上流の MIT を維持する（`deepseek-harness` / `opencode` / `OpenCodeRust` /
  `dsh-mobile-maxxing` / `UserScripts`）。

### 2. fork の同期

| fork | 状態 | 行動 |
| --- | --- | --- |
| `deepseek-harness` | 上流 0.2.3-alpha.3。keep-alive はローカルのみ | #3/#4 修正後に patch を push。上流追従を記録 |
| `opencode` | 2.2.5、上流 2.4.4 | archive か rebase。差分 1 コミットの価値を再評価 |
| `dsh-mobile-maxxing` | main は上流 1.0.9、release は fork の 1.0.20 | 1.0.20 は DSH 0.2.3 で動作。install script と README の既定を 1.0.20 に揃え、1.0.21 を出す |
| `OpenCodeRust` | 上流 fork | watch |
| `ZenzaWatch` / `UserScripts` | ミラー的 | 不要なら archive |

### 3. CI と issue

- `passkey-gateway` に shell CI（`bash -n` + advisory ShellCheck）を追加済み（`d5fa0943`）。
- open issue は実 issue ではなく Dependabot PR だった。
  `gpui-task-manager` 2 件、`bitwarden-gpui-poc` 3 件をすべて処理し、open PR は 0 件。
  詳細は `docs/repo-triage-2026-12-04.md`。
- 共有 reusable workflow が 2026-12-04 に解決できなくなり、
  2 リポジトリはゲートを vendoring して復旧した。
- 小物（`system_all_update` / `howdy-notifier` / `Kubun...`）は CI なしでも可。

### 4. セキュリティ

- 公開 `jarvis/opencode.jsonc` を秘密パターンで走査: hit なし。
- `OpenCodeRust/opencode.jsonc` の `api_key` は `{env:...}` 参照で、値の直書きなし。
- 公開 root に `.env` / `service.json` は見つからなかった。
- ただし、公開リポジトリは secret scanning / Dependabot を有効化し、
  定期的に `betterleaks` と依存監査を行う。

### 5. 重複・統合

- `passkey-gateway` と `jarvis`: MCP 中継・ポリシーの重複を確認。
- `agents` / `grobalOpencodeSettings` / `dsh-config`: 設定の正本とバックアップの役割を整理。
- `userscript` と `UserScripts`: 自作と fork の役割を分ける。
- `opencode` fork と `OpenCodeRust`: どちらも代替実装。両方維持しない。

### 6. AI 環境の構成要素としての位置づけ

「プラグイン候補」とは別に、AI 環境の層を担うリポジトリがある。
詳細は `docs/ai-environment-assets.md`。

| リポジトリ | 層 | 役割 | 状態 / 留意 |
| --- | --- | --- | --- |
| `workflows` | 品質ゲート | 共通 CI | **use**。public 化済み。共有参照を復旧 |
| `knowledge` | 知識 | RAG コーパス / Rust skill | use。小さい基準コーパス |
| `Policy_discussion_casualconversation` | 知識 | 政策・技術メモの RAG コーパス | candidate。ローカル限定・意見を含む |
| `rag-poc` | 検索 | ローカル RAG エンジン | test / use。Qdrant / llama-server 前提 |
| `grobalOpencodeSettings` | 設定 | opencode 設定のミラー | use。正本との同期方向を固定 |
| `dsh-config` | 設定 | DSH の復元資料 | use。サニタイズ済み・実行時設定ではない |
| `system_all_update` | 保守 | ホスト一括更新 | use。前後の smoke とロールバックが必要 |
| Jev | 判断 | 型付き確率判断（外部 API） | watch / test。低リスクの判断補助のみ |
| Lean | 形式検証 | 重要ロジックの証明 | watch / test。対象を小さく切る |

- RAG は `knowledge` / `Policy` / `references` を**別コレクション**にする。
- 秘密・個人情報・未公開の議論はローカル埋め込みに限定する。
- Jev / Lean は AI 環境全体の代替ではなく、判断補助と重要ロジックの検証に限定する。

## 優先アクション

1. `passkey-gateway` の履歴を確認し、push の承認を得る。
2. `dsh-mobile-maxxing` の install script と README の既定を 1.0.20 に揃え、1.0.21 を出す。
3. `opencode` fork を archive か 2.4.4 に rebase。
4. `deepseek-harness` の keep-alive を #3/#4 後に push。
5. Dependabot PR はすべて処理済み（open 0 件）。マージ後の CI を確認する。
6. 不要な fork（`ZenzaWatch` / `UserScripts`）を archive 候補に。
7. `passkey-gateway` と `jarvis` の MCP 中継の重複を整理。
8. 共有 `workflows` は public 化済み。公開前提（秘密・個人情報を置かない）を維持する。
9. 公開リポジトリの secret scanning / Dependabot を確認。

## 頻度

| 頻度 | 内容 |
| --- | --- |
| 月次 | 新規 repo、open issue、CI 失敗、fork の同期 |
| 四半期 | archive / 統合、ライセンス・README・CI、依存と秘密の監査 |
| 随時 | 新規公開、公開範囲の変更、インシデント |

## 参照

- `docs/plugin-candidates.md`（プラグイン・スキル候補は別）
- `docs/security-review-2026-12-03.md`
- `docs/integration-review-design.md`
