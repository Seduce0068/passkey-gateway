---
type: Incident
title: app.serpent.pp.ua のリダイレクトループと PWA 403 — 2026-12-03
description: DSH のトークン 303 再注入、SameSite=Strict 未変換、Sec-Fetch-Site 未正規化で Web/PWA が循環・403 になった記録。
tags: [incident, caddy, cookie, pwa, redirect]
generated: 2026-12-03T01:30:00+09:00
---

## 症状

- ブラウザで `https://app.serpent.pp.ua/` が `ERR_TOO_MANY_REDIRECTS`（Cookie 削除・プライベートでも再現）。
- 修正後、PWA では `Forbidden`、次に DSH の「Connect to this Host」画面。

## 原因（実測で確定）

1. **DSH はクエリに `token` がある限り、Cookie が有効でも 303 を返す**
   （`curl 'http://127.0.0.1:3081/?token=…'` → 303 `Location: ./`。Cookie 付きでも同じ）
   ゲートが `/` と `/gate-done` の両方でトークンを再注入していたため、
   `/` → 303 → `/gate-done` → 303 → `/` … の無限ループ。

2. **`SameSite=Strict` を変換していなかった**
   ゲートは `SameSite=Lax` のみ `None; Secure` へ変換。DSH の Cookie は `Strict` のため、
   PWA の cross-site コールド起動では送られず未認証になる。

3. **303 の `copy_response_headers` が `header_down` を迂回していた**
   303 を横取りして `Location: /gate-done` に書き換える際、`Set-Cookie` を生のままコピーして
   いたため 1. の変換が効かず、PWA に Strict のまま保存されていた。
   さらに `/gate-done` 側に `Sec-Fetch-Site: same-origin` の正規化が無く、
   DSH の `isTrustedRequest` が cross-site を **403 Forbidden** で拒否していた。

## 対処

- トークン注入は **`dsh-auth-` Cookie が無い最初の `/` だけ**（`@needs_token`）。
- `/gate-done` ではトークンを再注入しない。
- DSH の 303 は**そのまま通す**（`Location: ./` = `/`。Cookie で 200 になる）。
- `/` と `/gate-done` の両方で `SameSite=Lax|Strict` → `SameSite=None; Secure` に変換。
- `/gate-done` にも `Sec-Fetch-Site: same-origin` を付与。

## 検証

| 試験 | 結果 |
| --- | --- |
| DSH 単体（Cookie なし・token あり） | 303 `Location: ./` + `Set-Cookie … SameSite=Strict` |
| DSH 単体（Cookie あり・token なし） | 200 |
| ゲート再読込（`gate-reload.sh --all`） | entry / gate とも health 200 |
| Web ブラウザ | ログイン成功 |
| PWA（サイトデータ削除後） | 起動・ログイン成功 |

## 再発防止

- DSH の 303 を横取りする場合は `copy_response_headers` を使わない（`header_down` を迂回する）。
- DSH へプロキシする全ルートで `Sec-Fetch-Site: same-origin` を正規化する。
- Cookie の `SameSite` は `Lax` と `Strict` の両方を変換対象にする。

## 関連

- `../trial/caddy/Caddyfile.gate`
- [502 インシデント（Caddy 再作成）](incident-502-caddy-recreate-2026-12-02.md)
