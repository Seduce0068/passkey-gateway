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

## 外部（muse クラウド）からの接続

muse はクラウドのため、公開ゲート（パスキー）ではなく **API 専用ホスト + Cloudflare Access** を使う。
さらに muse は「1 リクエストにつき資格情報を 1 つだけ」という制約を持つため、
Access と HA の 2 系統を muse に直接持たせられない。そこで **Cloudflare Worker の中継**を挟む。

```text
muse
 └ Authorization: Bearer <RELAY_TOKEN>
   → https://muse-relay.serpent.pp.ua/api/*
     → Worker が Access ヘッダと HA トークンを注入
       → https://ha-api.serpent.pp.ua/api/*
         → Tunnel → http://127.0.0.1:8123
```

| 層 | 設定 |
| --- | --- |
| muse が持つ秘密 | `RELAY_TOKEN` 1 本だけ（`~/.config/homeassistant/muse-relay.env`、0600） |
| 中継 | Worker `muse-relay`（`workers/muse-relay`）。`/api/` 以外は 404 |
| 中継先 | `ha-api.serpent.pp.ua`（Tunnel ingress → `http://127.0.0.1:8123`） |
| エッジ認証 | Cloudflare Access（self-hosted、**Service Auth のみ**） |
| HA 認証 | `Authorization: Bearer <HA トークン>` |
| 許可メソッド | `GET` / `HEAD` / `POST` / `PUT` / `PATCH` / `DELETE`（Worker の `ALLOW_WRITE=true` で有効化済み） |

- Access app: `411a24c6-7851-4fc6-a910-2235c48d087a`（policy `d8e75138-e76c-4fc1-af13-af8864619c7a`）
- サービス トークン: `8f85670e-b492-4549-b369-ff280a99312c`（値は `~/.config/homeassistant/` 配下の 0600 ファイル）
- `ha.serpent.pp.ua` は従来どおり人向け（パスキーゲート）。API は `ha-api` のみ。
- Worker の秘密（`RELAY_TOKEN` / `ACCESS_CLIENT_ID` / `ACCESS_CLIENT_SECRET` / `HA_TOKEN`）は
  `secret_text` として保持し、リポジトリにも画面にも出さない。

muse の設定値は 2 つだけ:

```text
Base URL: https://muse-relay.serpent.pp.ua
Authorization: Bearer <RELAY_TOKEN>
```

### 実測（2026-12-03）

| リクエスト | 結果 |
| --- | --- |
| リレートークンなし `/api/` | **401** |
| 不正なリレートークン `/api/` | **401** |
| 正しいリレートークン `/api/` | **200** |
| 同 `/api/config` | `2026.12.0 RUNNING` |
| 同 `/api/states` | 57 entities |
| 同 `/api/` 以外のパス | **404** |
| 同 `POST /api/template`（`{{ 1+1 }}`） | **200** / `2`（書き込み経路が通る） |
| 同 `POST /api/template`（トークンなし） | **401** |

`ha-api` 単体の挙動（Access ヘッダなし 403 / Access のみ 401 / 両方 200）は維持している。

Worker のログは `observability` を有効化済み（Cloudflare → Workers & Pages → `muse-relay` → Logs）。
リクエストの時刻・パス・ステータスはここで追跡でき、秘密値は出力されない。

### レート制限

Free プランの rate limit ルールは 1 本まで（既存の `auth-throttle` が使用中）のため、
Worker 内の Durable Object で **IP ごとに 60 リクエスト / 10 秒**を適用する。

- 超過時は `429` + `Retry-After`。
- カウンタは DO の storage（SQLite）に保持し、DO 側の障害時は fail-open（本経路を止めない）。
- DO の利用には `workers.dev` サブドメインが必要（`dsh-serpent` を作成済み。公開ルートは無い）。
- 実測: 並列 100 リクエスト → `60 × 200` / `40 × 429`、11 秒後に `200` へ復帰。

Muse からの実利用（2026-12-03 18:30 JST）: HA 側の `Muse` トークン `last_used_at` が更新され、
Muse → relay → HA の経路で操作が成立したことを確認。

### 書き込み（有効化済み）

- Worker の `ALLOW_WRITE=true` により、`POST` / `PUT` / `PATCH` / `DELETE` も通る。
- これにより muse は `POST /api/services/<domain>/<service>` で家電操作（`light/turn_on` 等）ができる。
- 実測: `POST /api/template` に `{{ 1+1 }}` → `2`（テンプレートが実行される＝HA が処理している）。
- 読み取り専用に戻す場合は `ALLOW_WRITE` を外すか `false` にして再デプロイする:
  `./scripts/deploy-muse-relay.sh`（既定 `false`）。

### 失効

| 対象 | 手順 |
| --- | --- |
| muse のリレートークン | `openssl rand -hex 32` で再生成し、`muse-relay.env` と Worker の `RELAY_TOKEN` を更新 |
| Worker 全体 | Cloudflare → Workers & Pages → `muse-relay` を削除（カスタムドメインも消える） |
| Access を止める | Zero Trust → Access → Applications で `ha-api` を削除（またはポリシー無効化） |
| サービス トークン | Zero Trust → Service Credentials → `muse-ha` を削除 |
| HA トークン | プロフィール → セキュリティ → `muse` を削除 |

Worker の再デプロイは `scripts/deploy-muse-relay.sh`（`--token` 等の値はファイルから読む）。
`dsh-cli` トークンには Account の **Workers Scripts: Edit** が必要（Routes は不要）。

## ローテーション・失効

- HA → プロフィール → セキュリティ → 長期アクセストークン → `muse` を削除（即時失効）。
- 新規発行後は同じパスへ上書き（0600）。
- トークンを git・チャット・バックアップの平文に置かない（`backup-secrets.sh` の対象外）。

## 注意

- このトークンは**管理者ユーザーの全権限**。muse の侵害＝HA の設定変更が可能。
  必要なら非管理者ユーザーを作り、そのユーザーで再発行して権限を下げる。
- `RELAY_TOKEN` は書き込みも含む HA の全操作権限を持つ（`ALLOW_WRITE=true` のため）。
  漏えい時は `muse-relay.env` と Worker の `RELAY_TOKEN` を同時に更新する。
- HA は LAN 内 `:8123` で待受。UFW の `tailscale0` 向け許可は退役後も残っているため、
  整理する場合は別途対応する。

## 関連

- [Home Assistant HTTP 設定](homeassistant-http-proxy.md)
- [設定監査](config-audit.md)
