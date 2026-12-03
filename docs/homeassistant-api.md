---
type: Reference
title: Home Assistant API トークン（muse 用）
description: muse が HA の REST API を使うための長期トークンの保管場所・使い方・ローテーション。
tags: [homeassistant, api, token, muse, automation]
generated: 2026-12-03T16:40:00+09:00
---

## 保管

| 項目 | 値 |
| --- | --- |
| トークン | `~/.config/homeassistant/muse-token`（0600） |
| 名前 | `muse`（HA の長期アクセストークン） |
| 接続先 | `http://127.0.0.1:8123`（同一ホストのみ） |
| 権限 | 作成したユーザーの全 API 権限（スコープ無し） |

公開ホスト `https://ha.serpent.pp.ua/` は**人向け**（パスキーゲート）であり、API には使わない。
muse は loopback で直接叩く。

## 動作確認（実測）

```text
GET /api/      → 200
GET /api/config → version=2026.12.0, location=自宅, tz=Asia/Tokyo, state=RUNNING
GET /api/states → 57 entities
```

## 使い方

```bash
T=$(cat ~/.config/homeassistant/muse-token)
curl -s -H "Authorization: Bearer $T" http://127.0.0.1:8123/api/
curl -s -H "Authorization: Bearer $T" http://127.0.0.1:8123/api/states | jq '.[].entity_id' | head
```

主なエンドポイント:

| メソッド | パス | 用途 |
| --- | --- | --- |
| GET | `/api/` | 疎通確認 |
| GET | `/api/config` | バージョン・場所・TZ |
| GET | `/api/states` | 全エンティティ状態 |
| GET | `/api/states/<entity_id>` | 個別状態 |
| POST | `/api/states/<entity_id>` | 状態の更新（擬似センサー等） |
| GET | `/api/services` | 利用可能なサービス一覧 |
| POST | `/api/services/<domain>/<service>` | サービス実行（例: `light/turn_on`） |

サービス実行の例:

```bash
curl -s -X POST -H "Authorization: Bearer $T" -H 'Content-Type: application/json' \
  -d '{"entity_id":"light.example"}' \
  http://127.0.0.1:8123/api/services/light/turn_on
```

## ローテーション・失効

- HA → プロフィール → セキュリティ → 長期アクセストークン → `muse` を削除（即時失効）。
- 新規発行後は同じパスへ上書き（0600）。
- トークンを git・チャット・バックアップの平文に置かない（`backup-secrets.sh` の対象外）。

## 注意

- このトークンは**管理者ユーザーの全権限**。muse の侵害＝HA の設定変更が可能。
  必要なら非管理者ユーザーを作り、そのユーザーで再発行して権限を下げる。
- HA は LAN 内 `:8123` で待受。UFW の `tailscale0` 向け許可は退役後も残っているため、
  整理する場合は別途対応する。

## 関連

- [Home Assistant HTTP 設定](homeassistant-http-proxy.md)
- [設定監査](config-audit.md)
