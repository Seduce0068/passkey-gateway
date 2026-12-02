# 状況ダッシュボード

更新: 2026-12-02T22:59:10+09:00

## 健康
    + grep -q FAIL
    ++ grep -E '^[0-9]{4}-[0-9]{2}-[0-9]{2}T.*(PASS|FAIL)' /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/backup-verify.log
    + grep -q FAIL
    + line 'disk pending sectors' 'WARN (/dev/sdb(8))'
    + printf '  %-42s %s\n' 'disk pending sectors' 'WARN (/dev/sdb(8))'
      disk pending sectors                       WARN (/dev/sdb(8))
    + line 'boot update' 'WARN (failed (status=1))'
    + printf '  %-42s %s\n' 'boot update' 'WARN (failed (status=1))'
      boot update                                WARN (failed (status=1))
    + grep -q FAIL
    + line 'token freshness' 'FAIL (stale or unknown)'
    + printf '  %-42s %s\n' 'token freshness' 'FAIL (stale or unknown)'
      token freshness                            FAIL (stale or unknown)
    ++ grep -E 'RESULT: (PASS|FAIL)' /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/selftest.log
    + line 'journal size' 'WARN (3.9G (vacuum推奨))'
    + printf '  %-42s %s\n' 'journal size' 'WARN (3.9G (vacuum推奨))'
      journal size                               WARN (3.9G (vacuum推奨))
    + line 'failed system units' 'WARN (1)'
    + printf '  %-42s %s\n' 'failed system units' 'WARN (1)'
      failed system units                        WARN (1)
    SUMMARY: warn=4 fail=1

## バックアップ
- 最新: auto-20261202-191111 (6.1G)
- 深部検証: 2026-12-02T22:54:08+09:00 PASS auto-20261202-191111
- 世代数: 14 / 非auto: 1

## セキュリティ
- 最終スキャン: 2026-12-02T20:31:25+09:00 PASS secrets=0 world_writable=0 bad_perms=0
- selftest: 2026-12-02T22:57:59+09:00 RESULT: PASS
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
- 22:59:22 JST 9s dsh-token-export.service
- 22:59:59 JST 46s dsh-passkey-watchdog.service
- 03:00:38 JST 4h dsh-update.service
- 04:01:33 JST 5h dsh-backup-offsite.service
- 08:04:36 JST 9h dsh-health-report.service
- 05:02:41 JST 4 dsh-backup-verify.service

## jarvisデプロイ
    == RESULT: DANGER（実行時機能不全・サービス停止によるE2E不能・危険な設定。SKIP は OK として扱わない。上記を解消してからデプロイ） ==

## 要対応（root/承認）
- 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）
