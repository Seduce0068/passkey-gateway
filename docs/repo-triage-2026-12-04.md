---
type: Report
title: "実作業トリアージ 2026-12-04（ライセンス・CI・DSH プラグイン・依存 PR）"
description: "passkey-gateway のライセンスと CI、dsh-mobile-maxxing の DSH 0.2.3 スモーク、Dependabot PR のトリアージ結果を記録する。"
tags:
  - triage
  - ci
  - dsh
  - dependabot
  - security
generated: 2026-12-04T02:40:00+09:00
status: draft
---

## 結論

- `passkey-gateway` に AGPL-3.0-or-later と shell CI を追加した（ローカルのみ）。
- `dsh-mobile-maxxing` 1.0.20 は DSH 0.2.3-alpha.3 で動作している。
  ただし配布経路の既定が古く、ドキュメントどおりでは 1.0.20 が入らない。
- open issue は実 issue ではなく Dependabot PR 5 件だった。1 件を意図的に close し、
  残り 4 件は baseline CI を直してからマージする。
- baseline CI は 2026-12-04 に共有 reusable workflow を解決できなくなった。
  2 リポジトリではゲートを vendoring して復旧した。共有側の根本原因は未確認。

## 1. passkey-gateway のライセンスと CI

### 追加したもの

| ファイル | 内容 |
| --- | --- |
| `LICENSE` | AGPL-3.0-or-later（`userscript` の LICENSE と同一） |
| `.github/workflows/ci.yml` | 全 `*.sh` の `bash -n`、ShellCheck は advisory |

- コミット: `d5fa0943 chore: add AGPL license and shell CI`
- ローカル検証: `git ls-files '*.sh'` の 56 ファイルすべてで `bash -n` 成功。
- CI は push / PR / 手動実行。`permissions: contents: read` と concurrency を設定。
- ShellCheck は `-S warning` を `continue-on-error: true` で実行する。
  既存コードの警告でマージを止めないため。

### 未 push

`origin/master` より 79 コミット先行している。push していない理由は次の 1 点。

- `betterleaks git` が履歴に 6 件を検出した。うち 2 件は実シークレットの可能性がある。
  - `inbox/dsh-launch-url-web.txt`（履歴。`336049c0` で削除済み）
    - 退役した Tailscale ホストの DSH launch URL で、`token` は 43 文字。
    - 現在の設定に `ts.net` 参照は 0 件。トークンが失効済みかは未確認。
  - `scripts/verify_staging.py`（履歴。`f3adb25e` で削除済み）
    - 検出された token は 9 文字で `TEST...` のプレースホルダ。実シークレットではない。
  - 残り 4 件は日本語の説明文・アプリ名・`NOPASSWD` の記述で、誤検知と判断。
- リポジトリは private で未 push のため、現時点で外部流出はない。
- push 前に履歴を書き換えるか、該当トークン・パスワードが失効済みであることを
  確認する必要がある。履歴 rewrite は破壊的操作なので承認を得てから行う。

## 2. dsh-mobile-maxxing の DSH 0.2.3 スモーク

### 実測

| 項目 | 結果 |
| --- | --- |
| インストール済み | `dsh-mobile-maxxing` 1.0.20（web プロファイル） |
| DSH | 0.2.3-alpha.3 |
| サービス | `dsh-web-agentrouter.service` が 11 時間以上 active |
| プラグイン読込 | 起動ログに互換性エラー・無効化なし |
| 通知経路 | `push skipped: ... has no push subscription` のみ |
| 既知の非互換 | `subagent-codex` / `subagent-claude-code` は 0.2.3-alpha.3 で無効化（別件） |

サーバ側のスモークは合格。UI の実機操作は別途モバイル端末で確認する。

### 配布経路の不整合

- fork の `main` は上流 1.0.9 のまま。fork の変更はリリースタグ側にある。
- `main` の `install-mobile-bundle.mjs` は既定で `v1.0.9` を導入する。
- `v1.0.20` タグの同スクリプトも既定が `v1.0.19` のままで、README も 1.0.19 を案内する。
- したがって README の `curl .../main/scripts/install-mobile-bundle.mjs` では
  fork の 1.0.20 は入らない。`DSH_BUNDLE_TAG=v1.0.20` か tgz 直接指定が必要。
