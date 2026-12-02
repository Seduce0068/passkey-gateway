---
type: incident-report
title: DSH ホーム統合で workspace.json がマージされずセッションが「グループ無し」になった問題
description: agentrouter → ~/.dsh 移行時に storages/workspace.json の sessionIds が統合されず、UI に履歴が表示されなかった障害の修正
tags: [dsh, migration, workspace, session]
status: stable
generated: 2026-11-25T22:00:00+09:00
verified:
  - at: 2026-11-25T22:00:00+09:00
    level: verified
---

## 症状

- `dsh-web-agentrouter.service` を `DSH_HOME=~/.dsh` に統合した後、サイドメニューに
  `default-workspace` プロジェクトしか表示されない。
- そのプロジェクトにもセッションがほぼ無く、残りは「グループ無し」に大量に埋まっている。
- セッション実体（`.jsonl.zstd`）は旧 8,691 件がすべて `~/.dsh/sessions` に移行済みだった。

## 原因

`storages/workspace.json` が移行されず、旧 `.dsh` 側の **1 workspace / 8 sessionIds** のままだった。

| ファイル | workspace 数 | sessionIds 数 |
| --- | --- | --- |
| `~/.dsh/storages/workspace.json`（移行後） | 1 | 8 |
| `~/.dsh-agentrouter/storages/workspace.json`（旧） | 12 | 143 |

セッション一覧は `workspace.json` の `sessionIds` を参照して描画するため、
実体がディスクにあても workspace に登録されていないセッションは
「グループ無し」として扱われる。

`dsh-home-consolidation-prep-2026-11-25.md` で「workspace.json は衝突する。
保持する版を明示決定する」と警告されていたが、実体の rsync のみが行われ、
workspace.json のマージが漏れていた。

## 修正

1. 現行 workspace.json を
   `passkey-gateway/backup/workspace.json.pre-merge-20261125-215704` へ退避。
2. 旧 agentrouter の 12 workspace 定義をマージ。
   - 同じ path（default-workspace）は `sessionIds` を和集合（8 + 77 = 85）
   - 他の 11 workspace はそのまま追加
   - `archivedSessionIds` / `pinnedSessionIds` も和集合
   - `global.workspaceIds` からテーブルに無い古い ID（`3c7dd994`）を除去して整合性を確保
3. DSH を停止 → ファイル適用（`600`）→ 再起動。

## 検証

| 項目 | 結果 |
| --- | --- |
| セッション実体の移行 | 旧 8,691 件 → 新 8,700 件（欠落なし） |
| マージ後 workspace 数 | 12 |
| マージ後 sessionIds | 151（重複なし・実体すべて存在） |
| `workspaceIds` 整合性 | True |
| 再起動後も保持 | 12 workspace / 151 sessionIds |
| `:3081` トークンなし | 401（正常） |
| `:8445` entry | 302（正常） |

## 補足

- DSH の再起動で起動トークンが変わったため、初回ログインには最新のトークン付き URL が必要。
- 401 画面の案内（`DSH_AUTH_GUIDE`）にトークン取得コマンドを記載済み。
- スマホからは Termux で PC に SSH して `journalctl` コマンドを実行できる。
- 今後ホーム統合を行う際は、セッション実体の rsync に加えて
  `storages/workspace.json` のマージが必須。
