---
type: Incident
title: "DSH トークン自動付与のリダイレクトループと PWA の 403"
description: ":8445 のリダイレクトループと PWA 起動時の 403 の原因・修正・検証"
tags:
  - dsh
  - passkey
  - caddy
  - pwa
  - incident
generated:
  at: 2026-11-29T01:55:00+09:00
verified:
  - at: 2026-11-29T02:55:00+09:00
    status: verified
status: stable
---

## 事象

2026-11-29 01:40 に `Caddyfile.staging` へ `@native_passkey` を追加した直後、
`<host>.<tailnet>:8445` で `ERR_TOO_MANY_REDIRECTS` が発生した。
修正の過程で「空のページ」「PWA 起動時に `forbidden` のみ表示」も発生し、
最終的に解消した。

## 根本原因

2 つの独立した DSH 側仕様が原因だった。

### 1. トークン クエリが残ると Cookie が有効でも 303

DSH の `authorizeIndex`
（`dsh-host-authentication-token/lib/index.js:244-283`）は、
クエリに `token` が 1 つでも残っていると、Cookie が有効な場合でも
`303` + `Location: ./` を返す。トークンが無い場合のみ
`isAuthenticated()` が真なら index HTML を返す。

```js
const tokens = url.searchParams.getAll(TOKEN_QUERY);
if (tokens.length > 0) {
    // 有効トークン → 303 + Set-Cookie
    // 有効 Cookie でも → 303 (Location: ./)
}
if (this.isAuthenticated(req, secure)) return true; // 200 + HTML
```

Caddy が `/` のたび `rewrite ?token=...` を実行していたため、
303 → `./` → 再注入 → 303 の無限ループになった。

### 2. cross-site リクエストを DSH が 403 で拒否

DSH の `isTrustedRequest`
（`dsh-client-connection/lib/index.js:241`）は、
`sec-fetch-site: cross-site` を明示的に拒否する（CSRF 対策）。
PWA をホーム画面アイコンから起動すると cross-site ナビゲーションに
なるため 403（size=9 の `forbidden`）が返った。
ブラウザ内のリロードは `same-origin` なので 200 になっており、
ログで 200 と 403 が混在していた。

## 試行して却下した案

- **DSH Cookie の有無で注入をスキップ**: Firefox が `/` ナビゲーションで
  Cookie を送らず 303 が 124 回継続。マーカーで未送信を確認。
- **`respond 200` で 303 を吸収**: ループは止まるが HTML を捨てて
  空ボディ（size=0）になり「何も表示されない」状態になった。
- **`SameSite=None; Secure` だけ**: DSH Cookie を書き換えても 303 が
  63 回継続。原因は Cookie 送信ではなかった（①が未解決のため）。
- **`handle_response` 内で `status`**: Caddy 2.11.9 では
  `unrecognized directive`。`respond` を使う必要がある。
- **`header Location` のみ**: 303 が 200 に化け Set-Cookie を失った。
  `copy_response_headers` と `respond 303` の両方が必要。
- **URL クエリ `?token_done=1` をマーカーにする**: 2 回目以降は
  200 になったが、PWA の `start_url` にクエリが保存され起動が失敗した。
- **Caddy 発行 Cookie `dsh_gate_done` をマーカーにする**: Caddy の
  `header Cookie ~dsh_gate_done` マッチャーが期待通り動かず、
  トークンが再注入された。
- **同じ `route` 内で 2 つの rewrite に matcher を付ける**: adapt 後
  両方の `match` が空になり分岐できなかった。`handle` を分離して解決。

## 最終修正

`Caddyfile.staging` の `:18889` に以下を適用した。

```caddyfile
@gate_done_exact path /gate-done
handle @gate_done_exact {
    route {
        # forward_auth (未認証は /gate-done を rd にして sign_in)
        rewrite /
        reverse_proxy {$DSH_AGENT_UPSTREAM} {
            header_up Host <host>:8445
            header_up X-Forwarded-Proto https
            header_up Sec-Fetch-Site same-origin
        }
    }
}

@native_passkey path /
handle @native_passkey {
    route {
        # forward_auth
        rewrite ?token={file./etc/caddy/dsh-token.txt}
        reverse_proxy {$DSH_AGENT_UPSTREAM} {
            header_up Host <host>:8445
            header_up X-Forwarded-Proto https
            header_down Set-Cookie "SameSite=Lax" "SameSite=None; Secure"
            header_up Sec-Fetch-Site same-origin
            @dsh_token_consumed status 303
            handle_response @dsh_token_consumed {
                copy_response_headers {
                    include Set-Cookie
                }
                header Location "/gate-done"
                respond 303
            }
        }
    }
}
```

- トークン注入は最初の `/` だけ。303 の `Set-Cookie` は
  `copy_response_headers` で保持し `Location` を `/gate-done` に差し替え。
- `/gate-done` は独立 `handle` で `rewrite /` して DSH に渡し、
  トークン無し・Cookie 有効で 200 (HTML) を返す。
- `:18889` の全 `reverse_proxy`（`@publicPwa` `/gate-done`
  `@native_passkey` 通常 `handle`）で `Sec-Fetch-Site` を
  `same-origin` に正規化。PWA 起動の cross-site 403 を回避する。
- oauth2-proxy agent の Cookie を `--cookie-samesite=none` に変更。

## 検証

- `caddy validate`: `Valid configuration`。
- loopback 一時ルートで `curl -L -c jar -b jar` →
  `final_http=200 size=99628 redirects=1`。
- 本番ログ: `/` が 303 → `/gate-done` が 200 / 25,839 バイトに収束。
- PWA（Android Edge）からの最終レポート:
  `タイトル=DeepSeek Harness`、`domNodeCount=1847`、
  `consoleErrors=0`、`jsErrors=0`。
  ユーザーは「はいれた」と確認した。

## 補足

- 修正前に複数の `Caddyfile.staging.bak-*` を保存している
  （`bak-redirect-loop-*` / `bak-before-303absorb-*` /
  `bak-before-marker-query-*` / `bak-before-secfetch-*` など）。
- 障害追跡のため `:18889` のアクセスログと oauth2-proxy agent の
  `--auth-logging=true` / `--request-logging=true` を有効化したままに
  している。Caddy は `Cookie` / `Set-Cookie` の値を `REDACTED` する。
- AGENTS.md の「DSH 起動トークンはゲートが自動付与」節の直後に
  最終修正の注意点を追記した。
