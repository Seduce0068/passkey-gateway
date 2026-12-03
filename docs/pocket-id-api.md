---
type: Reference
title: Pocket ID 管理 API の設定と使い方
description: 管理 API キーの作成・保管と、CLI からの確認操作（ユーザー/クライアント/監査ログ）の手順。
tags: [pocket-id, api, oidc, automation]
generated: 2026-12-03T15:08:00+09:00
---

## 仕組み

Pocket ID の管理 UI はすべて REST API（`/api/...`）を通る。API キーを `X-API-KEY` に付ければ
同じ操作をスクリプトから行える。キーは**作成した管理者の権限**で動作する。

一覧 API は `pagination[page]` / `pagination[limit]` を受け、結果は `data` と `pagination` に入る。

## キーの作成

1. `https://id.serpent.pp.ua` に管理者でサインイン
2. **Administration → API Keys → Add API Key**
3. Name（例: `dsh-cli`）、Description、**Expires At**（例: 90 日後）を入力
4. 作成直後に一度だけ表示されるキーをコピー

`STATIC_API_KEY` 環境変数でも固定キーを設定できるが、通常は UI の API キーを使う。

## 保管（チャットに貼らない）

```bash
install -d -m 700 ~/.config/pocket-id
read -rsp 'Pocket ID API key: ' K && printf '%s' "$K" > ~/.config/pocket-id/api-key
unset K
chmod 600 ~/.config/pocket-id/api-key
```

- 読み取り先: `~/.config/pocket-id/api-key`（0600）
- 環境変数 `POCKET_ID_API_KEY` があればそちらを優先
- URL は `POCKET_ID_URL`（既定 `https://id.serpent.pp.ua`）で変更可

## 使い方（`scripts/pocket-id-api.sh`）

```bash
scripts/pocket-id-api.sh verify        # キーの有効性とユーザー数
scripts/pocket-id-api.sh users         # email / admin / disabled
scripts/pocket-id-api.sh clients       # id / name / public / pkce
scripts/pocket-id-api.sh client-audit  # セキュリティ設定の監査（HIGH で exit 1）
scripts/pocket-id-api.sh api-keys      # 名前・作成日・最終使用・期限
scripts/pocket-id-api.sh audit         # 直近 50 件（時刻・イベント・IP）
scripts/pocket-id-api.sh config        # アプリケーション設定（全件）
```

### クライアント設定の監査（`client-audit`）

`GET /api/oidc/clients` の各クライアントについて、次のフラグを一覧し、危険な組み合わせを指摘する。

| フラグ | 意味 | 判定 |
| --- | --- | --- |
| `isPublic` | クライアントシークレット無し | public かつ PKCE 無効は **HIGH** |
| `pkceEnabled` | PKCE（S256） | 秘密クライアントでも有効化を推奨 |
| `requiresPushedAuthorizationRequests` | PAR 必須 | oauth2-proxy 非対応のため **HIGH** |
| `requiresReauthentication` | 毎回パスキー要求 | 高価値クライアントのみ |
| `skipConsent` | 同意画面を省略 | ファーストパーティなら可 |
| `callbackUrls` | 戻り先 | `http://`（localhost 以外）は **HIGH** |

API 側でも `filters[pkceEnabled]=false`、`filters[requiresPushedAuthorizationRequests]=true` などの
サーバー側フィルタが使える（`sort[column]` も同名のフラグを取れる）。

## 注意

- キーは管理者相当。漏えい時は **Administration → API Keys** から即 Revoke。
- 有効期限を必ず設定し、更新日を TODO に残す。
- 破壊的操作（ユーザー削除・クライアント変更）は、まず `users` / `clients` で現状を確認してから。
- 監査ログの IP が `127.0.0.1` のままなら、入口 Caddy の XFF 設定を確認する
  （[セキュリティレビュー](pocket-id-security-review-2026-12-03.md)）。
