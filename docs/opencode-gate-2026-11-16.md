# opencode Web UI/API 用パスキーゲート追加記録

## 概要

DSH と同じく、opencode Web UI/API へ tailscale 経由で外からアクセスできるようにする。
dif: 8446 を追加し、未認証のまま opencode API(:49374) が tailnet に露出しないよう。

## 接続URL

| 用途 | URL | 認証 |
|---|---|---|
| DSH Web | `https://onoderakeita-systemproductname.tailb706b0.ts.net/` | パスキーゲート |
| agentrouter | `https://onoderakeita-systemproductname.tailb706b0.ts.net:8445/` | パスキーゲート |
| **opencode Web/UI/API** | `https://onoderakeita-systemproductname.tailb706b0.ts.net:8446/` | パスキーゲート（2026-11-16 新設） |

- ゲートを通過した後、内部では Caddy が opencode API 用の HTTP Basic 認証トークンを注入する。
- ブラウザは/oauth2 フローを介してパスキー認証を行い、opencode SPA を読み込む。

## 変更ファイル

- `trial/compose.trial.yaml`
  - `oauth2-proxy-opencode` サービス（`:14183`）を追加。
  - `caddy` サービスに `env_file` として `caddy/caddy.env` を追加。
- `trial/compose.trial.override.yaml`
  - `oauth2-proxy-opencode` をホストネットワークで `unless-stopped` 起動。
- `trial/caddy/Caddyfile.staging`
  - `:18891` ブロック（opencode ゲート）を追加。
  - forward_auth → oauth2-proxy-opencode → 認証後に `127.0.0.1:49374` へ転送。
  - Authorization: Basic を `{$OPENCODE_AUTH}` 経由で注入。
- `trial/caddy/caddy.env.in`（テンプレート、コミット対象）
  - `OPENCODE_AUTH` 用のプレースホルダー。.gitignore で `caddy.env` （実値）を除外。
- `scripts/start-gate-stack.sh`
  - `gen_opencode_auth()` で `~/.local/state/opencode/service.json` から `caddy.env` を生成。
  - 末尾で `tailscale serve --bg --https=8446 http://127.0.0.1:18891` を登録。
- `scripts/watchdog.sh`
  - 健康判定に `:14183`/`:18891` を追加。
  - `restore_serve()` に 8446 を追加。

## セキュリティ設計

- opencode 待受 `:49374` は引き続き `127.0.0.1` のみ。
- tailnet からの `:49374` 直結は `block-tailnet-opencode.service` で INPUT 先頭に DROP されている。
- 外部入り口は Tailscale Serve TLS 終端 → Caddy 入口 → OAuth2 Proxy/Pocket ID パスキー認証のみ。
- 各Cookieは `dsh-passkey-opencode` に分離（他ゲートとの混同防止）。
- `caddy.env` は 0600 / 1000:1000、`.gitignore` および backup-offsite の `*.env*` 除外対象。
- `start-gate-stack.sh` は root の system unit で動作、生成後に所有者を UID 1000 に変更し caddy コンテナが読めるようにする。

## 未検証事項

- ブラウザでの実際のパスキー認証後、opencode SPA が正しくロードし `/api` 呼び出しが 200 を返すこと。
  - 確認手順:
    1. ブラウザで `https://onoderakeita-systemproductname.tailb706b0.ts.net:8446/` を開く。
    2. Pocket ID のパスキー認証を完了する。
    3. opencode セッション選択画面または新規会話画面が開くことを確認する。
- CORS/同一オリジン: Tailscale Serve と Caddy が同一 host:8446 を保つため、Origin は一致する想定。

## 検証済み

- `tailscale serve status` に 8446 → `http://127.0.0.1:18891` が登録されている。
- 未認証で `https://H:8446/` にアクセスすると `302` → `/oauth2/sign_in` を返す。
- 異なる Host では `400` を返す。
- opencode `service.json` の `password` に応じた `Basic` トークンを Caddy が注入でき、`/api/plugin` が `200` になることをローカル実証済み。
- `caddy validate` / `docker compose config` ともにパス。
