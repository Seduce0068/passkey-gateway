---
type: Report
title: "dsh-resilient-retry の AGENTrouter→統合 web プロファイルへの引っ越し"
description: "AGENTrouter プロファイルから統合 web プロファイルへ dsh-resilient-retry を移行し、リトライ回数設定を realign した作業記録"
tags:
  - dsh
  - plugin
  - retry
  - profile-migration
generated:
  by: "lead"
  at: "2026-11-27T21:02:00+09:00"
verified:
  - by: "lead/runtime-proof"
    at: "2026-11-27T21:02:00+09:00"
status: "stable"
---

## 結論

AGENTrouter プロファイルに導入済みだった `dsh-resilient-retry`（モデルのリトライ回数を既定 30 回、Settings > Models で変更可能にするバンドル）が、DSH_HOME 統合時に web
プロファイルへ移行されていなかった。バンドルを v1.3.0 に更新して web プロファイルへ再導入し、リトライ設定を実効レイヤーへ配置した。`--dump-config` で全 27 プロバイダに `maxRetries: 30`
が効いていることを確認した。

## 背景

`git log` の `b0ba2aa`（2026-11-25）で、統合時に `dsh-llm-agentrouter` と `dsh-resilient-retry` が「Console 置換のため除外」とされた。しかし統合後の web
プロファイルには `llm-pi-ai` の 6 プロバイダルートが現役で残っており、Console への完全置換は行われていなかった。そのため retryPolicy を供給するバンドルが必要だった。

## 判明した設計（Runtime Proof）

- パッチ適用順は bundles → プロファイル patch → `$DSH_HOME/cordis.patch.yml` → `--patch` overlays。`$DSH_HOME`
  層が最優先（`dsh/src/profile-boot.ts` のコメント）。
- `npx @opencode/console setup deepseek-harness` は `$DSH_HOME/cordis.patch.yml` の `# opencode-console:start`〜`:end`
  ブロックを毎回丸ごと再生成し、config 付き `llm-pi-ai` 行を書く（`dsh-plugin.js` の `wce()` 実装）。
- 同 setup は、ブロック外に config 付き `llm-pi-ai` 行が存在すると自身の行を書かない（`c("llm-pi-ai")` 判定）。
- GUI の Settings > Models 保存は composed tree をプロファイル patch へ書き戻す（`dsh-config-editor` の `documentPath =
  profileContext.patchPath`）。実測で手削除したプロファイル側 `llm-pi-ai` ブロックがモデル変更時に復活した。
- `@deepseek-ai/dsh-llm-retry` は Config を持たず、`retryPolicy` は各 provider 配下に置く必要がある（`src/index.ts` のコメントと
  `validateConfig`）。

## 実施内容

1. `dsh-resilient-retry` の `cordis.patch.yml` を、当時の web プロファイルの `llm-pi-ai` ブロック（2026-11-25〜27 のモデル更新込み）から再生成し、6
   プロバイダすべてに retryPolicy を付加。バージョンを 1.2.0 → 1.3.0 に上げた。
2. `$DSH_HOME/cordis.patch.yml` の console ブロック内 `llm-pi-ai` 行（27 プロバイダ、retryPolicy なし）を削除し、**ブロック外**に retryPolicy
   付きの行を配置。これで最優先レイヤーかつ console sync 耐性のある設定になった。
3. Plugin Manager で `dsh-resilient-retry@1.3.0` を web プロファイルへインストール（`enabled/installed: true`、`overrides:
   ["llm-pi-ai"]`）。
4. README にホーム層優先・ブロック外配置・GUI 書き戻しの注意を追記。
5. `~/.dsh/cordis.patch.yml` と `~/.dsh/profiles/web/package.json` をサニタイズして `dsh-config-export` へ同期し、`b9499ff` として push
   した。

## 検証結果

- `DSH_HOME=~/.dsh dsh --profile web --dump-config`: `maxRetries: 30` が 27 箇所。llm-pi-ai 行は 1 つのみ。opencode-go に AUTH /
  QUOTA / MISSING_CREDENTIAL / INVALID_CREDENTIAL を含む retryableCodes、`isolate: {credentials: opencode-console}` を維持。
- `plugin_manager list_bundles`: `dsh-resilient-retry` v1.3.0 が enabled / installed。
- `dsh-web.service` (:3080) を再起動し、HTTP 401（パスキー未認証の期待値）と起動トークン URL を確認。retry 関連エラーなし。
- Betterleaks `betterleaks git`: no leaks found（export repo、履歴全体）。

## 未完了・残作業

- `dsh-web-agentrouter.service` (:3081、このセッションが稼働中) は再起動していない。設定は次回サービス再起動時に反映される。セッション継続中のため再起動は予約・手動判断に委ねる。
- 既知の無関係な警告: `auto-preset (@local/dsh-auto-preset)` が `@deepseek-ai/schemastery` を解決できず import 失敗（AGENTS.md 記載の link
  バンドル既知問題）。今回の変更とは無関係のため未対応。
- Bundle 本体は Git 管理外の workspace ディレクトリにあるためコミット対象外。
