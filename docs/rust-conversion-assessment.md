---
type: Playbook
title: "AI 環境スクリプトの Rust 化検討"
description: "所有している .py / .sh を棚卸しし、Rust に移すもの・残すもの・統合するものを判断する。"
tags:
  - rust
  - scripts
  - migration
  - ai-environment
  - decision
generated: 2026-12-04T15:05:00+09:00
status: approved
---

## 結論

**全部を Rust 化しない。** 次の 3 つに分ける。

1. **Rust に寄せる**: 所有しているデータ収集・監査系の Python。
   1 本の `ai-env` CLI に統合する。
2. **Shell のまま残す**: インストーラ、systemd / docker / caddy / apt の orchestration。
3. **触らない**: 外部 skill の同梱スクリプト（Azure / yomiyasu など）。
   上流追従を壊すため、Rust 化しない。

## 実装状況（2026-12-05）

- 設計・承認まで完了。`tools/ai-env/` は未作成で、パイロットは未着手。
- 対象の Python 6 本は現役のまま。
  `gcp-readonly-audit.py` 695 行、`github-repo-review.py` 367 行、
  `security-review-weekly.py` 309 行、`ai-env-inventory.py` 258 行、
  `model-catalog-snapshot.py` 140 行、`ai-env-signal-scan.py` 125 行。
- すでに Rust: `~/.agents/bin/mcp-sync.rs`、`agents-sync.rs`、`rag-poc`、
  `system_all_update`。
- 新規の Python は規約上は候補だが、仕様が動いている間は Python のまま。
  `gemini-proxy.py` 453 行、`session-links-export.py` 236 行、`jev-score.py` 180 行。
  特に `gemini-proxy.py` は窓口の仕様が固まってから Phase 2 以降で検討する。
- Shell（`bootstrap.sh` / `check.sh` / `health-report.sh` / `backup-offsite.sh` /
  `watchdog.sh`）は対象外のまま。

## 判断基準


Rust に移す条件は、次のうち **2 つ以上**を満たすもの。

- 所有している（自分で保守している）
- 200 行以上、または分岐・状態・JSON/YAML 処理が多い
- セキュリティ / 監査 / 破壊的操作の判定を含む
- 週次・月次で継続実行する
- 単体テスト・ゴールデン出力で守りたい
- 単一バイナリで配りたい（Python / venv を避けたい）
- 性能が効く（大量ファイル、ログ、資産）

逆に、次は Shell / Python のままにする。

- `apt` / `pkg` / `brew` / `systemctl` / `docker` / `caddy` の薄い orchestration
- 50〜100 行未満の glue
- 外部 CLI の引数をそのまま渡すだけ
- 外部 skill の同梱スクリプト
- 仕様がまだ固まっていない実験

## 棚卸し

### 所有スクリプト

| グループ | 行数目安 | 現在 | 判定 | 理由 |
| --- | --- | --- | --- | --- |
| `gcp-readonly-audit.py` | 695 | Python | **Rust（Phase 3）** | 監査、JSON、単一バイナリ向き。gcloud は subprocess |
| `github-repo-review.py` | 367 | Python | **Rust（Phase 2）** | `gh` の JSON 処理、レポート |
| `security-review-weekly.py` | 309 | Python | **Rust（Phase 2）** | 定期実行、判定、テスト |
| `ai-env-inventory.py` | 258 | Python | **Rust（Phase 1）** | ファイル / JSON / コマンド、週次 |
| `model-catalog-snapshot.py` | 140 | Python | **Rust（Phase 1）** | 単純な差分、週次 |
| `ai-env-signal-scan.py` | 125 | Python | **Rust（Phase 1）** | `gh` の JSON、週次 |
| `staging_env.py` / `test_staging_env.py` | 250 | Python | **保留** | サーバ固有。仕様が固まってから |
| `bootstrap.sh` | 389 | Bash | **残す** | installer / OS 分岐 / PATH |
| `check.sh` | 165 | Bash | **残す / 後で統合** | 既存ツールの検証 glue |
| `health-report.sh` | 359 | Bash | **残す** | systemd / docker / caddy |
| `backup-offsite.sh` | 240 | Bash | **残す** | 破壊的。透明性優先 |
| `watchdog.sh` | 198 | Bash | **残す** | systemd / プロセス監視 |
| `dsh-config/tools/*.sh` | 376 | Bash | **残す** | installer / config |
| `mcp-sync.rs` / `agents-sync.rs` | 1,100 | Rust | **維持** | すでに Rust |
| `rag-poc` / `system_all_update` | - | Rust | **維持** | すでに Rust |

### 外部 skill の同梱スクリプト

- `~/.agents/skills/**/scripts/*.py` / `*.sh`
- `~/.agents/skills-azure/**/scripts/*.py`
- 例: yomiyasu の 12k 行 Python、Azure の finetuning / diagnostics scripts

