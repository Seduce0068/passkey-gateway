---
type: Incident
title: "HARNESS「Failed to load plugins」: 古い shell 世代（バンドル rev）による必須エントリ未活性"
description: "2026-11-30 のグローバル α.3 再導入後にクライアントが旧 rev の shell を保持し、combo URL が 404 となって client-connection 依存の必須 6 エントリが
pending した事象の原因・再現・復旧"
tags:
  - dsh
  - incident
  - client-modules
  - service-worker
  - pwa
  - cache
generated:
  by: opencode-agent
  at: "2026-11-30T23:55:00+09:00"
verified:
  by: opencode-agent
  at: "2026-11-30T23:55:00+09:00"
status: resolved
---

## 症状

HARNESS Web UI に次の画面が出て、UI が起動しない（2026-11-30 23:2x JST にユーザーが提示）。

```text
HARNESS
Failed to load plugins
web boot: 6 required entries did not activate
@deepseek-ai/dsh-api-session-controller (required): import failed: client-modules:
  "@deepseek-ai/dsh-api-session-controller" not loaded because dependency
  "@deepseek-ai/dsh-api-gateway" failed: … "@deepseek-ai/dsh-client-connection" failed:
  client-modules: could not load "@deepseek-ai/dsh-client-connection":
  plugins/??@deepseek-ai/dsh-client-ui-entry-customization/client.js,…,…&rev=…
```

表示は 1 行の巨大な文字列で、「どの combo（複数モジュールを束ねた `/plugins/??…` URL）の取得に
失敗したか」と、その依存連鎖（`api-gateway` → `client-connection`）だけを示す。

## 結論

**サーバー側は正常。クライアントが保持している shell（index.html）のバンドル世代が現行世代と
食い違い、その rev の combo URL が 404 になっている。**

boot マニフェストの各 combo URL は `&rev=<12hex>` を持ち、ホストは
「起動時に publish した世代の rev」と完全一致する要求だけに 200 を返す（`bundleResource`）。
`rev` は成果物の `mtime`/`ctime`/`size` のハッシュ（`artifactRevision`）であり、
2026-11-30 00:05 の α.3 全体再導入で全パッケージの mtime が変わったため総入れ替えになった。
旧 shell を持つクライアントは旧 rev を要求し続け、404 → combo 失敗 → 依存連鎖で必須エントリが
`pending` となる。

## サーバー健全性の証拠（2026-11-30 23:28–23:40 JST）

- `npm ls -g @deepseek-ai/dsh` → `invalid` 0 件。`@deepseek-ai/*/package.json` は全ディレクトリが `0.2.3-alpha.3`
  （バージョンドリフトなし。`passkey-gateway/docs/dsh-version-drift-restore-2026-11-29.md` の状態とは異なる）。
- 稼働中 `dsh-web-agentrouter`（PID 2415646、2026-11-30 00:09 起動、23 時間連続稼働）は
  再起動していない＝世代は 1 つだけ。
- 現行 shell が広告する combo URL **112 本すべて 200**。問題の combo（50 モジュール、
  `@deepseek-ai/dsh-client-connection` を含む）も 200（10.8 MB）。
- その combo スクリプトを Node VM で実行（`__ModuleLoader__.load` をスタブ）→ **50/50 登録**、
  `client-connection` も登録。単体 URL も 1/1 登録。スクリプト自体は壊れていない。
- 誤った rev（`rev=000000000000`）→ **404**。rev 完全一致のみ 200 という仕様を実測で確認。
- ヘッドレス Chromium で現行 shell を読み込み → console error **0**、UI（新規セッション・
  サイドバー・プラグイン等）が正常描画。

## 再現（同一文言の再現に成功）

現行 shell のうち `@deepseek-ai/dsh-client-connection` を含む 3 URL の rev だけを
`000000000000` に置換した HTML を返し、ヘッドレス Chromium で読ませた。

```text
web boot: 6 required entries did not activate
… "@deepseek-ai/dsh-api-remotes" failed: … "@deepseek-ai/dsh-api-gateway" failed:
… "@deepseek-ai/dsh-client-connection" failed: client-modules:
could not load "@deepseek-ai/dsh-client-connection": plugins/??@deepseek-ai/dsh-client-ui-entry-customization/client.js,…&rev=000000000000
```

必須エントリ数 **6**、失敗 combo の並び、依存連鎖がユーザー提示の画面と一致。rev 不一致だけで
同じ症状が出ることを確定した（恒久修正ではなく診断用の一時プロキシで検証、検証後に停止）。

## 旧 shell が残る経路

1. 2026-11-30 00:09 のサービス再起動より前に開いていたタブ／PWA ウィンドウが生き残り、
   遅延ロード（セッション一覧・モデル一覧など `api-session-controller` 系）で 404 を踏む。
2. `dsh-mobile-maxxing` の Service Worker（`/sw.js`）は navigation を **network-first（1.5 秒
   タイムアウト）→ 失敗時にキャッシュ済み shell** で返す。キャッシュ名は sw.js のバイト由来
   （`__RDSH_PWA_BUILD__ = a3fb2469b1e8`、cache-bump は 2026-11-29 付）で、今日の再導入前の
   shell を保持し得る。`/plugins` は cache-first のため、**キャッシュ済みの combo は通るが、
   未取得の combo だけ 404** になる（前回起動時に読んでいないモジュールが落ちる理由）。

いずれも「クライアント側の世代が古い」という同一点に帰着する。

## 復旧手順

1. ページを再読み込みする（PWA は `Ctrl+R`、モバイルは引っ張って更新、またはウィンドウを閉じて起動）。
   navigation は network-first なので、1 回成功すれば新しい shell がキャッシュされる。
2. それでも同じ画面なら DevTools → Application → Service Workers → **Unregister**、
   またはサイトデータ削除（`dsh-mobile-maxxing-*` キャッシュ）後に再読み込み。
3. **サーバー再起動は不要**（再起動しても旧 rev は戻らない）。

## 再発防止・残課題

- 運用: `npm install -g @deepseek-ai/dsh@…` やサービス再起動の直後は、開いている DSH タブ／PWA を
  リロードする。旧世代を保持したまま操作すると今回の画面になる。
- 恒久対策は未実施。候補は ①SW の navigation fallback が世代不一致の shell を返さない、
  ②モジュール 404 時に 1 回だけ自動リロードする。いずれも `dsh-mobile-maxxing` の配布物更新で
  行う必要があり、プロファイル `node_modules` の直接パッチはしない（既存方針）。
- 検証に使ったトークン注入プロキシ（`127.0.0.1:3099`）は停止済み。トークンは出力・記録していない。
