---
type: Reference
title: Muse への接続引き渡し（muse-relay）
description: Muse（外部エージェント）に渡す接続情報・エンドポイント・エラーの読み方・制約をまとめた引き渡しメモ。
tags: [homeassistant, muse, relay, api, handoff]
generated: 2026-12-03T18:20:00+09:00
---

## 渡すもの（これだけ）

| 項目 | 値 |
| --- | --- |
| Base URL | `https://muse-relay.serpent.pp.ua` |
| 認証 | `Authorization: Bearer <RELAY_TOKEN>` |
| 資格情報の数 | **1 本のみ**（他ヘッダは不要） |

`RELAY_TOKEN` は【PC】で次を実行して取得する（64 文字の hex）。

```bash
sed -n 's/^RELAY_TOKEN=//p' ~/.config/homeassistant/muse-relay.env
```

値はチャット・コミット・平文バックアップに残さない。

## 動作確認

```bash
curl -s -H "Authorization: Bearer $RELAY_TOKEN" https://muse-relay.serpent.pp.ua/api/
```

- `200` + `{"message":"API running."}` なら疎通完了。
- 2026-12-03 18:30 JST に Muse からの操作が成立済み（HA 側 `Muse` トークンの `last_used_at` で確認）。

## 使えるもの

REST の `/api/*` のみ。パスはそのまま HA の REST API に対応する。

| メソッド | パス | 用途 |
| --- | --- | --- |
| GET | `/api/` | 疎通確認 |
| GET | `/api/config` | バージョン・場所・TZ |
| GET | `/api/states` | 全エンティティの状態 |
| GET | `/api/states/<entity_id>` | 個別状態 |
| GET | `/api/services` | サービス一覧 |
| POST | `/api/services/<domain>/<service>` | サービス実行（`light/turn_on` 等） |
| POST | `/api/template` | テンプレート評価 |

例（照明を点ける）:

```bash
curl -s -X POST \
  -H "Authorization: Bearer $RELAY_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"entity_id":"light.example"}' \
  https://muse-relay.serpent.pp.ua/api/services/light/turn_on
```

## 使えないもの

- `/api/*` 以外のパス（`404`）
- WebSocket（`/api/websocket`）は中継しない。REST のみ。
- Cookie / セッションは中継で削除される。毎回 Bearer を付ける。

## エラーの読み方

| 応答 | 意味 | 対処 |
| --- | --- | --- |
| **401** | リレートークンが違う/無い | トークンを確認 |
| **404** | `/api/` 以外を叩いた | パスを修正 |
| **403** | 上流 Access が拒否（通常は起きない） | こちらへ連絡 |
| **502 / 503** | HA か Tunnel が停止 | こちらへ連絡 |
| **400** | ボディが不正 | JSON と `entity_id` を確認 |

## 制約・注意

- トークンは **HA の管理者権限**。設定変更もできる。Muse 側の保管を厳重にする。
- レート制限は **IP ごとに 60 リクエスト / 10 秒**。超過すると `429` と `Retry-After`（秒）が返る。
  ポーリングは 30 秒以上間隔を空ける。
- トークンを変更した場合は Muse 側も差し替えが必要（旧トークンは即時無効）。
- 監査ログは Cloudflare（Worker / Access）と HA 側に残る。
- 直近 24 時間の件数は `./scripts/muse-relay-stats.sh` で確認できる（`24h total=… 2xx=… 4xx=… 5xx=…`）。

## 関連

- [Home Assistant API トークン（muse 用）](homeassistant-api.md)
- [Cloudflare API 操作](cloudflare-api.md)