**Rust 化しない。** 上流の更新に追従できなくなる。
必要な修正は上流へ PR を出し、fork は最小パッチに留める。

## なぜ統合するのか

Python スクリプトを 1 本ずつ Rust に置き換えると、次の重複が残る。

- `gcloud` / `gh` / `bq` / `opencode` / `dsh` の subprocess 呼び出し
- JSON の読み書き、エラー処理、レポート整形
- 出力先、日付、設定の解決
- テストの重複

そこで、**1 本の `ai-env` CLI** にまとめる。

```text
tools/ai-env/
  Cargo.toml
  src/
    main.rs
    cli.rs
    inventory.rs
    models.rs
    signals.rs
    security.rs
    github.rs
    gcp.rs
    report.rs
  tests/
    fixtures/
```

### サブコマンド案

```bash
ai-env inventory            # 旧 ai-env-inventory.py
ai-env models snapshot      # 旧 model-catalog-snapshot.py
ai-env signals weekly       # 旧 ai-env-signal-scan.py
ai-env security weekly      # 旧 security-review-weekly.py
ai-env github review        # 旧 github-repo-review.py
ai-env gcp audit            # 旧 gcp-readonly-audit.py
ai-env doctor               # 任意: 環境の健全性
```

### 契約

- `--json` は安定したスキーマ。既存 Python の JSON と互換にする。
- 終了コード: `0` 正常、`1` 所見あり、`2` 引数エラー、`3` 依存 CLI なし。
- 秘密は読まない・出さない。`gcloud` / `gh` の認証は既存を使う。
- 外部 CLI は `Command::new("gcloud")` で引数を配列渡しする。
  `sh -c` に文字列を渡さない（injection 回避）。
- 出力は `~/.local/share/ai-env-review/` に集約する。

## トークン削減の観点

**Rust 自体がトークンを減らすわけではない。** 削減の実体は、次の 3 つ。

1. **決定的に実行する**: 同じ入力なら同じ出力。LLM の推論・再試行・解釈を省く。
2. **LLM に渡す出力を絞る**: 全ログではなく、異常・差分・要約だけを返す。
3. **コンテキストを跨がない**: 途中経過を会話に積まず、ツール内で完結させる。

Rust は「LLM の代わりに計算する」のに向く。
Shell / Python でも同じことはできるが、Rust は配布・型・テスト・性能の面で
継続運用に強い。逆に、出力をそのまま LLM に流すなら、言語を変えても削減にならない。

### 削減パターン

| パターン | 例 | 効果 |
| --- | --- | --- |
| 全ログを渡す | `journalctl` をそのまま貼る | 大きい |
| 異常だけ返す | Rust が失敗行だけ JSON で返す | 大きい |
| 前回との差分だけ返す | モデルカタログ、IAM、依存の差分 | 大きい |
| 集計して返す | 件数、上位 N、期間比較 | 中〜大 |
| 失敗時だけ詳細 | 成功時は 1 行、失敗時だけスタック | 中 |
| 固定テンプレート | 日次レポートの雛形 | 中 |
| 生データを保持 | 全 JSON を会話に残す | 削減なし |

### 設計に入れること

- `--summary` / `--json` / `--quiet` を用意する。既定は要約。
- 異常・差分・上位 N だけを返す。全件は `--all` のときだけ。
- 出力上限（行数 / バイト / 件数）を設ける。
- ページング・集計・重複排除をツール内で行う。
- 前回結果を保存し、差分だけ返す。
- 失敗時だけ詳細を出し、成功時は終了コードと 1 行にする。
- `--jq` などで呼び出し側が更に絞れるようにする。

### ブレークイーブン

削減が保守コストを上回るかで決める。

```text
削減トークン/回 × 実行回数/月 × 単価
  > 保守時間/月 × 時間単価 + 初期実装の償却
```

目安:

- 週 1 回・出力 200 行の作業を、20 行の要約に置き換えると、月に数万トークン規模の差が出る。
- 小さな CLI の保守は月 1〜3 時間。頻度が低い、または仕様が毎回変わるなら、
  Rust 化しても割に合わない。
- 初期実装は 1〜3 日。2 週間の並行運用で差分を確認する。

### 削減候補

| 候補 | 頻度 | 出力の大きさ | 削減見込み | 保守 |
| --- | --- | --- | --- | --- |
| `ai-env inventory` | 月次 | 中 | 中 | 小 |
| `models snapshot` | 週次 | 小〜中 | 中 | 小 |
| `signals weekly` | 週次 | 中 | 中 | 小 |
| `security weekly` | 週次 | 大 | 大 | 中 |
| `github review` | 月次 | 大 | 大 | 中 |
| `gcp audit` | 月次 | 大 | 大 | 中〜大 |
| `health-report` | 日次 | 大 | 大 | 中 |
| `backup` / `restore` | 低頻度 | 大 | 小 | 大 |
| `bootstrap` | 低頻度 | 中 | 小 | 中 |

