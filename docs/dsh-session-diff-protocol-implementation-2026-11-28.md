---
type: Report
title: "差分 list protocol ローカル実装と計測結果"
description: "上流 checkout に差分 list を実装し、受け入れ基準を spec で計測した記録（上流送信なし）"
tags:
  - dsh
  - protocol
  - session
  - implementation
generated:
  by: dsh-agent
  at: "2026-11-28T21:06:00+09:00"
status: draft
---

## 概要

上流 checkout `passkey-gateway/.scratch/dsh-source` に差分 list protocol を
実装した。**上流への PR 提出・push は行っていない**。変更は checkout の
作業ツリーにのみ存在する（未コミット）。

## 変更内容

### wire 型と生成物

- `packages/api/session-controller/src/types.ts`: `SessionListValue` に
  `nextCursor` / `removed` / `protocolVersion` を追加。
- `tsx scripts/generate-typert.ts` で40個の Typert 成果物を再生成。
  生成物は `.gitignore` 対象だが、`lib/typert.remote-client.js` に
  `nextCursor` / `protocolVersion` が反映されたことを確認。

### Host

- `src/list.ts`: `ApiSessionList` に cursor 付きスナップショット Map を保持。
  `listDelta(request, signal)` を追加し、cursor 省略時は full、
  指定時は changed 行と `removed` を返す。`remoteAccess.allows()` を
  差分・tombstone の両方へ適用。
- `src/index.ts`: `list()` が request を `listDelta()` へ渡す。
- `docs/upgrade-guide/v0.2.2-rc.5/session-list-delta/guide.md` を追加。

### Client

- `src/client/sessions/manager.ts`: `listCursor` を保持し、
  `protocolVersion` があるレスポンスを差分として扱う。
  `applyListDelta()` で既知 baseline に upsert + tombstone を適用し、
  `mergeOrderedBaseline` を呼ばない。`handleConnected()` で cursor を
  リセットし初回 full を取得する。

## 検証結果

| 検証 | 結果 |
| --- | --- |
| `tsx scripts/build.ts --scope typecheck` | 5 passed, 0 failed |
| 関連 spec 6 ファイル | 135 tests passed |
| 新規 `session-list-cursor.client.spec.ts` | 3 tests passed |
| 新規 `session-list-cursor.host.spec.ts` | 2 tests passed |
| Betterleaks（変更ファイル 6 件） | no leaks found |
| `git diff --check` | OK |

転送量計測（spec 内 `result.value` の UTF-8 JSON 長、20 行）:

- full: 1,801 B
- no-change: 52 B
- ratio: **0.0289（2.9%）**、閾値 0.5 を大幅に下回る

意味: cursor を進めるたびに一覧の再送バイトがほぼゼロになる。
呼出回数自体は減らない（差分化は転送量の削減）。

## 計画との差分

設計書の案 A（Host storage domain 永続化＋TTL/GC）は
2026-11-29 に追加実装した。`session_list_cache` domain に
cursor 付きスナップショットを保存し、TTL 24h / 最大 1000 レコードの
retention sweep を次回 list 読み取り時に best-effort で実行する。
無効レコードは `backup-and-skip` で退避し起動を止めない。

ローカルコミット（上流 push なし、detached HEAD）:

- `2ccbb4c2` — 差分 list protocol の初回実装
- `ccfa9811` — storage domain 永続化と TTL/GC

follow 差分（第二段）は未実装。list の実測を先に取得する計画どおり。
TTL sweep の専用 spec は追加していない（domain の読み書き・retention
コードを型チェックと既存 spec で検証）。

## 成果物パス

- checkout: `passkey-gateway/.scratch/dsh-source`
- 設計書: `passkey-gateway/docs/dsh-session-diff-protocol-plan-2026-11-28.md`

## 未解決

- follow 差分（第二段）
- follow 差分（cursor / gap repair / assistant baseline）
- 上流送信（未実施・承認待ち）
