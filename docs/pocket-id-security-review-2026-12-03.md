---
type: Report
title: Pocket ID セキュリティ設定レビュー — 2026-12-03
description: 稼働中の Pocket ID v2.19.3 の設定・クライアント・監査ログを点検し、優先度付きで改善点を整理した記録。
tags: [pocket-id, security, review, oidc, passkey]
generated: 2026-12-03T15:05:00+09:00
---

## 結論

大きな欠陥は無く、公開設定・サインアップ・解析は適切に閉じている。
改善推奨は 3 点（監査ログの実 IP、`TRUST_PROXY` の範囲、`sudo-pam` の不要 callback）。

## 稼働・構成

| 項目 | 値 |
| --- | --- |
| バージョン | v2.19.3（最新。2026-11-15 公開） |
| 待受 | `127.0.0.1:14111`（loopback のみ） |
| 公開 | `https://id.serpent.pp.ua`（Cloudflare → 入口 Caddy） |
| DB | SQLite `pocket-id.db`（5.5MB）+ WAL 7.1MB |
| ユーザー | 1 名（admin、有効、パスキー 2 個） |
| OIDC クライアント | `DSH`（confidential, PKCE off, callback: app/code/ha）、`sudo-pam`（public, PKCE, callback: `http://127.0.0.1/`） |

## 設定（環境変数・DB で確認）

| 設定 | 値 | 評価 |
| --- | --- | --- |
| `APP_ENV` | production | OK |
| `ALLOW_USER_SIGNUPS` | disabled | OK（招待/管理者作成のみ） |
| `ALLOW_INSECURE_CALLBACK_URLS` | false | OK |
| `UI_CONFIG_DISABLED` | true | OK（設定を env で再現可能） |
| `ANALYTICS_DISABLED` / `VERSION_CHECK_DISABLED` | true | OK（外部送信なし） |
| `EMAIL_ONE_TIME_ACCESS_AS_UNAUTHENTICATED_ENABLED` | false | OK |
| `SESSION_DURATION` | 43200 分（12h） | 妥当 |
| `TRUST_PROXY` | true | 要検討（下記） |
| `WEBAUTHN_USER_VERIFICATION` | required | OK |
| `WEBAUTHN_ALLOW_SYNCED_PASSKEYS` | true | 方針次第（下記） |
| レート制限 | 有効（既定） | OK |
| 監査ログ保持 | 90 日（既定） | OK |

- `/setup` は入口 Caddy で 404、HSTS/nosniff も付与済み。
- バックアップは `backup-offsite.sh` が SQLite を無停止スナップショット。

## 指摘

1. **監査ログの IP がすべて `127.0.0.1`**（High / 修正・検証済み）
   入口 Caddy が `X-Forwarded-For: {remote_host}` を渡していたため、cloudflared の
   接続元（loopback）が記録されていた。`{client_ip}`（CF-Connecting-IP 由来）へ変更し、
   無停止 reload。修正後のログインで `2001:db8:1352:...`（実 IPv6）が記録されることを確認
   （2026-12-03T06:14Z / 06:24Z）。
2. **`TRUST_PROXY=true` は全アドレスを信頼**（Medium / 適用済み）
   `TRUST_PROXY=127.0.0.1` に変更し、コンテナを再作成（2026-12-03）。
   Caddy（loopback）だけを信頼し、X-Forwarded-For から実 IP を取得する。
3. **`sudo-pam` の callback が `http://127.0.0.1/`**（Low / 適用済み）
   device flow では callback を使わないため、`callbackUrls` を空にした（2026-12-03）。
   変更は管理 API（`PATCH /api/oidc/clients/{id}`）で実施し、device authorize が
   200（user_code 発行）を返すことを確認。
4. **同期パスキーを許可**（決定: 維持）
   端末間同期（iCloud/Google）を許す設定。ハードウェアキーを保有しないため `true` を維持する。
   同期アカウントの侵害がパスキー侵害に直結する点だけ認識しておく。
5. **管理者が 1 名**（受容。回復手段で担保）
   2 人目管理者・ハードウェアキーは保有しない方針のため追加しない。
   代わりに「DB のオフサイトバックアップ」「`ENCRYPTION_KEY` の別媒体保管」
   「`pocket-id one-time-access-token` による回復」で端末全損に備える。

## 優先順位

| 優先 | 対応 |
| --- | --- |
| 高 | 実 IP の監査ログ反映を次回ログインで確認（修正済み） |
| 中 | なし（`TRUST_PROXY` と `sudo-pam` callback は適用済み） |
| 低 | `AUDIT_LOG_RETENTION_DAYS` の見直し（同期パスキーは維持、2 人目管理者/ハードキーは対象外） |

## 関連

- `../register/compose.register.yaml`
- `../login-entry/Caddyfile.login`
- [Pocket ID API](pocket-id-api.md)
