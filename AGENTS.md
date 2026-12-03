# passkey-gateway（DSH 自宅基盤）作業指示

共通規約はグローバル `~/.agents/AGENTS.md` を継承する。このファイルは差分だけを記す。

## 構成の正

| 対象 | 正となる場所 |
| --- | --- |
| パスキーゲート（Caddy） | `login-entry/Caddyfile.login`、`trial/caddy/Caddyfile.gate` |
| Cloudflare（Tunnel / Access / DNS / Worker） | `docs/cloudflare-api.md` |
| Home Assistant の HTTP 設定 | HA の `.storage/http`（2026.12 以降 YAML は無効） |
| muse の接続情報 | `docs/homeassistant-api.md`、`docs/muse-handoff.md` |
| 秘密 | `~/.config/{cloudflare,pocket-id,homeassistant}/` 配下 0600。リポジトリに置かない |

## 検証

- 設定監査: `./scripts/config-audit.sh`（`relay (muse)` と `relay 24h` 行まで確認）
- ゲート変更: `./scripts/gate-reload.sh`（admin socket 経由の無停止リロード）
- 変更後は実リクエストで確認し、結果を `docs/` に「実測」として残す。
- 数値・時刻は Runtime Proof を優先し、推測を実測として書かない。

## ドメイン判断

- 公開ホストのパスキーゲートは外さない。API は別ホスト + Cloudflare Access（Service Auth）。
- クライアントが資格情報を 1 本しか持てない場合は Worker 中継で吸収する
  （`workers/muse-relay`、`/api/` のみ、per-IP 60 req/10s、書き込みは `ALLOW_WRITE`）。
- Free プランの rate limit ルールは 1 本まで（`auth-throttle` が使用中）。
  追加の制限は Cloudflare ではなく Worker 側で実装する。
- 認証層を弱める変更（Access Bypass、ゲート免除）は、利便性を理由に採用しない。

## デプロイ

- MCP 中継は `workers/mcp-gateway` に集約する。`UPSTREAM_URL` / `UPSTREAM_HEADERS` /
  `ALLOWED_TOOLS` を env で切り替え、HA・jarvis・memory で同一コードを使う。
- 中継先は Access サービス トークンか Bearer で守り、公開側は OAuth（承認コード）にする。
- Gemini アプリのカスタム MCP は**日本でも動作する**（ヘルプの米国限定表記は古い）。
  GitHub は標準の連携サービスを使うため、専用中継は作らない。
- Gemini のスキルは **PDF / CSV / PY / TXT / MD** のみ受け付ける。
  `SKILL.md` を含む kebab-case フォルダで、`.pyc` や `Cargo.toml` を混ぜない。
- Worker: `ALLOW_WRITE=true ./scripts/deploy-muse-relay.sh`
  - `migrations` は適用済みのため送らない（再送すると 10079）。
  - Durable Object は `bindings` 内の `durable_object_namespace` で束縛する。
  - モジュール名は multipart の filename と `main_module` を一致させる。
- 秘密のバックアップ: `./scripts/backup-secrets.sh`（GPG、`secrets.tar.gz.gpg`）。

## Termux（Android）

- 手順は `docs/ssh-access.md` に従う（`proot -b` で resolv.conf、`SSL_CERT_FILE`）。
- Go 製 CLI は `/etc/resolv.conf` と CA バンドルを自前で探すため、Android では
  `$PREFIX/etc/resolv.conf` と `$PREFIX/etc/tls/cert.pem` を用意して差し替える。
- 手順を書くときは各ステップに【PC】/【Termux】を付ける。
