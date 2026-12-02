# 状況ダッシュボード

更新: 2026-12-02T21:04:31+09:00

## 健康
      disk pending sectors                       WARN (/dev/sdb(8))
      boot update                                WARN (failed (status=1))
      journal size                               WARN (3.9G (vacuum推奨))
      failed system units                        WARN (1)
    SUMMARY: warn=4 fail=0

## バックアップ
- 最新: auto-20261202-191111 (6.1G)
- 深部検証: 2026-12-02T19:17:48+09:00 PASS auto-20261202-191111
- 世代数: 14 / 非auto: 1

## セキュリティ
- 最終スキャン: 2026-12-02T20:31:25+09:00 PASS secrets=0 world_writable=0 bad_perms=0
- selftest: 2026-12-02T20:17:26+09:00 RESULT: PASS
- CI dsh-config: no-run
- CI grobalOpencodeSettings: no-run
- CI jarvis: no-run
- CI workflows: no-run

## パッチ（承認待ち）
    result: ready=0 applied=2 conflict=9

## リポジトリ
- dsh-config-export: uncommitted=0 unpushed=0
- jarvis: uncommitted=0 unpushed=0
- opencode: uncommitted=4 unpushed=121

## タイマー次回
- 21:04:41 JST 7s dsh-token-export.service
- 21:06:30 JST 1min dsh-passkey-watchdog.service
- 03:02:42 JST 5h dsh-update.service
- 04:09:05 JST 7h dsh-backup-offsite.service
- 08:06:07 JST 11h dsh-health-report.service
- 05:10:12 JST 4 dsh-backup-verify.service

## jarvisデプロイ
    == RESULT: DANGER（実行時機能不全・サービス停止によるE2E不能・危険な設定。SKIP は OK として扱わない。上記を解消してからデプロイ） ==

## 要対応（root/承認）
- 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）
