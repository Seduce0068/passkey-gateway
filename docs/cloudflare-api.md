---
type: Reference
title: Cloudflare API トークンの作成と保管
description: Tunnel ingress と DNS を CLI から操作するための最小権限トークンの作り方・置き場所・使い方。
tags: [cloudflare, api-token, tunnel, dns, security]
generated: 2026-12-03T14:10:00+09:00
---

## 目的

Cloudflare Tunnel の ingress と DNS を、ダッシュボードを開かずに確認・追加できるようにする。
Tunnel は**リモート管理**（`~/.cloudflared/config.yml` は token のみ）なので、
ingress の変更は API かダッシュボードのどちらかで行う。

## トークンの作成（ダッシュボード）

Cloudflare → My Profile → API Tokens → **Create Custom Token**

| 種類 | 権限 | 対象 |
| --- | --- | --- |
| Zone | DNS → **Edit** | Zone: `serpent.pp.ua` |
| Zone | Zone → **Read** | Zone: `serpent.pp.ua` |
| Account | Cloudflare Tunnel → **Edit** | 自分のアカウント |

- それ以外の権限は付けない（最小権限）。
- 有効期限（TTL）を設定できるなら 90 日程度にし、更新日を TODO に残す。

## 保管

トークンは**チャットや git に貼らない**。次のようにファイルへ直接書く。

```bash
install -d -m 700 ~/.config/cloudflare
read -rsp 'Cloudflare API token: ' T && printf '%s' "$T" > ~/.config/cloudflare/api-token
unset T
chmod 600 ~/.config/cloudflare/api-token
```

- 読み取り先は `~/.config/cloudflare/api-token`（0600）。
- 環境変数 `CLOUDFLARE_API_TOKEN` があればそちらを優先。
- 別パスは `CLOUDFLARE_TOKEN_FILE` で指定。

## 使い方（`scripts/cf-api.sh`）

```bash
scripts/cf-api.sh verify                 # トークンの有効性
scripts/cf-api.sh zone                   # zone id
scripts/cf-api.sh tunnels                # tunnel id / name / status
scripts/cf-api.sh ingress <tunnel-id>    # 現在の ingress 一覧
scripts/cf-api.sh dns                    # DNS レコード一覧

# ingress 追加（既定は dry-run。--apply で反映）
scripts/cf-api.sh ingress-add <tunnel-id> ha.serpent.pp.ua http://127.0.0.1:14447
scripts/cf-api.sh ingress-add <tunnel-id> ha.serpent.pp.ua http://127.0.0.1:14447 --apply
```

ingress の追加は**最後の catch-all（hostname なし）の直前**に挿入し、既存ルールの順序を保つ。
同じ hostname が既にあれば何もしない。

## 注意

- トークンは `*.env` と同様に**コミットしない**（`.gitignore` の対象外パスに置く）。
- 漏えい疑いがあれば Cloudflare で即 Revoke し、再発行する。
- API での ingress 変更は即時反映される。変更前に `ingress <tunnel-id>` で現状を保存しておく。
