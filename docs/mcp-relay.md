---
type: Reference
title: Gemini アプリ用 MCP 中継（mcp-relay）
description: Gemini アプリから Home Assistant の MCP を OAuth 経由で使うための中継 Worker の構成・許可ツール・検証結果。
tags: [mcp, gemini, homeassistant, oauth, cloudflare]
generated: 2026-12-03T20:40:00+09:00
---

## 目的

Gemini アプリはカスタム MCP を **OAuth のみ**で受け付ける。HA の MCP は **Bearer 固定**のため、
間に Worker を置いて認証方式を変換する。

```text
Gemini アプリ
 └ OAuth 2.1（DCR + PKCE + 承認コード）
   → https://mcp.serpent.pp.ua/mcp
       ├ OAuth: /register, /authorize, /token
       ├ HA の Bearer を注入
       ├ tools/list・tools/call を許可リストで制限
       └ レート制限（per-IP 120 req/10s）
     → https://ha-api.serpent.pp.ua/api/mcp
       → http://127.0.0.1:8123/api/mcp
```

## HA 側

- 統合 `mcp_server` を有効化（`all_llm_apis: true`, `require_admin: true`, `read_only: true`）
- StreamableHTTP エンドポイント: **`/api/mcp`**
- **注意**: `read_only: true` でも書き込みツールは消えない（実測）。
  防御は Worker の許可リストで行う。

## Worker 側

| ルート | 役割 |
| --- | --- |
| `/.well-known/oauth-authorization-server` | OAuth メタデータ |
| `/.well-known/oauth-protected-resource` | リソースメタデータ |
| `POST /register` | Dynamic Client Registration |
| `GET/POST /authorize` | 承認コード入力 → 認可コード発行 |
| `POST /token` | 認可コード / リフレッシュトークン交換（PKCE S256） |
| `POST /mcp` | MCP 中継（Bearer 必須） |

- 認可コード・トークンは **HMAC 署名のステートレス方式**（KV 不要）。
- アクセストークン TTL 1 時間、リフレッシュ 30 日。
- 承認コードは Worker の秘密（`APPROVAL_CODE`）。

## 許可ツール

読み取り（24）:

```text
homeassistant__GetLiveContext, llm__GetDateTime, todo__get_items,
automation__list_automations, automation__get_config,
blueprint__list_blueprints, blueprint__get_blueprint,
config__search_integrations, config__get_core_config, config__get_entity_settings,
history__get_history, history__search_statistics,
homeassistant__render_template, homeassistant__search_actions,
repairs__get_issues, scene__list_scenes, scene__get_config,
script__list_scripts, script__get_config, search__search,
system_health__get_system_info, system_log__get_entries,
trace__list_traces, trace__get_trace
```

書き込み（明示許可の 5 件）:

```text
intent__HassTurnOn, intent__HassTurnOff,
light__HassLightSet, climate__HassClimateSetTemperature, fan__HassFanSetSpeed
```

除外している例: `config__update_core_config`、`config__remove_entity`、`homeassistant__call_action`、
`todo__HassListAddItem`、`repairs__start_fix_flow`。

## 秘密の場所

| 項目 | 場所 |
| --- | --- |
| HA 長期トークン | `~/.config/homeassistant/muse-token`（0600） |
| Access サービス トークン | `~/.config/homeassistant/muse-access.env`（0600） |
| 承認コード / HMAC 鍵 | `~/.config/cloudflare/mcp-relay.env`（0600） |

値は画面・ログに出さない。

## デプロイ

```bash
./scripts/deploy-mcp-relay.sh
```

- 秘密は `secret_text` として Worker に保持。
- カスタムドメイン `mcp.serpent.pp.ua` を `workers/domains` で割り当て。
- Durable Object の migration は初回のみ（再送すると 10079）。

## 検証（実測 2026-12-03）

| 項目 | 結果 |
| --- | --- |
| OAuth register → authorize → token | 成功 |
| `tools/list` | **29 件**（読み取り 24 ＋ 書き込み 5） |
| `intent__HassTurnOn`（存在しない entity） | フィルタ通過（HA が「該当なし」を返す） |
| `config__update_core_config` | **拒否**（`tool not allowed`） |
| `homeassistant__GetLiveContext` | 成功 |
| トークンなし `/mcp` | 401 + `WWW-Authenticate` |

## 変更方法

