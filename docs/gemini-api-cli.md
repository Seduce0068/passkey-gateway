---
type: Report
title: "Gemini CLI / Antigravity CLI / Gemini API CLI の棚卸し"
description: "gemini・agy・gemini-api の違い、インストール状況、認証、現状の使い分けを整理する。"
tags:
  - gemini
  - cli
  - api
  - antigravity
  - inventory
generated: 2026-12-04T15:40:00+09:00
status: approved
---

## 結論

「Gemini API CLI」は、旧 `gemini` CLI とは別物。
現在は **3 つを分けて考える**必要がある。

| ツール | 実体 | 用途 | この環境 |
| --- | --- | --- | --- |
| **`gemini`** | `@google/gemini-cli` | Enterprise Code Assist / 旧 API・Vertex キー向けのターミナルエージェント | **0.49.0 がインストール済み**。PATH 外。最新は 0.72.0 |
| **`agy`** | Antigravity CLI | 対話型マルチエージェント。Free / Google AI Pro / Ultra / Gemini 4 Argon+ | **1.5.23 がインストール済み**。PATH 上。認証済み |
| **`gemini-api`** | `gemini-api-cli`（Go 製） | **ステートレスな Gemini API CLI**。エージェント / スクリプト / CI から API を直接呼ぶ | **0.5.1 を今回導入**。`GEMINI_API_KEY` は現在無効 |

## 重要な変更（2026-06-18）

Gemini CLI の README より:

- Free 個人利用と Google AI Pro / Ultra は **Antigravity CLI（`agy`）へ移行**。
- `gemini` は **Gemini Code Assist Standard / Enterprise** と
  **Code Assist for GitHub**、および旧 paid API / Vertex キー向け。
- `gemini` は **Gemini 4 以降に最適化されていない**。
- ベンチマーク用途にも使わない。

したがって、無料枠や Pro/Ultra で対話的に使うなら **`agy`**。
API をスクリプトから叩くなら **`gemini-api`**。
`gemini` は Enterprise Code Assist を使う場合だけ。

## インストール状況

### `gemini`（旧 CLI）

```text
path:    ~/.local/share/pnpm/gemini
version: 0.49.0
latest:  0.72.0
PATH:    なし
```

- pnpm のグローバルに入っているが、`~/.local/share/pnpm` は PATH にない。
- `gemini --help` は `mcp` / `extensions` / `skills` / `hooks` / `gemma` /
  `--acp` に対応。
- `gemini skills list --all` は **72 スキル**を認識（`~/.agents/skills`）。
- `gemini mcp list` は **MCP サーバ 0 件**。`~/.agents/mcp.json` は読まない。
- `ripgrep` がないため `GrepTool` にフォールバックしている。
- `~/.gemini/GEMINI.md` は `~/.agents/AGENTS.md` を読む設定。

### `agy`（Antigravity CLI）

```text
path:    ~/.local/bin/agy
version: 1.5.23
PATH:    あり
```

- `agy models` は Gemini 4 Neon / Carbon / Hydrogen、Claude Opus / Sonnet 5.5 を列挙。
- `agy usage` は Gemini の週次・5 時間枠が 100% 残りと表示。
- Free / Pro / Ultra の対話利用はこちらが正。
- ACP サーバ（`agy acp`）にも対応。

### `gemini-api`（Gemini API CLI）

```text
path:    /home/<user>/.local/share/mise/installs/go/1.26.11/bin/gemini-api
version: 0.5.1
PATH:    あり（mise の Go bin）
```

- 今回 `go install github.com/google-gemini/gemini-api-cli/cmd/gemini-api@v0.5.1` で導入。
- ステートレス。会話状態を持たず、1 回ごとに API を呼ぶ。
- 主なコマンド:
  - `generate`（テキスト、既定 `gemini-4-neon`）
  - `image` / `tts` / `music` / `video`
  - `analyze` / `transcribe`
  - `agent run` / `status`（managed agents）
  - `files` / `models` / `voices` / `credentials` / `webhooks` / `triggers`
  - `configure` / `auth` / `whoami`
  - `install-skill`（Antigravity / Gemini CLI / Claude Code / Codex / Cursor /
    GitHub Copilot / **opencode** / Windsurf / Amp / Kiro）
- エージェント向けの機能:
  - `--dry-run`（ネットワークなしでリクエストを検証）
  - `--output-format json` / `toon`
  - `--jq` / `--schema` / `--usage`
  - exit code 0 / 1 / 2 / 3

