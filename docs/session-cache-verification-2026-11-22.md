---
type: Reference
title: "DSH セッションキャッシュの実効性検証（2026-11-22）"
description: "11/20 に適用したキャッシュパッチが無効だった原因と、体感改善が出なかった構造的理由の検証記録"
tags:
  - dsh
  - session
  - cache
  - verification
generated:
  by: dsh-harness
  at: "2026-11-22T12:22:00+09:00"
status: current
---

## 結論

ユーザーの指摘「改善したとは思えていない」は技術的に妥当である。
11/20 のパッチは**現在も効いておらず**、仮に効いていても
「重い」の根源を解消していなかった。

## 検証 1: パッチは実際に適用されていたか

| 項目 | 観測値 |
| --- | --- |
| `src/client/sessions/list-cache.ts` | 存在（mtime 2026-11-20 21:58:08.709） |
| `src/client/sessions/session-cache.ts` | 存在（同上） |
| `src/client/sessions/manager.ts` | `readSessionListCache` 2 箇所（パッチ残存） |
| `lib/client.js` | キャッシュシンボル **0 個** |
| `lib/client.js` の SHA256 | `e9af25a0…` = パッチ前バックアップと完全一致 |
| `lib/client.js` の mtime / ctime | 1985-10-26 / 2026-11-21 01:05:46 |

11/20 21:58 にビルド適用されたが、**11/21 01:05:46 に `client.js` 単体が
ビルド前の内容で上書き**された。再適用直後（01:05:53）に
`dsh-web-agentrouter` が再起動しており、その 1 秒前の書き込みである。

npm の再インストール痕跡はなく、バージョンは 0.2.2-rc.5 のまま。
`package.json` も 11/19 のまま。したがってパッケージ全体の reify
ではなく**単一ファイルの上書き**と判断する（実行主体は特定できず）。

## 検証 2: 設計上、体感は改善したか

改善していない。根拠は次のとおり。

- `refreshList()` はキャッシュで `summaries` を埋めた後も
  無条件に `remote.session.list({})` を呼ぶ（往復は 1 回も減らない）。
- `doOpen()` はキャッシュで `installWindow()` した直後に
  `await events.open()` へ入り、follow の opened スナップショットが
  1 RTT で届いた時点の `replace` で即座に上書きされる。
- 先描画が見えるのは高々 1 RTT 分で、`open()` が解決する時刻は
  一切変わらない。`retain().ready` を待つ呼び出し側の体感も同じ。
- 初回オープン、cache miss、`projections` 欠如では効果ゼロ。

## 検証 3: 副作用リスク

前回実装には効果に見合わないリスクも含まれていた。

- `skipSettlementRetirement=true` でも `baseSeq` / `historyWasPartial` /
  `projections.seed` / `eventSource.replace` は古い値で上書きされる。
- follow が失敗すると `openState='error'` になるが古い window が残る。
- 古い `assistantStream.activeAttempt` が幽霊の入力中行を描画し得る。
- キャッシュ由来の `running=true` が `engagedSessions` を汚す。
- 会話本文を `localStorage` に平文保存し、TTL / 容量上限 / LRU が無い。

よって、**再適用は行わない**（効果 < リスク）。

## 検証 4: 「未知以外はキャッシュ」の実現可能性

実現可能だが、Host 側の protocol 変更が必須。

- `SessionListRequest.cursor?: string` は wire 型に既に存在するが、
  Host の `list(_request)` は完全に無視している（予約済みフィールド）。
- `remote.session.follow` には cursor / throughSeq が無く、
  `RemoteJournalStream.resumeCursor` は follow 再開パラメータではない。
- つまり「どこまで見たか」を永続化して差分取得する経路は現状存在しない。

推奨設計は後続 ADR を参照すること。

## 環境上の制約

Host 側エントリ（`index.js` / `file-references.js` / `skill-catalog.js`）
は TypeScript デコレータ `@Remote` を含み、この環境の tsdown は
変換しない。11/20 21:56 に実際に構文エラーが発生している。
したがって Host 側の変更を**この環境から適用することはできない**。
上流 `deepseek-ai/deepseek-harness` での実装が必要である。