1. `workers/mcp-relay/worker.js` の `ALLOWED_TOOLS` を編集
2. `./scripts/deploy-mcp-relay.sh`
3. `tools/list` と拒否動作を再確認

## 注意

- 公開エンドポイントのため、承認コードは定期的に更新する（`mcp-relay.env` を書き換えて再デプロイ）。
- `Python-urllib` の User-Agent は Cloudflare WAF が 1010 で拒否する。検証時は `curl` か独自 UA を使う。
- Gemini 側の書き込みは手動確認だが、Worker 側でも許可リストで二重に制限している。

## GitHub（ネイティブ連携）

Gemini アプリの「連携サービス」に **GitHub が標準で用意**されている（リポジトリをインポートして質問できる）。
専用の中継は不要なため、`gh-mcp` Worker とカスタムドメインは削除した。

## jarvis 中継（jarvis-gw）

```text
Gemini アプリ → https://jarvis-gw.serpent.pp.ua/mcp（OAuth）
  → Worker（Access ヘッダ付与）
  → https://jarvis-mcp.serpent.pp.ua/mcp（Cloudflare Access: サービス トークン）
  → http://127.0.0.1:8082/mcp（jarvis-mcp-gw）
```

- 許可（5）: `filesystem.list`、`filesystem.read`、`git.diff`、`git.status`、`homeassistant.get_state`
- 拒否: `shell.execute`、`filesystem.write`、`git.commit`、`github.create_pr`、`web.*`
- `filesystem.*` のパスは jarvis の基準ディレクトリ（`/opt/jarvis/repo`）からの相対パス。
- Access: アプリ `jarvis-mcp`、サービス トークン `jarvis-mcp-relay`（`~/.config/cloudflare/jarvis-mcp-access.env`）
- 秘密: `~/.config/cloudflare/jarvis-gw.env`（承認コード・HMAC 鍵）

## Tavily

中継不要。Gemini アプリから直接接続できる。

- `https://mcp.tavily.com/mcp/`（OAuth または keyless）
- API キーを使う場合は `https://mcp.tavily.com/mcp/?tavilyApiKey=<key>`

## memory（共有メモリ）

標準 memory MCP（9 ツール）を Durable Object で提供する。

| 用途 | URL | 認証 |
| --- | --- | --- |
| Gemini アプリ | `https://memory-gw.serpent.pp.ua/mcp` | OAuth（承認コード） |
| opencode / Antigravity / DSH | `https://memory-mcp.serpent.pp.ua/mcp` | `Authorization: Bearer <MEMORY_TOKEN>` |

- ツール: `create_entities` / `create_relations` / `add_observations` / `delete_*` / `read_graph` / `search_nodes` /
  `open_nodes`
- 保存先: 単一の Durable Object（`graph`）。全ハーネスで同じ記憶を共有する。
- レート制限: per-IP **120 リクエスト / 10 秒**（超過時 429）。実測で 200 並列 → 120 成功 / 80 拒否。
- 秘密: `~/.config/cloudflare/memory-mcp.env`（`MEMORY_TOKEN`）、`~/.config/cloudflare/memory-gw.env`（承認コード・HMAC 鍵）

### OAuth 再実測（2026-12-05）

サーバ側の流れを `curl` で確認した。承認コードは入力せず、秘密は記録していない。

- `GET /.well-known/oauth-protected-resource`: 200。resource と
  authorization_servers を返す。
- `GET /.well-known/oauth-authorization-server`: 200。
  `/authorize`・`/token`・`/register`、S256。
- `POST /mcp`（トークンなし）: 401 +
  `WWW-Authenticate: Bearer resource_metadata=...`。
- `POST /register`（DCR）: 201。`client_id` を発行（public client）。
- `GET /authorize`（正しい client と PKCE）: 200。承認コード入力画面。
- `POST /token`（偽 code）: 400 `invalid_grant`。

- 承認コード入力より先には進めない。Gemini 側の再認証はアプリで行う。
- `Python-urllib` の既定 UA は WAF が 1010 で拒否する。検証は `curl` か独自 UA を使う。

直接接続の設定例（Antigravity）:

```json
"memory": {
  "serverUrl": "https://memory-mcp.serpent.pp.ua/mcp",
  "headers": { "Authorization": "Bearer <MEMORY_TOKEN>" }
}
```

## 関連

- [Home Assistant API トークン（muse 用）](homeassistant-api.md)
- [Cloudflare API 操作](cloudflare-api.md)
