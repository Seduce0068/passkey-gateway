---
type: Reference
title: "pc-bridge-mcp（Gemini Task / Muse 向け PC・スマホ連携 MCP）"
description: "Gemini アプリと Muse からローカル PC と Android スマホへ段階的にアクセスするための Streamable HTTP MCP サーバと OAuth 2.1 公開経路。"
tags:
  - mcp
  - gemini
  - muse
  - android
  - cloudflare
  - rust
generated:
  by: antigravity
  at: "2026-12-06T21:07:30+09:00"
verified:
  at: "2026-12-06T21:07:30+09:00"
---

## 全体構成

Gemini アプリ（Task / Chat）と Meta Muse（Custom Connector）の両方から、
ローカル Kubuntu PC と Android 端末へ安全にアクセスする共通 MCP 経路です。

```text
Gemini アプリ / Muse (OAuth 2.1 DCR + PKCE + 承認コード)
  └→ https://pc-gw.serpent.pp.ua/mcp (Worker: pc-bridge-gw)
       ├ ALLOWED_TOOLS 10 件フィルタ + per-IP レート制限 (120 req/10s)
       └ Access Service Token + X-Bridge-Token 付与
         └→ https://pc-bridge.serpent.pp.ua/mcp (Cloudflare Tunnel + Access)
              └→ http://127.0.0.1:8088/mcp (Rust: pc-bridge-mcp)
                   ├ PC: sysinfo / 許可ルート閲覧 / git / dsh_ask / notify
                   └ スマホ: 自宅 LAN はワイヤレス ADB、外出先は HA / ntfy.sh

Gemini Task VM / ローカル CLI (Bearer: CLI_TOKEN)
  └→ https://pc-gw.serpent.pp.ua/cli/{tools|call|<tool_name>}
       └ 同一の ALLOWED_TOOLS 10 件フィルタ・Access + X-Bridge-Token 保護を経由
```

## ポート・ファイル・サービス配置

| 項目 | 場所 / 値 |
| --- | --- |
| MCP サーバ実装 | `~/document/deepseek-harness/default-workspace/pc-bridge-mcp` |
| systemd ユニット | `~/.config/systemd/user/pc-bridge-mcp.service` (`127.0.0.1:8088`) |
| デプロイ script | `scripts/deploy-pc-bridge-gw.sh` |
| CLI ラッパー | `Seduce0068/muse-hub/scripts/pc-cli`（`~/.local/bin/pc-cli`） |
| CLI Bearer 秘密 | `~/.config/cloudflare/pc-bridge-cli.env` (`0600`、`CLI_TOKEN`) |
| ブリッジ秘密鍵 | `~/.config/cloudflare/pc-bridge-token` (`0600`) |
| Access 秘密鍵 | `~/.config/cloudflare/pc-bridge-access.env` (`0600`) |
| OAuth Worker 秘密 | `~/.config/cloudflare/pc-bridge-gw.env` (`0600`) |
| 通知フォールバック | `~/.config/cloudflare/pc-bridge-ntfy.env` (`0600`) |
| 監査ログ | `~/.local/share/pc-bridge-mcp/audit.jsonl` (`0600`、引数名と成否のみ) |

## 許可ツール（Phase 1: 10 ツール）

| ツール | 用途 | 制約・境界 |
| --- | --- | --- |
| `pc.system_status` | PC の稼働・負荷・メモリ・ディスク・主要サービス | 読み取り専用 |
| `pc.list_dir` | 許可ルート配下の一覧（最大 300 件） | 許可ルート外・秘密パス除外 |
| `pc.read_file` | 許可ルート配下の UTF-8 テキスト閲覧（最大 64KB） | `.env` / `secret` / `token` / `.key` 等拒否 |
| `pc.git_status` | リポジトリの `status` と直近 5 コミット | 許可ルート内のみ |
| `pc.git_diff` | 差分表示（`--stat` + 64KB 上限） | 許可ルート内のみ |
| `pc.dsh_ask` | `dsh --profile headless --permission-mode read-only` 委譲 | 読み取り強制・90 秒上限 |
| `pc.notify` | デスクトップ通知（`notify-send`） | title 100 文字 / body 500 文字 |
| `phone.status` | ADB（Android 端末）状態 + HA / Muse Node 状態 | 自宅 LAN は ADB、外出先は HA 併用 |
| `phone.list_files` | `/sdcard/Download` または `/sdcard/Documents` 一覧 | 2 ディレクトリ固定 |
| `phone.notify` | スマホ通知送信 | HA `mobile_app_*` 優先、未登録時は `ntfy.sh` |

