# DSH「新しいセッションの作成に失敗しました: gateway/internal: client api: session/create failed: Failed to fetch」調査（2026-11-11）

## 1. 結論

**DSH 本体の障害ではない。** パスキーゲート（oauth2-proxy）のセッションが一時的に無効になった瞬間に、
ブラウザから出た `POST /api/session/create` が DSH ではなく **ログイン画面へ 302 リダイレクト**され、
リダイレクト先が別オリジン（`https://<host>:8443`）のためブラウザの CORS 検査で `fetch` 自体が失敗した。
DSH のクライアント層がそれを `gateway/internal: client api: session/create failed: Failed to fetch` として表示する。

- 失敗した試行は **DSH に到達しておらず、セッションも作られていない**（DSH 側の状態破損なし）。
- その後 21:45:26 にパスキー再認証が成立し、21:45:32 に作成されたセッションが**現在のこの会話**。
- 引き金は `--cookie-refresh=1h` による **oauth2-proxy の同時リフレッシュ（リフレッシュトークン・ローテーション競合）**。
- **2026-11-12 01:22 適用・検証済み**: 推奨A（3ゲートを `--cookie-refresh=0` に変更）を
  `trial/compose.trial.yaml` へ反映し、`/usr/local/sbin/dsh-root-helper restart-stack` で再起動した。
  3ゲートすべて `--cookie-refresh=0` で起動、gate ping 200×3、入口302 を実測（§7）。

## 2. 発生時刻の実測タイムライン（2026-11-11 JST）

| 時刻 | 事象 | 根拠 |
|---|---|---|
| 19:28:40 | スマホ（Edge Android）で最後のパスキー認可 | Pocket ID `audit_logs` CLIENT_AUTHORIZATION |
| 21:40:33–35 | **refresh_token が 17 個同時発行**（15 個が同一秒）→ すべて `active=0` | Pocket ID `oauth2_sessions` |
| 21:40:47–56 | 追加の refresh_token 13 個（リトライ）→ すべて `active=0` | 同上 |
| 21:40:56–21:45:26 | **ゲートセッション無効区間**。この間の API 呼び出しはログインへ 302 | 有効な access_token が存在しない |
| 21:45:26 | スマホ（EdgA）でパスキー再認証（CLIENT_AUTHORIZATION） | `audit_logs` |
| 21:45:32 | **新セッション作成成功**（`session-1be3a18d…` = 今の会話） | セッションログ `createdAt` |
| 21:45:46 | この質問のメッセージ受信 | ランタイム時刻 |

※ 21:40 台の「無効区間」に New Session を押した結果が、今回のエラートースト。

## 3. メカニズム

```text
browser (PWA/Edge)
  │  fetch POST https://<host>:8445/api/session/create   ← DSHのRPC（未認証なら302）
  ▼
Tailscale Serve :8445 → 入口Caddy :14445 → 内部Caddy :18889
  │  forward_auth → oauth2-proxy :14181 /oauth2/auth
  │  ★ cookie 失効中はここで 401 → Caddy が 302 を返す
  ▼
302 /oauth2/sign_in?rd=https://<host>:8445/
  → 302 https://<host>:8443/authorize?...   ← オリジンが違う（:8443）
  ▼
ブラウザ: クロスオリジン応答に CORS ヘッダが無い → fetch は TypeError: Failed to fetch
  ▼
DSH: carrierFailure("session/create", TypeError) → RemoteError("gateway/internal", "client api: session/create failed: Failed to fetch")
  → UI: 「新しいセッションの作成に失敗しました: gateway/internal: …」
```

確認コマンド（読み取りのみ）:

```bash
# 未認証でゲート経由の API POST を再現（302 チェーンになる）
curl -sS -D - -o /dev/null -H 'content-type: application/json' \
  -H 'Origin: https://<host>:8445' -d '{}' https://<host>:8445/api/session/create
# → 302 /oauth2/sign_in?... → 302 https://<host>:8443/authorize?...

# 同条件を直接 DSH に（正規 Cookie 使用時）: HTTP 200 / 15ms で作成成功
# POST http://127.0.0.1:3081/api/session/create
```

## 4. 原因の詳細：1時間ごとの「リフレッシュ競合」

現行設定（`trial/compose.trial.yaml` の 3 ゲート共通）:

```text
--cookie-expire=720h     # 30日
--cookie-refresh=1h      # 1時間でプロバイダ側トークンを更新
--scope=openid email profile offline_access
```

- DSH の Web クライアントは、イベントストリームや一覧取得などで**多数の並列リクエスト**を常時出し、
  スマホ PWA の復帰時にはそれらが一斉に再送される。
- 1時間を超えると、**それら並列リクエストが同時に refresh を実行**する。
- Pocket ID は refresh token をローテーションする（使用ごとに旧トークン無効化）ため、
  同時 refresh は互いに旧トークンを消費し合い、**全滅 → ゲートセッション破棄 → パスキー再認証**になる。
