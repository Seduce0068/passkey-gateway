# ドキュメント索引（2026-11-09）

## 総括・現状
- [STATUS.md](STATUS.md) — **現在の状況ダッシュボード（自動生成）**
- [DECISIONS.md](DECISIONS.md) — **意思決定記録（背景・状態の集約）**
- [MAINTENANCE.md](MAINTENANCE.md) — 日次/週次/月次/四半期の保守チェックリスト
- [passkey-sudo-design.md](passkey-sudo-design.md) — **sudoにパスキー（Pocket ID device flow）設計**
- [face-auth-passkey-investigation-2026-11-10.md](face-auth-passkey-investigation-2026-11-10.md) — 顔認証/パスキー調査結果
- [api-key-rotation.md](api-key-rotation.md) — **APIキーのローテーション手順（DeepAI）**
- [backup-secret-hygiene.md](backup-secret-hygiene.md) — バックアップへの秘密混入対策
- `scripts/agent-sudo.sh` — エージェント用sudo（URLをチャット転記して承認）
- [FINAL-SUMMARY.md](FINAL-SUMMARY.md) — 環境全体の完成版サマリ
- [pending-root-actions.md](pending-root-actions.md) — **root作業・承認待ちの実行手順**
- [operations-schedule.md](operations-schedule.md) — 定期実行・常駐サービスの一覧/所見
- [system-health-anomalies-2026-11-09.md](system-health-anomalies-2026-11-09.md) — 健康異常（HDD/Warp更新）
- [verification-report-2026-11-09.md](verification-report-2026-11-09.md) — 総合検証レポート
- [current-state-2026-11-08.md](current-state-2026-11-08.md) — 作業ログ・現状（§1〜§73）
- [コンテナツール導入記録](container-tools-setup-2026-11-21.md) — 2026-11-21

## セキュリティ
- [security-posture.md](security-posture.md) — セキュリティ態勢（パスキー・権限・セッション）
- [security-exposure-audit-2026-11-09.md](security-exposure-audit-2026-11-09.md) — ネットワーク露出監査
- [dependency-vulnerability-check-2026-11-09.md](dependency-vulnerability-check-2026-11-09.md) — 依存の更新・脆弱性チェック
- [sudoers-stage2-applied.md](sudoers-stage2-applied.md) — sudo縮小（A案）適用
- [docker-group-separation.md](docker-group-separation.md) — dockerグループ分離
- [mobile-access.md](mobile-access.md) — スマホからのアクセス（DSH 2層目認証）

## バックアップ・復旧
- [backup-restore.md](backup-restore.md) — オフサイトバックアップと復元
- [timeshift-decision.md](timeshift-decision.md) — Timeshift導入と外付けSSD
- [scripts-and-backup-disk.md](scripts-and-backup-disk.md) — スクリプト正本一覧とディスク識別子（旧 .bak の移動先）
- [oci-decommission-runbook.md](oci-decommission-runbook.md) — OCI削除手順
- [updateunit-fix] — 起動時更新のロック競合対策（`systemd/` を参照）

## 監視・自動化
- [502 インシデント](incident-502-agentrouter-2026-11-22.md) — agentrouter 停止
- [502 インシデント（Caddy 再作成）](incident-502-caddy-recreate-2026-12-02.md) — 無停止 reload と上流再試行
- [health.log](health.log) / [backup-verify.log](backup-verify.log) / [watchdog.log](watchdog.log) / [backup-offsite.log](backup-offsite.log)
- `../scripts/health-report.sh` — 21項目点検（毎日08:00）
- `../scripts/verify-backup.sh` — バックアップ深部検証（毎週月曜05:00）
- `../scripts/github-inventory.sh` — リポジトリ棚卸し（毎週月曜09:00）
- `../scripts/gitignore-audit.sh` / `../scripts/github-repo-review.py` — 監査

## GitHub
- [github-inventory-latest.md](github-inventory-latest.md) — リポジトリ棚卸し最新
- [github-personal-repo-review-2026-11-09.md](github-personal-repo-review-2026-11-09.md) — 個人リポレビュー
- [gitignore-audit-2026-11-09.md](gitignore-audit-2026-11-09.md) — gitignore監査
- [legacy-urls.md](legacy-urls.md) — 旧 `/agent` 互換
- [github-mcp.md](github-mcp.md) — GitHub MCP接続

## jarvis・連携設計
- [jarvis-oci-decommission-assessment.md](jarvis-oci-decommission-assessment.md) — OCI削除可否
- [jarvis-generalization-proposal.md](jarvis-generalization-proposal.md) — ランタイム非依存化
- [jarvis-muse-dsh-roles.md](jarvis-muse-dsh-roles.md) — 役割分担
- [remote-access-and-muse-plan.md](remote-access-and-muse-plan.md) — リモートアクセス/Muse
- [tailscale-exit-study.md](tailscale-exit-study.md) — Tailscale脱却調査

## 調査レポート
- [tooling-research-2026-11-09.md](tooling-research-2026-11-09.md) — DSH/Muse/opencode/VSCode/Zed
- [community-research-2026-11-09.md](community-research-2026-11-09.md) — コミュニティ情報
- [deep-modules-prompt-analysis.md](deep-modules-prompt-analysis.md) — 「deepen modules…」分析
- [agent-skills-research-2026-11-20.md](agent-skills-research-2026-11-20.md) — Agent Skills / SKILL.md の仕様・採用動向・著名リポジトリ・セキュリティ調査
- [skill-description-audit-2026-11-20.md](skill-description-audit-2026-11-20.md) — 67 スキルの仕様準拠と起動トリガーの静的監査
- [Edge PWA の分割画面調査](android-edge-pwa-split-screen-2026-11-21.md)
- [WebAPK と拡張対応ブラウザ調査](webapk-extension-browser-research-2026-11-21.md)
- [スマホのバッテリー消費調査](battery-drain-dsh-mobile-investigation-2026-11-21.md)
- [JEV（Jev）と Lean のシステム開発活用調査](jev-lean-systems-development-research-2026-11-26.md) — 2026-11-26
- [opencodeGO で jev-1.14 を使う方法の調査](opencodego-jev-setup-research-2026-11-26.md) — 2026-11-26

## AGENTS.md / Skills
- [agents-skills-review-2026-11-09.md](agents-skills-review-2026-11-09.md) — レビュー本体
- [agents-skills-review-proposals/README.md](agents-skills-review-proposals/README.md) — 修正パッチ一式（適用状況）

## 計画・履歴（初期設計・参考）
- [cutover.md](cutover.md)
- [entry-plan.md](entry-plan.md)
- [open-questions.md](open-questions.md)
- [passkey-enrollment.md](passkey-enrollment.md)
- [pause-resume.md](pause-resume.md)
- [registration-handoff.md](registration-handoff.md)
- [rollback.md](rollback.md)
- [s1-layout.md](s1-layout.md)
- [sudoers-proposal.md](sudoers-proposal.md)
- [sudoers-stage1.md](sudoers-stage1.md)
- [sudoers-stage2-plan.md](sudoers-stage2-plan.md)
