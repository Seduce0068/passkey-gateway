# 定期実行・常駐サービスの一覧と所見（2026-11-09）

## 1. ユーザーsystemdタイマー（確認済み）

| タイマー | スケジュール | 次回 | 目的 |
|---|---|---|---|
| `dsh-passkey-watchdog.timer` | 2分毎 | 随時 | ゲート監視・自動復旧 |
| `dsh-backup-offsite.timer` | 毎日04:00 | 11-09 04:00 | オフサイトバックアップ |
| `dsh-backup-verify.timer` | 毎週月曜05:00 | 11-09 05:04 | バックアップ深部検証 |
| `dsh-health-report.timer` | 毎日08:00 | 11-09 08:01 | 健康点検（露出チェック含む） |
| `dsh-github-inventory.timer` | 毎週月曜09:00 | 11-09 09:00 | GitHub棚卸し |

## 2. cron

| スケジュール | 実行者 | 内容 | 評価 |
|---|---|---|---|
| 毎時00分 | root | `timeshift --check --scripted` | 正常（週次スナップショット） |
| 7-23時 毎時30分 | root | anacron起動 | 正常 |
| 毎日03:10 / 日曜03:30 | root | e2scrub | 正常 |
| **2時間毎** | root | qpm-cli（catalog/license/verify等 6ジョブ） | 意図的導入と確認（自動upgradeの方針は要判断） |
| 10分毎 | <user> | opencode-tab-monitor | ユーザー設定 |

## 3. 常駐ユーザーサービス（主要）

| サービス | 状態 | 備考 |
|---|---|---|
| `dsh-web` / `dsh-web-agentrouter` | active | DSH本体（3080/3081、loopback） |
| `dsh-web6` | active | socatによるIPv6ループバック→3080フォワーダ |
| `openclaw-gateway` | active | 127.0.0.1:18789（loopbackのみ） |
| `system-diag-watch` | active | ネットワーク変化の記録 |
| `system-all-update` / `startup-update` | inactive（oneshot） | 起動時更新用 |

## 4. 所見・要対応（root/ユーザー確認）

### 4.1 QPM3（Qualcomm Package Manager）— 意図的導入と確認

- `/usr/bin/qpm-cli` → `/opt/qcom/QPM3/bin/qpm-cli`（v4.0.0.0）。`/etc/cron.d/qpm3cronjob` の
  ヘッダは「crontab entries for the qpm package」で、QAIRT（`~/ドキュメント/qairt` 4.2G）導入に伴う**正規パッケージ**と判断。
- `*:18555`（全IF）はQPM3関連のroot待受。**UFW既定DROPでLANからは遮断**。
- **方針決定（2026-11-11）**: 自動アップグレード行は**無効化**（コメントアウト）。
- 更新は**月1回の手動**: `sudo qpm-cli --catalog-refresh --upgrade`（QAIRTとの整合確認後）。
- ライセンス検証/復旧・product-info・chipset catalog・cleanup等のcronは維持。
- `18555/tcp`はUFWで**明示DENY**（IPv4/IPv6）。既定DROPと合わせて二重防御。

### 4.2 journald のサイズ上限なし

- `/etc/systemd/journald.conf` はデフォルト（`SystemMaxUse`未設定）で **3.9G**。
- 推奨（root）:

  ```bash
  sudo mkdir -p /etc/systemd/journald.conf.d
  printf '[Journal]\nSystemMaxUse=1G\n' | sudo tee /etc/systemd/journald.conf.d/99-size.conf
  sudo systemctl restart systemd-journald
  ```

### 4.3 その他

- Home Assistant: `ip_ban_enabled`＋MFA（`pending-root-actions.md` §2）。
- ディスク: journal/旧カーネル/npm/bun/target の整理（同 §3）。

## 5. 結論

- 定期実行は**すべて意図どおり有効**（watchdog/backup/verify/health/inventory）。
- 唯一の要確認は **QPM3のroot cronと全IF待受**。ユーザー判断待ち。