- oauth2-proxy 側に refresh の直列化（single-flight / lock）は無く、既知の制約:
  - [oauth2-proxy #1006: How to handle multiple parallel requests and Refresh Token
    Rotation?](https://github.com/oauth2-proxy/oauth2-proxy/issues/1006)
  - [oauth2-proxy #1384: Use Redis lock when refreshing
    session](https://github.com/oauth2-proxy/oauth2-proxy/issues/1384)
- 実測でも、refresh_token の大量同時発行の直後に CLIENT_AUTHORIZATION（再認証）が続くパターンが繰り返されている
  （11:32 / 13:45 / 14:56 / 16:58 / 18:22 / 18:54 / 19:28 / 21:04 / 21:45 など）。

つまり「1時間ごとにパスキー再入力が起きる」挙動自体が既にこの競合の症状であり、
その再認証の狭間で API を叩くと今回の `Failed to fetch` になる。

## 5. 対策

### A. 推奨（本命・2026-11-12 反映・検証済み）: 3ゲートの `--cookie-refresh` を無効化

`trial/compose.trial.yaml` の 3 箇所（82–83 / 122–123 / 157–158 行目）から
`- --cookie-refresh=1h` を削除（既定値 0 = プロアクティブ更新なし）。

- 30日 Cookie（`--cookie-expire=720h`）と Cookie 署名検証で従来どおり認証は継続。
- 並列 refresh が消えるため、**ゲートセッション破棄 → パスキー再入力の連鎖も消える**。
- トレードオフ: OIDC トークンの定期更新が止まるため、Pocket ID 側でユーザー無効化しても
  既存ブラウザは Cookie 期限（最大30日）まで有効。気になる場合は `--cookie-expire` を 168h（7日）等に短縮。
- 適用（root 必要）:

```bash
# 設定編集後
sudo systemctl restart dsh-passkey-stack.service   # start-gate-stack.sh → compose up -d で再作成
# 確認
docker ps --format '{{.Names}} {{.Status}}' | grep -E 'oauth2|caddy|pocket'
curl -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:14181/ping
```

### B. 併用（診断性の改善）: `/api/*` は 302 ではなく 401 を返す

内部 Caddy（`trial/caddy/Caddyfile.staging` :18889 / :18890 と :18888）の
`forward_auth` の `handle_response @unauthorized` 内で、`/api/*` だけ `respond 401` にする。

- DSH 側のエラーが「Failed to fetch」ではなく「HTTP 401」になり、原因が即座に分かる。
- ただし根本治療ではない（再認証は必要）。Caddy 設定は `caddy validate` で事前検証すること。

### C. 応急処置

発生したら**ページをトップレベルで再読み込み → パスキー → 再試行**。
SPA のままでは全 fetch が 302 されるため自動復帰しない。
今回も 21:45:26 の再認証後に 21:45:32 の作成が成功している。

### D. 参考（今回の主因ではない）

`register/pocket-id.env` の `SESSION_DURATION=43200` は **12時間**（30日ではない。30日 = 2592000）。
Pocket ID 側の再認証頻度に関わるが、今回のリフレッシュ競合の主因ではない。

## 6. 再発監視（任意）

- Pocket ID DB の `oauth2_sessions` で「同一秒に複数の refresh_token 発行」を監視すると、
  セッション破棄の予兆を検知できる。
- `audit_logs` の `CLIENT_AUTHORIZATION` 頻度が高い（1日数回以上）なら、本競合が継続している。

## 付録: 本調査で実行した主な確認（秘密は非表示）

- `journalctl --since … _SYSTEMD_USER_UNIT=dsh-web-agentrouter.service`: 起動・モデル一覧のみ。DSH 側エラーなし。
- `curl http://127.0.0.1:3081/api/session/create`（正規 Cookie）: HTTP 200・約15ms。
- ゲート未認証時の `POST /api/session/create`: 302 → `:8443/authorize`（クロスオリジン）を確認。
- Pocket ID DB（読み取り専用コピー）: refresh_token 同時発行と再認証時刻を集計（値・秘密は不使用）。

## 7. 反映ログ（2026-11-12 01:22 JST）

```text
# 反映（sudo はNOPASSWD許可済みの固定helper経由）
sudo -n /usr/local/sbin/dsh-root-helper restart-stack
→ OK / systemd: dsh-passkey-stack.service active

# 実測: oauth2-proxy 3台の起動フラグ（/proc/<pid>/cmdline）
pid 157544: --http-address=127.0.0.1:14180 --cookie-name=dsh-passkey-staging --cookie-refresh=0
pid 157551: --http-address=127.0.0.1:14182 --cookie-name=dsh-passkey-web     --cookie-refresh=0
pid 157559: --http-address=127.0.0.1:14181 --cookie-name=dsh-passkey-agent   --cookie-refresh=0

# 実測: ゲート/入口
:14180 200 / :14181 200 / :14182 200
agent gate :18889/   302 → /oauth2/sign_in?rd=…:8445/
web   gate :18890/   302 → /oauth2/sign_in?rd=…/
login entry :14443/  200（Pocket ID）
DSH web :3080 401 / agentrouter :3081 401（正常稼働・認証要求どおり）

# 実測: 再作成されたコンテナ
dsh-passkey-trial-oauth2-proxy-1 / -agent-1 / -web-1  … Recreated → Started
dsh-passkey-trial-caddy-1 … Running（無変更）
```

既存ブラウザのゲートCookieは署名鍵（envファイル）を変えていないため有効なまま。
次回の1時間リフレッシュは発生せず、Cookie期限（30日）まで再認証なしで利用できる。