高頻度・大出力・判定が決定的なものほど、Rust の削減効果が大きい。
低頻度・対話的・仕様が流動的なものは、Shell / Python のままがよい。

### 測り方

- 1 回あたりの **会話に入るトークン**（ツール出力 + 推論）を before / after で測る。
- 実行時間、失敗率、再試行回数、保守時間も同時に測る。
- `--json` の出力サイズと、LLM に渡す前のフィルタ量を記録する。
- 2 週間並行運用し、削減が保守コストを上回らなければ撤回する。

## 移行手順

1. **Freeze**: 既存 Python の `--json` 出力を fixture として保存する。
2. **Pilot**: `ai-env inventory` と `ai-env models snapshot` を実装する。
3. **並行実行**: 週次タイマーで Python と Rust を両方走らせ、差分を比較する。
4. **切替**: 2 週間差分がなければ、タイマーと alias を Rust に切り替える。
5. **拡張**: signals → security → github → gcp の順に追加する。
6. **退役**: 互換が確認できた Python を削除する。Shell は残す。

### パイロットの完了条件

- `ai-env inventory --json` が旧 `ai-env-inventory.py` と同じ主要フィールドを返す。
- `ai-env models snapshot` が同じ差分を検出する。
- 週次タイマーで 2 回連続して成功する。
- 失敗時に exit code とレポートが出る。
- `cargo test` と `cargo clippy -- -D warnings` が通る。

## コストと便益

| 項目 | Rust | Python / Shell |
| --- | --- | --- |
| 配布 | 単一バイナリ | Python / venv / 依存 |
| 型・JSON | 強い | 動的 |
| テスト | `cargo test` | pytest / bats |
| 反復速度 | 遅い | 速い |
| OS 固有処理 | 自前 / crate | shell が自然 |
| 外部 CLI | subprocess | subprocess |
| 学習・保守 | Rust 知識 | 広い |

Rust 化の便益が大きいのは、**継続実行・監査・JSON 契約・単一バイナリ**が揃うもの。
Shell の便益が大きいのは、**OS の orchestration と透明性**。

## 保守の前提

Rust 化は「作って終わり」ではない。次の保守を引き受ける必要がある。

| 対象 | 内容 | 目安 |
| --- | --- | --- |
| 依存 | crate の更新、脆弱性、MSRV | 月 1 回 |
| 外部 CLI | `gcloud` / `gh` / `bq` / `opencode` / `dsh` の出力変更 | 変更時 |
| スキーマ | `--json` の互換、fixture の更新 | 変更時 |
| OS | Linux / macOS / Termux の差 | 四半期 |
| 配布 | ビルド、リリース、SHA、CI | 変更時 |
| テスト | ゴールデン出力、異常系 | 変更時 |
| 退役 | 使わなくなったサブコマンドの削除 | 四半期 |

- 所有者を 1 人決める。属人化するなら Rust 化しない。
- CI に `fmt` / `clippy -D warnings` / `test` を置く。
- 依存は `Cargo.lock` をコミットし、`cargo audit` を通す。
- 仕様が固まっていないものは、Python / Shell のまま試す。
- 保守が回らないなら、Rust を捨てて Python / Shell に戻す判断も持つ。

## アンチパターン

- 外部 skill のスクリプトを Rust に書き換える。
- 50 行の glue を Rust にする。
- 1 本ずつ移して、subprocess / JSON / レポートを重複させる。
- `sh -c` で外部 CLI を呼ぶ。
- Python と Rust の二重実装を恒久化する。
- `--json` の互換を壊す。
- テストなしで切り替える。
- 性能要件がないのに Rust を選ぶ。

## 優先順位

| 優先 | 対象 | 理由 |
| --- | --- | --- |
| 1 | `ai-env inventory` + `models snapshot` | 小さく、週次で効果が見える |
| 2 | `signals weekly` + `security weekly` | 定期実行、JSON 契約 |
| 3 | `github review` | `gh` の JSON、レポート |
| 4 | `gcp audit` | 大きいが、監査の単一バイナリ価値が高い |
| 5 | `check.sh` の一部 | 既存 Rust ツールと統合できる |
| 保留 | `staging_env.py` | 仕様が固まっていない |
| 対象外 | `bootstrap.sh` / `health-report.sh` / `backup-offsite.sh` / 外部 skill | Shell / 上流のまま |

## 関連

- `docs/ai-environment-assets.md`
- `docs/portability-and-exit-design.md`
- `docs/gcp-readonly-audit.md`
- `~/.agents/bin/mcp-sync.rs` / `agents-sync.rs`
- `rag-poc` / `system_all_update`
