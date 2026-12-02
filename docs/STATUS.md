# 状況ダッシュボード

更新: 2026-12-02T22:35:53+09:00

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
- 22:35:56 JST 411ms dsh-token-export.service
- 22:37:31 JST 1min dsh-passkey-watchdog.service
- 03:04:11 JST 4h dsh-update.service
- 04:08:07 JST 5h dsh-backup-offsite.service
- 08:06:43 JST 9h dsh-health-report.service
- 05:10:10 JST 4 dsh-backup-verify.service

## jarvisデプロイ
    == RESULT: DANGER（実行時機能不全・サービス停止によるE2E不能・危険な設定。SKIP は OK として扱わない。上記を解消してからデプロイ） ==

## 要対応（root/承認）
- 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）