## 現在の認証状態

- `gemini-api whoami` は `GEMINI_API_KEY` を `[env]` として認識。
- キーは 39 文字、`AI...YU`。**API は `API_KEY_INVALID` を返した。**
- `gemini-api generate "Reply with exactly: OK" --model gemini-4-hydrogen ...` は
  `400 INVALID_ARGUMENT` / `API_KEY_INVALID` / exit 3。
- キーはシェル設定やプロジェクトの `.env` からは見つからず、
  実行環境（ハーネス）から注入されている。
- `gemini` 側には `~/.gemini/oauth_creds.json` と
  `~/.gemini/gemini-credentials.json` があるが、中身は確認していない。

**必要な対応**: AI Studio で新しい API キーを作成し、
`GEMINI_API_KEY` を更新するか `gemini-api configure` で保存する。
現在のキーでは再試行しても成功しない。

## 使い分け

| 目的 | 使うもの | 例 |
| --- | --- | --- |
| 無料 / Pro / Ultra で対話的にコーディング | `agy` | `agy`、`agy -p "..."` |
| スクリプト / CI / 他エージェントから Gemini API | `gemini-api` | `gemini-api generate "..." --model gemini-4-hydrogen` |
| 画像・音声・動画・PDF 解析 | `gemini-api` | `gemini-api image ...` / `analyze --input ...` |
| managed agent / Deep Research | `gemini-api` | `gemini-api agent run ... --background` |
| Enterprise Code Assist | `gemini` | `gemini`（必要なら 0.72.0 へ更新） |

### Free ティアで使う場合

`gemini-api` の既定モデルは **`gemini-4-neon`** で、Free ティアでは使えない。
Free ティアで試すなら、明示的に Free 対象モデルを指定する。

```bash
gemini-api generate "Hello" \
  --model gemini-4-hydrogen \
  --stream=false \
  --output-format json
```

Free 対象の例: `gemini-4-hydrogen`、`gemini-3.8-flash`、
`gemini-3.6-flash`、`gemini-3.5-flash-lite`。
Free ティアの入力・出力は製品改善に使われる可能性があるため、秘密情報を送らない。

## エージェントへの組み込み

`gemini-api` はスキルを同梱している。

```bash
# まず dry-run で書き込み先を確認
gemini-api install-skill --agent opencode --global --dry-run

# 実際にインストールする場合
gemini-api install-skill --agent opencode --global
```

ただし `--global` は `~/.config/opencode/skills/gemini-api-cli` に書く。
この環境では `~/.agents/skills` が正本で、旧パスは precedence が高い。
入れる場合は **`~/.agents/skills/gemini-api-cli` へ移す**か、
`--agent opencode` の project scope を使ってから正本へコピーする。

opencode / DSH からは、シェル経由で次を呼べばよい。

```bash
gemini-api generate "..." --model gemini-4-hydrogen --stream=false --output-format json
```

## 留意

- `gemini-api` は **beta**。CI ではバージョンを固定する（現在 0.5.1）。
- `gemini` は 0.49.0 と古い。Enterprise Code Assist を使わないなら、
  更新せずアーカイブする選択もある。
- `gemini` を使うなら `ripgrep` を入れ、MCP サーバを設定する。
  現状は MCP 0 件で、`~/.agents/mcp.json` のツールは使えない。
- `agy` は Free / Pro / Ultra の正。`gemini` と混同しない。
- API キーは絶対にコミットしない。`gemini-api configure` はキーチェーン /
  `~/.config/gemini-api/config.yaml` を使う。

## 次の行動

1. AI Studio で新しい `GEMINI_API_KEY` を作成し、環境に設定する。
2. `gemini-api whoami` と `--dry-run` で確認する。
3. 小さな `gemini-4-hydrogen` 呼び出しで end-to-end を確認する。
4. 必要なら `gemini-api install-skill` を `~/.agents/skills` へ入れる。
5. `gemini` は Enterprise 利用の有無を決め、不要なら退役候補にする。
6. `ripgrep` を導入し、`gemini` / `gemini-api` の検索性能を上げる。

## 参照

- [Gemini CLI README](https://github.com/google-gemini/gemini-cli)
- [Gemini API CLI README](https://github.com/google-gemini/gemini-api-cli)
- [Antigravity CLI](https://antigravity.google/product/antigravity-cli)
- [Gemini API docs](https://ai.google.dev/gemini-api/docs)
