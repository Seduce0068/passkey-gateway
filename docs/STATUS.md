# 状況ダッシュボード

更新: 2026-12-03T00:55:01+09:00

## 健康
      disk pending sectors                       WARN (/dev/sdb(8))
      boot update                                WARN (failed (status=1))
    SUMMARY: warn=2 fail=0

## バックアップ
- 最新: auto-20261202-234330 (6.1G)
- 深部検証: 2026-12-03T00:53:36+09:00 PASS auto-20261202-234330
- 世代数: 14 / 非auto: 1

## セキュリティ
- 最終スキャン: 2026-12-03T00:54:27+09:00 PASS secrets=0 world_writable=0 bad_perms=0 scanned=252416 skipped_dirs=1109
- selftest: 2026-12-03T00:52:06+09:00 RESULT: PASS
- CI dsh-config: no-run
- CI grobalOpencodeSettings: no-run
- CI jarvis: no-run
- CI workflows: no-run

## パッチ（承認待ち）
    result: ready=0 applied=2 conflict=9

## リポジトリ
- dsh-config-export: uncommitted=0 unpushed=0
- jarvis: uncommitted=0 unpushed=8
- opencode: uncommitted=4 unpushed=121

## タイマー次回
- 00:55:10 JST 4s dsh-token-export.service
- 00:56:09 JST 1min dsh-passkey-watchdog.service
- 03:01:29 JST 2h dsh-update.service
- 04:07:07 JST 3h dsh-backup-offsite.service
- 08:09:17 JST 7h dsh-health-report.service
- 05:00:40 JST 4 dsh-backup-verify.service

## jarvisデプロイ
    == RESULT: DANGER（実行時機能不全・サービス停止によるE2E不能・危険な設定。SKIP は OK として扱わない。上記を解消してからデプロイ） ==

## 要対応（root/承認）
- 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）
