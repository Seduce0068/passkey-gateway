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
```

## ポート・ファイル・サービス配置

| 項目 | 場所 / 値 |
| --- | --- |
| MCP サーバ実装 | `~/document/deepseek-harness/default-workspace/pc-bridge-mcp` |
| systemd ユニット | `~/.config/systemd/user/pc-bridge-mcp.service` (`127.0.0.1:8088`) |
| デプロイ script | `scripts/deploy-pc-bridge-gw.sh` |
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

## 外出先からのスマホ連携強化（任意 1 ステップ）

1. Android 端末の **Home Assistant Companion App** で接続先サーバに `https://ha.serpent.pp.ua` を登録します。
2. 登録完了後、`phone.status` と `phone.notify` が自動的に `notify.mobile_app_*` と HA センサーを検出し、
   自宅 LAN 外（モバイル回線）でも通知と状態確認が動作します。
