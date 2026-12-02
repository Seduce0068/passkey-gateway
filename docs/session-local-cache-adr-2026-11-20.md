---
type: ADR
title: "DSH セッション履歴のブラウザローカルキャッシュ導入"
description: "セッションを開くたびの履歴再読込を軽量化するため、既知セッションをブラウザ側に保持し未知分のみ取得する設計判断"
tags:
  - dsh
  - session
  - cache
  - performance
generated:
  by: dsh-harness
  at: "2026-11-20T21:50:00+09:00"
status: superseded
superseded_by: "session-local-cache-adr-2026-11-22.md"
---

> **2026-11-22 訂正**: 本 ADR の実装は体感改善をもたらさず、
> 適用した `lib/client.js` も 11/21 01:05 に元へ戻っていた。
> 現行の判断は後続 ADR を参照すること。

## 背景

DSH Web GUI でセッションを開くたびに履歴を再取得しており、体感が重い。
調査の結果、ボトルネックはホスト側の永続化ではなく、クライアント側の
再取得と全置換描画にあると分かった。

- 一覧: `SessionManager.refreshList()` が接続ごとに
  `remote.session.list({})` を呼び、ホストが全レコードを走査する。
- 会話: `Session.doOpen()` が `SessionEventStream.open()` で
  follow の先頭ページ（tail window）を毎回取得し、
  `installWindow()` で window 全体を置換する。

ホスト側には `@deepseek-ai/dsh-session-projection-cache` が既にあり、
cold row の projection は `cachedSnapshot` / `cachedPredecessorTitle`
で 0 I/O 供給される。したがって**新規のホスト変更は不要**で、
クライアント側にキャッシュを足すのが妥当と判断した。

## 決定

ブラウザの `localStorage` に stale-while-revalidate キャッシュを
2 層で導入する。キャッシュは**ヒント（first paint）**であり、
ホスト応答が常に authoritative で上書きする。

### 1. セッション一覧キャッシュ

- キー: `dsh:session-list-cache:v1`
- 保存: `SessionSummary[]` と `savedAt`
- 読み: `refreshList()` の single-flight チェック直後。
  `summaries` が空のときのみ復元し `listPhase='ready'` にする。
- 書き: Host の list 成功後、`applyListBlock` ループの後。
- 効果: 再接続・タブ再オープン時にサイドバーが即描画される。

`listPhase='ready'` が必須。これを省くと初回 pull が `pending`
ブランチになり、キャッシュ復元分が `mergeOrderedBaseline` で
無視される。

### 2. セッション履歴（tail window）キャッシュ

- キー: `dsh:session-window-cache:v1:<sessionId>`
- 保存: `entries` / `hasMore` / `projections` /
  `assistantStream` / `savedAt`
- 読み: `doOpen()` で `SessionEventStream` を生成した直後、
  `events.open()` より前に `installWindow()` で seed する。
- 書き: `acceptEventChange()` の `replace`（projections 付き、
  server-originated）のみ。
- 無効化: `resync()` / `dispose()` で `clearSessionWindowCache()`。

### 3. 整合性ガード

- seed 時は `skipSettlementRetirement=true` を渡し、
  stale projection による optimistic echo の誤 retire を防ぐ。
- `blankBit` / `firstPromptPendingTurn` / `engagedSessions` は
  キャッシュから復元しない（Host の authoritative 状態に委ねる）。
- `assistantStream` は durable baseline のみ保存し、
  transient チャンクは保存しない。revision 不一致は既存の
  restart 経路で自己修復する。
- opened フレームの `replace` が最終真実。cursor 不一致でも
  サーバ window が上書きする。

## 代替案と不採用理由

| 案 | 不採用理由 |
| --- | --- |
| IndexedDB | データは小さく（tail ≤500件）、localStorage の同期 API で十分。 |
| ホスト側メモリキャッシュ | 既存 `session_projcache` と重複し、往復削減にならない。 |
| キャッシュを authoritative に | cursor 検証や他タブ更新と競合し、破綻リスクが高い。 |

## 保守上の注意（重要）

このパッチは **インストール済み node_modules を直接変更**するもの。
次の操作で変更が**黙って吹き飛ぶ**。

- `npm install -g ...`（実際に発生: 2026-11-20 21:43 の
  `npm install -g unrun tsx` で reify され、src/lib が元に戻った）
- DSH のバージョンアップ / 再インストール

再適用は `work/dsh-session-cache/deploy.sh` を実行する。
スクリプトはバックアップ取得 → ソース配置 → ビルド →
構文検証 → シンボル検証 → サービス再起動 → エラーログ確認を
一括で行う。グローバル npm install の後は必ず再実行すること。

**ビルド対象は `client.js` のみ。** Host 側のエントリ
（`index.js` / `file-references.js` / `skill-catalog.js`）は
TypeScript デコレータ `@Remote` を含み、この環境の tsdown は
変換しないため、ビルドすると構文エラーになる（2026-11-20 21:56
に実際に発生）。deploy.sh は元 lib を復元した上で client.js
だけを差し替える。

**恒久解決には上流 `deepseek-ai/deepseek-harness` への反映が必要。**
`dsh-config-export` の同期対象は設定ファイルのみで、
node_modules 内のソースは含まれない。

## 検証

- `bash -n deploy.sh` / `shellcheck deploy.sh`: 通過
- `lib/*.js` 全件 `node --check`: 通過（21:58 適用後）
- `lib/client.js` に 5 つのキャッシュシンボルが存在: 確認
- 21:58 再起動後、ログに
  `SyntaxError` / `failed to import` なし: 確認
- サービス `dsh-web-agentrouter`: active（InvocationID 更新確認）
- 適用時刻 21:58:11 JST、バックアップ
  `work/dsh-session-cache/backups/20261120-215808/`
- ADR 自身の `markdownlint`: 通過

## 未解決

- ブラウザ実機でのキャッシュヒット確認（要 GUI 操作）。
- 上流リポジトリへの PR 作成（未実施）。
- キャッシュ有効期限のポリシー（`savedAt` は保存しているが
  現在は未使用）。古さによる自动無効化は今後の課題。
