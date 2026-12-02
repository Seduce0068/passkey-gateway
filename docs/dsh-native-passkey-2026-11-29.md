---
type: Report
title: "DSH :8445 のネイティブパスキー化（トークン手動入力の廃止）"
description: "パスキー認証後に Caddy が DSH 起動トークンを自動付与し、トークン付き URL を開かずに入れるようにした記録"
tags:
  - dsh
  - passkey
  - caddy
  - authentication
generated:
  by: dsh-agent
  at: "2026-11-29T01:45:00+09:00"
verified:
  - at: "2026-11-29T02:55:00+09:00"
    status: verified
status: stable
---

## 目的

`https://<host>:8445/` はパスキーゲートを通過しても DSH 自身の起動トークンを
要求し、トークン付き URL を手で開く必要があった。パスキーのみで入れる
ようにする。

## 仕組み

DSH の認証は `dsh-host-authentication-token` が担当し、
`GET /?token=...` が署名 Cookie と交換して 303 を返す（30日有効）。
トークンは起動時にランダム生成され Config で固定できない。

変更後:

1. `dsh-token-export.service` が journalctl から起動トークンを抽出し、
   `passkey-gateway/trial/caddy/dsh-token.txt` へ書き出す。
2. `dsh-token-export.timer` が毎分トークンを更新する（DSH 再起動追従）。
3. Caddy が `compose.trial.yaml` / `compose.trial.override.yaml` の両方で
   トークンファイルを `/etc/caddy/dsh-token.txt` にマウント。
4. `:8445` サイトブロックに `@native_passkey path /` を追加。
   パスキー認証後に `rewrite ?token={file./etc/caddy/dsh-token.txt}` で
   トークンを付与してから DSH へ reverse_proxy する。
5. 未認証リダイレクトの `rd` はトークンなし `/` でよい（Caddy が付与するため）。

旧挙動（手動でトークン付き URL を開く）は通常の `handle` ブロックに残した。

## 変更ファイル

- `~/.config/systemd/user/dsh-token-export.service`
- `~/.config/systemd/user/dsh-token-export.timer`
- `passkey-gateway/trial/caddy/Caddyfile.staging`
- `passkey-gateway/trial/compose.trial.yaml`
- `passkey-gateway/trial/compose.trial.override.yaml`
- プロジェクト `AGENTS.md`（トークン取得ルールを更新）

## 検証

| 項目 | 結果 |
| --- | --- |
| `caddy validate --config Caddyfile.staging` | Valid configuration |
| トークンファイル（コンテナ内） | 読み取り可、44 バイト |
| 未認証 `:8445/` | 302 → `/oauth2/sign_in?rd=...:8445/` |
| トークン exchange（DSH 直接） | 303 + Set-Cookie |
| timer | 有効、毎分更新 |
| Caddy 再作成 | 両 compose 指定で成功 |

## 実機検証（2026-11-29 02:55）

- ループバック一時ルートで `curl -L -c jar -b jar` →
  `final_http=200 size=99628 redirects=1`。
- 本番ログ: `/` 303 → `/gate-done` 200 / 25,839 バイトに収束。
- PWA（Android Edge）: `タイトル=DeepSeek Harness`、
  `domNodeCount=1847`、`consoleErrors=0`、`jsErrors=0`。
- ユーザーが「はいれた」と確認。

リダイレクトループと PWA の 403 の根本原因・修正の詳細は
[dsh-token-redirect-loop-2026-11-29.md](dsh-token-redirect-loop-2026-11-29.md) 参照。

## 注意

- DSH 起動直後は timer がトークンを更新するまで最大 1 分待つ。
- トークンはチャット・ログへ出力しない（検索結果もマスクして表示）。
- Caddy 設定変更は `admin off` のため `caddy reload` 不可。
  compose 再作成（両ファイル指定）で反映する。
