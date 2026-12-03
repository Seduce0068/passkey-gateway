---
type: Reference
title: Cloudflare API トークンの作成と保管（読み取り/書き込み分離）
description: Tunnel ingress と DNS を CLI から扱うための最小権限トークン。読み取り専用を既定とし、変更時だけ Edit を使う。
tags: [cloudflare, api-token, tunnel, dns, security, least-privilege]
generated: 2026-12-03T15:55:00+09:00
---

## 方針

**既定は読み取り専用**。書き込み（ingress/DNS の変更）は必要なときだけ、別トークンで行う。

| トークン | 用途 | 権限 |
| --- | --- | --- |
| `dsh-read` | 監査・確認（verify/zone/tunnels/ingress/dns） | Zone:Zone:Read, Zone:DNS:Read, Account:Cloudflare Tunnel:Read |
| `dsh-write` | ingress/DNS の変更（`ingress-add --apply`） | Zone:DNS:Edit, Account:Cloudflare Tunnel:Edit |

- どちらも Zone Resources は `serpent.pp.ua` のみ、Account Resources は自分のアカウントのみ。
- `dsh-write` は TTL を短め（30〜90 日）にし、使わない間は Revoke してもよい。
- Account の一覧取得に `Account Settings:Read` が無い場合は `CF_ACCOUNT_ID` を環境変数で渡す。

## 作成（2026-12 時点の UI）

公式: <https://developers.cloudflare.com/fundamentals/api/get-started/create-token/>（2026-11-06 更新）

<https://dash.cloudflare.com/profile/api-tokens> → **Create Token** → 名前を入力 →
（テンプレートを使わず）**policy を追加**する。policy は「種類（Account / Zone / User）→
対象リソース → 権限」の組で、**Account 権限は Account policy の中でのみ選べる**。

`dsh-read`:

| policy 種類 | 対象 | 権限（UI 表記） |
| --- | --- | --- |
| Zone | `serpent.pp.ua` | Zone Read / DNS Read |
| **Account** | 自分のアカウント | **Cloudflare Tunnel Read** |

`dsh-write`（変更時のみ）:

| policy 種類 | 対象 | 権限 |
| --- | --- | --- |
| Zone | `serpent.pp.ua` | DNS Edit |
| Account | 自分のアカウント | Cloudflare Tunnel Edit |

- Zone だけのトークンでは `/accounts` が 0 件になり、**tunnels / ingress は 10000 Authentication error** になる（実測）。
- トークンは `cfut_` 接頭辞の新形式。TTL を設定する。

## 保管（チャットに貼らない）

```bash
install -d -m 700 ~/.config/cloudflare
read -r T && printf '%s' "$T" > ~/.config/cloudflare/api-token        # dsh-read
unset T
read -r T && printf '%s' "$T" > ~/.config/cloudflare/api-token-write  # dsh-write（任意）
unset T
chmod 600 ~/.config/cloudflare/api-token ~/.config/cloudflare/api-token-write 2>/dev/null
```

- 貼り付け前に Ctrl-U で行を消す（エスケープ混入防止）。
- 環境変数 `CLOUDFLARE_API_TOKEN` / `CLOUDFLARE_WRITE_TOKEN` があればそちらを優先。

## 使い方（`scripts/cf-api.sh`）

```bash
scripts/cf-api.sh verify          # read トークンの有効性
scripts/cf-api.sh verify-write    # write トークンの有効性（未設定ならエラー）
scripts/cf-api.sh zone            # zone id
scripts/cf-api.sh tunnels         # tunnel id / name / status
scripts/cf-api.sh ingress <id>    # 現在の ingress
scripts/cf-api.sh dns             # DNS レコード

# 変更（既定は dry-run。--apply で write トークンを使用）
scripts/cf-api.sh ingress-add <tunnel-id> ha.serpent.pp.ua http://127.0.0.1:14447
scripts/cf-api.sh ingress-add <tunnel-id> ha.serpent.pp.ua http://127.0.0.1:14447 --apply
```

ingress は最後の catch-all の直前に挿入し、既存ルールの順序を保つ。同じ hostname はスキップ。

## 注意

- トークンは git に置かない（`*.env` と同様、`~/.config` 配下で 0600）。
- 漏えい疑いがあれば Cloudflare で即 Revoke。
- 変更前に `ingress <id>` / `dns` の出力を保存しておく。
- `dsh-write` を常設したくない場合は、変更作業の間だけ作成し、終了後に Revoke する。
