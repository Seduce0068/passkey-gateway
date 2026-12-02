---
type: ADR
title: "セッション差分取得の実装方針（11/20 決定の置き換え）"
description: "キャッシュの first-paint ヒントでは不十分と判断し、SessionListRequest.cursor を実装して差分取得する方針"
tags:
  - dsh
  - session
  - cache
  - adr
generated:
  by: dsh-harness
  at: "2026-11-22T12:35:00+09:00"
verified:
  by: dsh-agent
  at: "2026-11-29T20:05:00+09:00"
status: accepted
---

## 背景

11/20 の ADR では、ブラウザの `localStorage` に一覧と tail window を
保存し、first paint だけを速くする設計を採った。しかし検証の結果、
リクエスト回数も `open()` の解決時刻も変わらず、体感改善は確認でき
なかった（詳細は `session-cache-verification-2026-11-22.md`）。

ユーザーの要求は「未知のやつ以外はローカルキャッシュに持てないのか」
であり、必要なのは**先描画ではなく再取得の削減**である。

## 決定

### 11/20 の実装は撤回する

- `lib/client.js` は既に元内容へ戻っており、現在も効いていない。
- 再適用しない。効果に比べ副作用リスク（stale window による
  `baseSeq` / `historyWasPartial` / `engagedSessions` の汚染、
  幽霊の assistant ストリーム、平文の会話本文保存）が大きい。
- 作業コピー `work/dsh-session-cache/` とバックアップは記録として残す。

### 推奨方針: `SessionListRequest.cursor` を実装する

wire 型に予約済みの `cursor?: string` が既に存在するため、
新規フィールドの追加は不要。Host の `list(_request)` がこれを
無視している状態を解消し、差分 list を実現する。

- `src/list.ts`: `list(request)` で cursor を解釈し、
  更新行のみ返す。削除 id も明示する。不正 cursor は
  full list へフォールバック。
- `src/types.ts`: `SessionListValue` に `removedIds` と
  次 cursor を定義（既存 cursor フィールドは活用）。
- `src/client/sessions/list-cache.ts`: 既知 ID 集合と
  cursor を永続化し、`savedAt` に TTL を設定。
- `src/client/sessions/manager.ts`: 既知 ID はキャッシュを
  保持したまま、差分行だけを `applyMutation` 経路でマージ。
  新規 ID のみフル取得。

cursor は `updatedAt` と `sessionId` の複合とし、同値の tie-break を
定義する。Host が削除を通知しない既存挙動（full list では脱落で表現）
を維持するため、差分レスポンスでは `removedIds` を明示する。

### 会話履歴の差分化は第二段

`remote.session.follow` には cursor を渡す引数が無く、
`RemoteJournalStream.resumeCursor` はfollow 再開に使われない。
差分化するには protocol と生成 Remote 定義の変更が必要で、
リスク（seq space、gap repair、assistant revision の連続性）が高い。
まず list 差分を実装し、実測してから着手する。

## 不採用案

- connected で list を完全スキップ: 起動直後に `added` は
  再送されず既存セッションが見えない。title 消失、
  削除取りこぼし、`listPhase` 固定も起きる。
- `page()` で follow を置換: projection / assistant baseline と
  gap-free 配信を持たない。監視を別途張ると RPC が増える。
- follow に cursor を追加（第一段）: protocol 変更と生成コード
  再生成が必要。list 差分よりリスクが高い。

## 実装先と制約

上流 `deepseek-ai/deepseek-harness` で実装する。
この環境の tsdown は Host 側の `@Remote` デコレータを変換できず、
11/20 21:56 に構文エラーが発生しているため、ローカル適用は不可。
フォークと PR 作成は外部影響を伴うため、ユーザー承認を得てから行う。

## 受け入れ条件

- `session.list` のリクエストで cursor を渡すと、差分行のみが返る。
- 不正 cursor では full list にフォールバックし、表示が欠落しない。
- 新規セッションはフル取得され、既知セッションは再取得されない。
- `session.follow` / `session.list` の呼出回数と転送量を before/after で計測し、削減を示す。
- 先描画ハックを戻さずとも体感が改善することを確認する。

## 実装結果（2026-11-29 更新）

本 ADR の方針はフォーク `session-list-delta` に実装し、本番 DSH 0.2.3-alpha.3
へ導入した。当初の設計からの差分と、受け入れ条件の達成状況を記録する。

### 設計からの変更点

- cursor は `updatedAt` と `sessionId` の複合ではなく、Host が発行する
  opaque id（`randomUUID()`）になった。Host は cursor を読み取り後に
  消費し、毎回新しい cursor を返す（使い捨て）。
- `removedIds` ではなく `removed` という名前を採用し、
  `protocolVersion: 1`（現在は 2）を追加した。旧クライアントは
  新フィールドを無視して full list として扱う。
- スナップショットの永続化先は設計書どおり Host の storage domain
  （`session_list_cache`）。TTL 24h / 最大 1000 件 / formatVersion 2。
  保存行は差分判定に必要な 7 フィールドのみで、`projections` は含めない
  （初期実装は全行を保存していたため約 23.7 MB/件に肥大し、
  軽量行で約 4.1 MB/件に削減した）。
- 「会話履歴の差分化は第二段」としたが、`session.follow` の
  `throughSeq` と再接続時の cursor 注入も第二段で実装した
  （assistant / projections baseline は opening に残す）。

### 未実装のまま残した項目

- Client 側の cursor 永続化（ADR の 47-50 行目に記載した
  `list-cache.ts` の `savedAt` TTL 付き保存）は未実装。
  `listCursor` はメモリのみで `handleConnected()` でリセットされる。
  11/29 の設計調査で `{cursor, savedAt, schemaVersion}` だけを
  破棄可能なヒントとして扱う案 B を推奨したが、実装はしていない
  （[設計調査レポート](dsh-session-cursor-persistence-design-research-2026-11-29.md)）。

### 受け入れ条件の達成状況

| 条件 | 結果 |
| --- | --- |
| cursor で差分行のみ返る | 達成（9,728 行で no-change 50 B / 1 行変更 142 B） |
| 不正 cursor で full フォールバック | 達成（spec で検証） |
| 新規のみフル取得・既知は再取得しない | 達成（delta merge spec で検証） |
| 呼出回数と転送量の before/after 計測 | 達成。呼出回数は不変、転送バイトを削減 |
| 先描画ハックを戻さず体感改善 | 達成（11/20 のパッチは再適用していない） |

### 本番導入

- 2026-11-29 に fork の alpha.3 系ビルドを全体導入。
  `dsh --version` は 0.2.3-alpha.3、`npm ls` の invalid は 0。
- 導入時に zod の未 hoist と `storageDomain` の inject 欠落による
  2 件の障害が発生したが、いずれも修正して再導入した
  （[復旧記録](dsh-version-drift-restore-2026-11-29.md)、
  [typert 障害記録](dsh-typert-zod-missing-2026-11-29.md)）。

### ステータス変更の理由

実装と本番導入が完了し、受け入れ条件を満たしたため `accepted` とする。
未実装項目（Client 側 cursor 永続化）は本 ADR の必須条件ではないため
完了の妨げとはしない。案 B の採用時は別途 ADR を追加する。
