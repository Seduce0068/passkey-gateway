---
type: Runbook
title: "残るヘルス警告の切り分け（2026-11-30）"
description: "failed system units / boot update / security scan の3警告が1件の古い失敗とスキャナの粗いパターン一致であることを記録"
tags:
  - ops
  - health
  - security
generated:
  by: dsh-agent
  at: "2026-11-30T12:45:00+09:00"
verified:
  by: dsh-agent
  at: "2026-11-30T12:44:00+09:00"
status: stable
---

## 結論

3つの警告は **2件の原因**に統合できる。どちらも今回の変更とは無関係で、
安全に触れるものではなかった。

## 1. `failed system units (1)` と `boot update failed`

どちらも `system-all-update-boot.service` のことだった。

- 状態: `failed (Result: exit-code)` since **2026-11-22 19:46**（1週間前）
- ログ: `[SUCCESS] Fwupd Update completed successfully` の直後に
  `[WARN] Some update tasks failed` で `status=1`
- ヘルスレポートの `fu=$(systemctl --failed --no-legend | wc -l)` は
  正しく 1 を検出している（バグではない）

再実行には root 権限と外部更新を伴うため、今回は触らない。
次回メンテナンス時にログ全体を読んで失敗した更新タスクを特定するのが安全。

## 2. `security scan` の FAIL

`docs/security-scan.log` の 2026-11-30 06:15 が
`FAIL secrets=60 world_writable=1` を出している。

内訳（値は読まない）:

| 分類 | 件数 | 評価 |
| --- | ---: | --- |
| `aws:` | 17 | pnpm store のハッシュファイルとテスト用プローブが中心。誤検知 |
| `github:` | 13 | `.dsh/.env` 等の既知設定ファイル。パターン一致 |
| `openrouter:` | 1 | `.omo/agent/auth.json`。既知設定 |
| `world-writable:` | 1 | Android 関連アイコン等。機微情報なし |

確認した実際の権限:

```text
600 <user>:<user> /home/<user>/.dsh/.env
600 <user>:<user> /home/<user>/.dsh-agentrouter/.env
600 <user>:<user> /home/<user>/.config/opencode/dsh.env
```

つまり**秘密ファイル自体は適切に保護されており**、スキャナが
ホーム全体を粗いパターンで走査して警告しているだけである。
`.env` を削除・改名すると DSH サービスが壊れるため対処しない。

スキャナを調整するなら、除外リスト（`.dsh/.env`、`.dsh-agentrouter/.env`、
pnpm store、プローブ用ソース）を持つべきだが、これは仕様変更にあたるため
今回は提案に留める。

## 残す判断

- `disk pending sectors (smartd alerts=48)` は `/dev/sda` の硬件兆候で
  継続観察が必要。データ保全の観点から最も優先度が高い。
- ヘルスレポートの WARN は 5 件のまま（解消した2件: disk / memory / serve mappings は別記録）。