### Phase 2 段階開放手順（任意操作 `phone.open_url` 等）

初期状態では `PC_BRIDGE_ALLOW_ACTIONS=false` および Worker の `ALLOWED_TOOLS` の二重制限で無効化しています。
`phone.open_url` を開放する場合は、両方を更新して再起動・再デプロイしてください。

## Gemini アプリ（Web / モバイル・Task / Chat）への接続手順

1. PC のブラウザで <https://gemini.google.com> に個人 Google アカウントでサインインします
   （カスタムアプリ登録は Web 版から行い、登録後はモバイル版でも共有されます）。
2. 設定 → 連携アプリ / Connected Apps → カスタムアプリを追加 を開きます。
3. MCP サーバ URL に `https://pc-gw.serpent.pp.ua/mcp` を入力して「次へ」を押します。
4. OAuth 承認画面が開いたら、`~/.config/cloudflare/pc-bridge-gw.env` 内の `APPROVAL_CODE` を入力して許可します。
5. 接続後、Task モードまたは Chat モードから「PC の状態を見て」「スマホのバッテリーを確認して」等で呼び出せます。

## Muse（Custom Connector）への接続手順

1. Muse アプリまたは Web の Connectors → Custom Connector 追加を開きます。
2. Remote MCP（Streamable HTTP）の URL として `https://pc-gw.serpent.pp.ua/mcp` を指定します。
3. OAuth 承認画面が開いたら、同じく `~/.config/cloudflare/pc-bridge-gw.env` の `APPROVAL_CODE` を入力して認可します。
4. なお、Android 端末の操作・通知は Muse 標準の Android Node（オンライン済み）と併用できます。

## CLI ラッパー (`pc-cli`) と Gemini Task 連携

Gemini アプリのカスタム MCP アプリは仕様上 `@アプリ名` の初回明示呼び出しが必要なため、
Gemini Task VM やローカルスクリプトからは Bearer 認証付き HTTPS CLI エンドポイント（`/cli/*`）および
ゼロ依存ラッパー `pc-cli`（`Seduce0068/muse-hub/scripts/pc-cli`）を利用できます。

- **認証**: `Authorization: Bearer <CLI_TOKEN>`（`~/.config/cloudflare/pc-bridge-cli.env`）。
  未設定時は `/cli/*` 自体が 404 で閉じる fail-closed 設計です。
- **ローテーション**: `pc-bridge-cli.env` の `CLI_TOKEN` を新しいランダム値へ差し替えて
  `./scripts/deploy-pc-bridge-gw.sh` を再実行すれば即時失効・更新できます。
- **使い方**: `pc-cli tools` / `pc-cli status` / `pc-cli phone-status` / `pc-cli ask "<質問>"`。

## Home Assistant Companion App 向け mTLS 専用ホスト（`ha-app.serpent.pp.ua`）

`https://ha.serpent.pp.ua` はブラウザ向けのパスキーゲート（oauth2-proxy）を挟むため、
Android Companion App のログインやバックグラウンド通信とは構造的に非互換（CSRF 403 等）です。
外出先からも Companion App を使う場合は、oauth2-proxy を通さず **Cloudflare mTLS（クライアント証明書）** と
WAF ブロック（`not cf.tls_client_auth.cert_verified`）で保護した `https://ha-app.serpent.pp.ua` を構築します。

1. **構築スクリプト**: `scripts/setup-ha-app-mtls.sh`
   - 前提権限: Cloudflare API トークンに `Zone → SSL and Certificates: Edit`
     （WAF ルール側の mTLS ブロックは `Zone → Zone WAF: Edit` で有効化）が必要です。
   - 証明書発行・Hostname Association・WAF Block 設定がすべて通るまで Tunnel Ingress / DNS は追加しない
     fail-closed 手順です。
2. **Android 端末への証明書導入（構築完了後）**:
   - PC から `.p12`（`~/.config/cloudflare/ha-app-mtls/ha-app-android.p12`）を転送し、
     `~/.config/cloudflare/ha-app-mtls/p12-pass.txt` のパスワードでインポートします。
   - Home Assistant Companion App でサーバ URL に `https://ha-app.serpent.pp.ua` を登録し、
     提示されたクライアント証明書 `HA-App-mTLS` を選択します。
3. **失効**: `cert-id.txt` の ID に対して `DELETE /zones/<zone_id>/client_certificates/<cert_id>` を実行すると
   即座に全アクセスが拒否されます。
