---
type: Note
title: Home Assistant 2026.12 の HTTP 設定（プロキシ）と 400 の原因
description: パスキーゲート経由で HA が 400 を返した原因と、.storage/http への設定方法を記録。
tags: [homeassistant, reverse-proxy, x-forwarded-for, troubleshooting]
generated: 2026-12-03T15:35:00+09:00
---

## 症状

`https://ha.serpent.pp.ua/` でパスキー後に **400: Bad Request**。
レスポンスの `Server` は `Python/3.14 aiohttp/...`（HA 自身）。本文は 16 バイトの `400: Bad Request`。

HA のログ:

```text
ERROR (MainThread) [homeassistant.components.http.forwarded]
A request from a reverse proxy was received from 127.0.0.1, but your HTTP integration is not set-up for reverse proxies
```

## 原因

HA 2026.12 では HTTP 設定が **`.storage/http` のストア**へ移行され、
`configuration.yaml` の `http:` は**初回だけ**マイグレーションされ、以降は無視される
（YAML が残っていると repair issue が出る）。

この環境では 2026-11-01 にストアが作られており `yaml_migration_done=true`。
後から YAML に追加した `use_x_forwarded_for: true` / `trusted_proxies` は反映されず、
X-Forwarded-For 付きのリクエストが 400 になっていた。

## 対処（2026-12-03 実施）

HA を停止し、`.storage/http` の `stable` を更新（バックアップは同ディレクトリの `.bak-*`）。

```json
"use_x_forwarded_for": true,
"trusted_proxies": ["127.0.0.1/32"],
"login_attempts_threshold": 5
```

あわせて `configuration.yaml` の `http:` ブロックを削除（無視されるうえ repair issue の原因）。
`ip_ban_enabled` はストア側で true のまま。

## 検証

| リクエスト | 結果 |
| --- | --- |
| `X-Forwarded-For: 203.0.113.9` | 200 |
| `X-Forwarded-For: 240a:...`（IPv6） | 200 |
| XFF なし | 200 |
| 起動後の `not set-up for reverse proxies` | 0 件 |

## 注意

- 今後 HTTP 設定を変えるときは **UI（システム → ネットワーク等）** か `.storage/http` を編集する。
  YAML に書いても無視される。
- ストアには `stable` / `pending` があり、`pending` は試験適用（5 分で自動 revert）。
  手動編集時は `pending` を `null` にし、`stable` のみ更新する。
- HA のバージョンアップで UI の場所が変わる可能性がある。変更前は必ず `.storage/http` を退避する。

## 関連

- `../trial/caddy/Caddyfile.gate`（`ha` の入口は `login-entry/Caddyfile.login` の `:14447`）
- [Pocket ID セキュリティレビュー](pocket-id-security-review-2026-12-03.md)
