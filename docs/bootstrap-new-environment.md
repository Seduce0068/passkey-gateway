---
type: Playbook
title: "AI 環境の新規セットアップ（ワンシェル化）"
description: "新しい Kubuntu / Termux / macOS に、正本・ハーネス・設定・検証を 1 コマンドで復元する手順。"
tags:
  - bootstrap
  - setup
  - ai-environment
  - reproducibility
  - one-shell
generated: 2026-12-04T14:50:00+09:00
status: approved
---

## 目的

新しい環境で、AI 環境を**できるだけ 1 コマンド**で復元する。
対象は、正本（`~/.agents`）、Node / DSH、opencode、設定、MCP / agents 同期、
検証まで。秘密情報とサーバ固有の復元は自動化しない。

## 入口

```bash
git clone https://github.com/Seduce0068/agents ~/.agents
bash ~/.agents/bin/bootstrap.sh --dry-run
bash ~/.agents/bin/bootstrap.sh --apply --profile minimal
```

- 既定は **dry-run**。`--apply` を明示したときだけ変更する。
- 何度実行してもよい（冪等）。既存の git repo は pull のみ。
- 既存の `~/.config/opencode` は上書きしない。置き換えるなら `--force-config`。

## フェーズ

| # | フェーズ | 内容 |
| --- | --- | --- |
| 1 | Preflight | `git` / `curl` / `~/.agents` の確認 |
| 2 | OS packages | apt / pkg / brew で基盤パッケージ |
| 3 | Rust | `--profile full` のとき rustup + rust-script |
| 4 | Node / DSH | `dsh-config/tools/install.sh` を再利用 |
| 5 | opencode | 未導入なら公式 installer（`--no-modify-path`） |
| 6 | opencode config | `grobalOpencodeSettings` を clone / pull |
| 7 | MCP / agents | `mcp-sync.rs` / `agents-sync.rs` / `link-skills.py` |
| 8 | Secrets | `mcp.json` の `{env:...}` 不足名だけを報告 |
| 9 | Validate | コマンド、`opencode mcp list`、`check.sh` |
| 10 | Report | `~/.local/share/ai-bootstrap/reports/` |

## プロファイル

| プロファイル | 内容 |
| --- | --- |
| `minimal` | 基盤、Node / DSH、opencode、設定、MCP / agents 同期、検証 |
| `full` | minimal + Rust / rust-script + RAG の前提チェック |

## 再利用する既存資産

| 資産 | 用途 |
| --- | --- |
| `dsh-config/tools/install.sh` | Node LTS と DSH の導入（dry-run 既定） |
| `grobalOpencodeSettings` | opencode の設定・agents・commands・skills |
| `~/.agents/bin/mcp-sync.rs` | MCP 設定の生成・検査 |
| `~/.agents/bin/agents-sync.rs` | サブエージェント定義の同期 |
| `~/.agents/bin/link-skills.py` | Antigravity へのスキル symlink |
| `~/.agents/bin/check.sh` | 正本・スキル・MCP のドリフト検査 |
| `workflows` | CI（public） |

## 自動化しないもの

- **秘密情報の入力**。`mcp.json` の `{env:...}` 名を報告するだけ。
  値は秘密管理（キーリング / env / `pass`）から設定する。
- **DSH の profile / plugin 復元**。`dsh-config` は復元資料であり、
  実行時設定ではない。README の手順で差分を確認して適用する。
- **RAG のデータ投入**。Qdrant / llama-server / コーパスは別途。
- **passkey-gateway のサーバ構築**。Cloudflare / Caddy / Pocket ID は
  サーバ固有の手順に従う。
- **システム更新**。`system_all_update` を別途実行する。

## 秘密の扱い

- スクリプトは値を読まない・表示しない・保存しない。
- `{env:NAME}` の `NAME` だけを集計し、未設定なら名前を報告する。
- `{file:PATH}` はパスの存在だけを確認する（将来対応）。
- レポートにも値は書かない。

## 検証

```bash
opencode --version
dsh --version
opencode mcp list
dsh --profile web --dump-config
~/.agents/bin/check.sh --quiet
```

`opencode mcp list` は MCP の起動を伴うため、重い場合がある。
失敗した場合は `--skip-validate` で後回しにできる。

## 失敗時の扱い

- 各フェーズは失敗しても続行し、最後に `Failures` としてまとめる。
- `--strict` を付けると、失敗時に exit 1。
- レポート: `~/.local/share/ai-bootstrap/reports/YYYY-MM-DD-HHMMSS.md`

## 制約

- 初回は `agents` リポジトリの clone と git 認証が前提。
- OS は Debian / Ubuntu、Termux、macOS を想定。他の Linux は手動。
- Node / DSH のバージョンは `--dsh-version` で指定する。既定は `alpha`。
- opencode の installer は公式 URL から取得する。社内ポリシーで禁止なら
  `--skip-opencode` を使い、手動で導入する。
- Windows ネイティブは未対応（WSL を使う）。

## 関連

- `~/.agents/README.md`
- `~/.agents/bin/bootstrap.sh`
- `docs/portability-and-exit-design.md`
- `docs/gcp-readonly-audit.md`
- `docs/model-campaign-tracker.md`
