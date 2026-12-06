# 状況ダッシュボード

更新: 2026-12-06T08:03:10+09:00

## 健康

      disk pending sectors                       WARN (/dev/sdb(8))
      boot update                                WARN (failed (status=1))
      failed system units                        WARN (3)
    SUMMARY: warn=3 fail=0

## バックアップ

- 最新: auto-20261206-040707 (6.4G)
- 深部検証: 2026-12-03T15:50:20+09:00 PASS auto-20261203-154211
- 世代数: 14 / 非auto: 1

## セキュリティ

- 最終スキャン: 2026-12-03T14:00:28+09:00 PASS secrets=0 world_writable=0 bad_perms=0 scanned=252501 skipped_dirs=1109
- selftest: 2026-12-03T13:58:02+09:00 RESULT: PASS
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
- opencode: uncommitted=3 unpushed=0

## タイマー次回

- 08:03:17 JST 4s dsh-gate-guard.service
- 08:03:22 JST 9s dsh-token-export.service
- 08:04:06 JST 53s dsh-passkey-watchdog.service
- 08:32:50 JST 29min dsh-config-audit.service
- 03:01:52 JST 18h dsh-update.service
- 03:31:56 JST 19h dsh-plugin-update.service

## jarvisデプロイ

    == RESULT: DANGER（実行時機能不全・サービス停止によるE2E不能・危険な設定。SKIP は OK として扱わない。上記を解消してからデプロイ） ==

## 要対応（root/承認）

- 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）