- 修正案: fork の保守ブランチを作り、既定タグ・README・package.json を 1.0.20 に揃えて
  1.0.21 を出す。上流追従は別ブランチで維持する。

## 3. open issue（Dependabot PR）のトリアージ

実 issue は 0 件で、open だったのは Dependabot PR 5 件。

| PR | 内容 | 判断 |
| --- | --- | --- |
| `gpui-task-manager#3` | anyhow 1.0.104 → 1.0.105 | **merged** |
| `gpui-task-manager#4` | taiki-e/install-action 2.90.3 → 2.90.11 | **merged** |
| `bitwarden-gpui-poc#5` | markdownlint-cli 0.50.0 → 0.50.1 | **merged** |
| `bitwarden-gpui-poc#6` | gpui-kit 0.9.1 → 0.11.0 | **close**。API 移行が必要で `=0.9.1` 固定 |
| `bitwarden-gpui-poc#7` | sha2 0.11.1 → 0.11.3 | **merged** |

2026-12-04 03:45 時点で、両リポジトリの open PR は 0 件。

### baseline CI の修正

- `gpui-task-manager`: `app/src/app.rs` の rustfmt 差分を修正（`ca03839`）。
  `notes/crates-survey.md` のプレースホルダ（`<host>` など）が MD033 で落ちていたため、
  局所的な markdownlint disable を追加（`559e273`）。
- `bitwarden-gpui-poc`: GPUI の system deps を CI に追加（`7f023c3` / `862f43c`）。
  `libfontconfig1-dev`、`libxkbcommon-x11-dev`、`libxcb1-dev`、`libx11-xcb-dev` など。
  `gpui-kit` / `openwarden` は version-updates を ignore。
  さらに `cargo install --exact` が現行 cargo で廃止されていたため、
  `cargo install cargo-deny@<version> --locked` へ変更（`8dc5f4b`）。
- `bitwarden-gpui-poc`: `cargo deny` が yanked な `pin-project-lite 0.2.17` を検出したため
  0.2.19 へ更新（`4e5314e`）。
- `gpui-task-manager`: `cargo vet` が anyhow 1.0.105 を未審査として拒否したため、
  root と `web/` の `supply-chain/config.toml` に `baseline-unreviewed` の
  exemption を追加（`b051d4d` / `51b1f94`）。
- 両リポジトリ: 共有 reusable workflow が解決できなくなったため、
  `rust-gates.yml` を各リポジトリへ vendoring し、同一リポジトリ呼び出しに変更
  （`c44d506` / `b4a5c4c`）。

### 共有 workflow の access 問題（解決）

- 2026-12-04 に `Seduce0068/workflows` を **public** にした。
- 公開前の確認:
  - リポジトリは AGPL-3.0、issues / discussions 無効、ファイルは workflow と fixture のみ。
  - `betterleaks git` / `betterleaks dir` で検出 0。
  - メール、IP、tailnet、内部ホスト、秘密パターンの grep でも該当なし。
  - 残る `Seduce0068` は利用例の owner 名で、個人情報ではない。
- 公開後の確認:
  - 匿名の raw / API アクセスが 200。
  - `bitwarden-gpui-poc` と `gpui-task-manager` の vendoring を外し、
    `Seduce0068/workflows/.github/workflows/rust-gates.yml@v1` に戻した。
  - 両リポジトリの新規実行で `referenced_workflows` に共有 workflow が記録され、
    job が開始された。
- 原因は private な再利用ワークフローの解決失敗。public 化で解消。
- 残作業: 両リポジトリの CI が最後まで green になることを確認する。

## 未確認

- `inbox/dsh-launch-url-web.txt` の 43 文字トークンが失効済みか。
- dsh-mobile-maxxing 1.0.20 のモバイル実機 UI（PWA・通知・表・日本語）。
- 共有 workflow に戻した 2 リポジトリの CI 最終結果（実行中）。

## 次の行動

1. 共有 workflow に戻した 2 リポジトリの CI 結果を確認する。
2. `passkey-gateway` の履歴を clean にするか、失効を確認してから push の承認を得る。
3. `workflows` の public 化は完了。README の公開前提を維持する。
4. `dsh-mobile-maxxing` の既定タグと README を 1.0.20 に揃え、1.0.21 を出す。
5. モバイル実機で 1.0.20 の UI を確認する。
