# 状況ダッシュボード

更新: 2026-12-03T13:57:37+09:00

## 健康
      disk pending sectors                       WARN (/dev/sdb(8))
      boot update                                WARN (failed (status=1))
    SUMMARY: warn=2 fail=0

## バックアップ
- 最新: auto-20261203-040708 (6.1G)
- 深部検証: 2026-12-03T13:57:09+09:00 PASS auto-20261203-040708
- 世代数: 14 / 非auto: 1

## セキュリティ
- 最終スキャン: 2026-12-03T13:57:24+09:00 PASS secrets=0 world_writable=0 bad_perms=0 scanned=252500 skipped_dirs=1109
- selftest: 2026-12-03T13:55:38+09:00 RESULT: PASS
- CI dsh-config: no-run
- CI grobalOpencodeSettings: no-run
- CI jarvis: no-run
- CI workflows: no-run

## パッチ（承認待ち）
    result: ready=0 applied=1 conflict=10

## リポジトリ
- dsh-config-export: uncommitted=0 unpushed=0
- jarvis: uncommitted=0 unpushed=0
- opencode: uncommitted=0 unpushed=123

## タイマー次回
- 13:57:45 JST 5s dsh-token-export.service
- 13:57:50 JST 10s dsh-gate-guard.service
- 13:59:25 JST 1min dsh-passkey-watchdog.service
- 03:04:34 JST 13h dsh-update.service
- 04:00:42 JST 14h dsh-backup-offsite.service
- 08:05:01 JST 18h dsh-health-report.service

## jarvisデプロイ
    == RESULT: DANGER（実行時機能不全・サービス停止によるE2E不能・危険な設定。SKIP は OK として扱わない。上記を解消してからデプロイ） ==

## 要対応（root/承認）
- 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）
