# 状況ダッシュボード

更新: 2026-12-08T20:56:27+09:00

## 健康

      disk pending sectors                       WARN (/dev/sdb(8))
      boot update                                WARN (failed (status=1))
      failed system units                        WARN (3)
    SUMMARY: warn=3 fail=0

## バックアップ

- 最新: auto-20261208-204828 (6.3G)
- 深部検証: 2026-12-08T20:54:55+09:00 PASS auto-20261208-204828
- 世代数: 14 / 非auto: 1

## セキュリティ

- 最終スキャン: 2026-12-08T20:56:24+09:00 PASS secrets=0 world_writable=0 bad_perms=0 scanned=301667 skipped_dirs=1219
- selftest: 2026-12-08T20:55:31+09:00 RESULT: PASS
- CI dsh-config: no-run
- CI grobalOpencodeSettings: no-run
- CI jarvis: no-run
- CI workflows: no-run

## パッチ（承認待ち）

    READY     dsh_jarvis_mcp.patch
    result: ready=1 applied=1 conflict=9

## リポジトリ

- dsh-config-export: uncommitted=0 unpushed=0
- jarvis: uncommitted=1 unpushed=0
- opencode: uncommitted=0 unpushed=0

## タイマー次回

- 20:56:31 JST 1s dsh-token-export.service
- 20:56:44 JST 14s dsh-gate-guard.service
- 20:57:58 JST 1min dsh-passkey-watchdog.service
- 20:59:22 JST 2min dsh-agent-pull.service
- 00:04:54 JST 3h dsh-agy-usage.service
- 03:04:38 JST 6h dsh-update.service

## jarvisデプロイ

    == RESULT: DANGER（実行時機能不全・サービス停止によるE2E不能・危険な設定。SKIP は OK として扱わない。上記を解消してからデプロイ） ==

## 要対応（root/承認）

- 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）
