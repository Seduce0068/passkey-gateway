# 保守チェックリスト（2026-11-09）

## 毎日（自動）

- 04:00 オフサイトバックアップ（`dsh-backup-offsite.timer`）
- 08:00 健康点検＋状況ダッシュボード更新（`dsh-health-report.timer` → `docs/STATUS.md`）
- 2分毎 watchdog（`dsh-passkey-watchdog.timer`）
- 15秒毎 入口待受ガード（`dsh-gate-guard.timer` → `docs/gate-guard.log`）
- 常駐 ゲートコンテナのライフサイクル記録（`dsh-gate-events.service` → `docs/gate-events.log`）
- 確認: `docs/STATUS.md` の「健康」「バックアップ」を見るだけ。

## 毎週（月曜）

- 05:00 バックアップ深部検証（`dsh-backup-verify.timer`）→ `docs/backup-verify.log`
- 06:00 セキュリティスキャン＋リポジトリselftest（`dsh-security-scan.timer` → `security-scan.log`/`selftest.log`）
  - スキャンは約 50 秒。ベンダー/キャッシュ/セッション保管庫を枝刈りし、設定・秘密の走査対象だけを読む
    （2026-12-02 に `rglob` から `os.walk` 枝刈りへ変更。それ以前は 240 秒超で `verify-all` をタイムアウトさせていた）
- 09:00 GitHub棚卸し（`dsh-github-inventory.timer`）
- 手動確認（5分）:

  ```bash
  passkey-gateway/scripts/health-report.sh | grep -E 'WARN|SUMMARY'
  tail -n1 passkey-gateway/docs/backup-verify.log
  ```

- WARNがあれば `docs/pending-root-actions.md` の該当節へ。

## 毎月

- **依存の脆弱性チェック（自動）**: 毎月1日07:00 `dsh-advisory-check.timer` → `docs/advisory-check.log`。
  手動時は `scripts/advisory-check.sh`。
- **秘密スキャン**: 個人リポジトリの追跡ファイルを検査（dsh-config CI / grobalOpencodeSettings CIが自動）。
- **ディスク**: `df -h /`、`docs/system-health-anomalies-2026-11-09.md` のSMART確認。
- **バックアップ履歴**: `ls -1dt /mnt/timeshift/dsh-passkey-backup/auto-* | head`

## 四半期

- **全ゲート一括検証**: `scripts/verify-all.sh`
- **リポジトリ自己検査**: `scripts/selftest.sh`（shell/python構文・必須ファイル・JSON/YAML・全docリンク）
- **復元ドリル**: 最新バックアップから一時ディレクトリへ展開し、設定/DB/指示ファイルを確認
  （`docs/backup-restore.md`）。
- **AGENTS/Skillsレビュー**: `docs/agents-skills-review-2026-11-09.md` と提案パッチの棚卸し。
- **鍵・認証**: パスキー、APIキー（未ローテーションのもの）、GitHub PATの見直し。
- **設計見直し**: Tailscale/リモートアクセス、jarvis/OCI、Muse連携の計画（`docs/INDEX.md`）。

## インシデント時

- ゲート障害: `docs/security-posture.md`、watchdogログ
- 502 が続く場合: `scripts/gate-reload.sh --check`（検証）→ `--all`（無停止反映）。
  admin socket が無い（終了コード 3）ときだけ `docker compose up -d` で再作成する。
  `journalctl --user -u cloudflared | grep originService` で接続拒否の有無を確認する。
- 漏洩疑い: `docs/security-exposure-audit-2026-11-09.md`
- 復元: `docs/backup-restore.md`
- root作業: `docs/pending-root-actions.md`
