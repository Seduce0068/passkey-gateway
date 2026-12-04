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
