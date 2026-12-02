---
type: Report
title: "差分 session list protocol の本番導入完了と storageDomain inject 修正"
description: "fork の差分 protocol を α.3 系全体として導入し、typert/zod と sessionController を健全化した記録"
tags:
  - dsh
  - protocol
  - session
  - deployment
generated:
  by: dsh-agent
  at: "2026-11-29T17:12:00+09:00"
status: draft
---

## 概要

差分 session list protocol（list cursor / follow throughSeq / TTL retention）を
本番 DSH へ導入した。途中、自らの実装バグで障害が起きたが修正して再導入し、
検証して予約リスタートまで完了した。

## 根本原因と修正

opencode が 2026-11-29 16:42 に報告した sessionController 停止の原因は
`ApiSessionList.initialize()` が `ctx.storageDomain` を参照する一方、
親の `SessionController.inject` に `storageDomain` が無かったこと。

修正: `packages/api/session-controller/src/index.ts` の `static inject` に
`storageDomain` を追加（fork コミット `1f7b603fed`）。

検証: typecheck 5 passed、focused specs 252 tests passed、lint 0 errors、
Betterleaks no leaks found。fork remote へ push 済み。

## 導入手順

1. fork で `build:official`（10ゲート通過）→ `release:pack`（420 tarballs）
2. 隔離ツリー `/tmp/dsh-alpha3-test` へ 414 tarballs（Linux 対応分）+ zod を導入
3. 別ポート 3099 で Web 起動: typert.host / session-controller の直接 import OK、
   トークン exchange 303、boot エラー 0
4. 本番をフルバックアップ（`dsh.bak-mixed-20261129-170839` 等）
5. 本番へ 414 tarballs + zod@4.6.6 を導入
6. 予約リスタート（17:13:38 JST）

## 検証結果

| 項目 | 結果 |
|---|---|
| `dsh --version` | 0.2.3-alpha.3 |
| バージョン分布 | `{'0.2.3-alpha.3': 417}` |
| `storageDomain` inject | 2ヒット（修正反映） |
| 差分 protocol | `nextCursor` 1ヒット |
| zod | 4.6.6（hoist 済み） |
| `npm ls -g` invalid | 0 |
| typert.host 直接 import | OK |
| 隔離起動 boot エラー | 0 |

## 成果物

- fork: `Seduce0068/deepseek-harness` `session-list-delta` HEAD `1f7b603fed`
- tgz: `.scratch/dsh-source/dist/npm/` (420)
- incident: `dsh-typert-zod-missing-2026-11-29.md`（opencode）
- restore: `dsh-version-drift-restore-2026-11-29.md`

## 未解決

- 再起動後の実機ログイン（パスキー / PWA）は本人確認待ち
- `subagent-codex` / `subagent-claude-code` は α.2 製で incompatible（ユーザー判断で対応不要）
- install-scripts 3件（larksuite / tencentcloud / dsh-subprocess-local）は保留
