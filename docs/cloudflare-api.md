---
type: Reference
title: Cloudflare API トークン（単一トークン運用）
description: Tunnel ingress と DNS を CLI から扱うための API トークン。読み取りと書き込みを 1 本にまとめる。
tags: [cloudflare, api-token, tunnel, dns, operations]
generated: 2026-12-03T16:10:00+09:00
---

## 方針

**1 本のトークン（`dsh-cli`）で読み取りと書き込みの両方**を行う。
分離しても保管場所（同一ホスト）と漏えい時の影響が同じため、管理負荷を優先する。
必要になった場合のみ `api-token-write` で書き込みを分離できる（スクリプトは対応済み）。

## 権限（`dsh-cli`）

2026-12 の UI は **policy ベース**（種類 → 対象 → 権限）。

| policy 種類 | 対象 | 権限 |
| --- | --- | --- |
| Zone | `serpent.pp.ua` | **Zone Read** |
| Zone | `serpent.pp.ua` | **DNS Edit** |
| Account | 自分のアカウント | **Cloudflare Tunnel Edit** |
| Account（任意） | 自分のアカウント | Account Settings Read（`/accounts` を列挙したい場合） |

- `Edit` は CRUDL を含むため、Read を別途付ける必要はない（Zone Read は zone id 解決用）。
- Account 権限は **Account policy** の中でしか選べない。Zone だけのトークンでは
  `/accounts` が 0 件になり `tunnels`/`ingress` が 10000 Authentication error になる。
- トークンは `cfut_` 接頭辞の新形式。TTL を設定する。

## 作成（ダッシュボード）

<https://dash.cloudflare.com/profile/api-tokens> → Create Token → 名前 `dsh-cli` →
policy を 3 つ追加（上表）→ Continue to summary → Create Token → 値をコピー（一度きり）。

## 保管

```bash
install -d -m 700 ~/.config/cloudflare
read -r T && printf '%s' "$T" > ~/.config/cloudflare/api-token
unset T
chmod 600 ~/.config/cloudflare/api-token
```

- 貼り付け前に Ctrl-U で行を消す（エスケープ混入防止）。
- 環境変数 `CLOUDFLARE_API_TOKEN` があればそちらを優先。
- 書き込みを分離する場合のみ `~/.config/cloudflare/api-token-write`（または `CLOUDFLARE_WRITE_TOKEN`）。

## 現在のトンネル

| 項目 | 値 |
| --- | --- |
| Tunnel | `dsh`（`9d97b864-8d07-4b6f-a467-d6e48ae5730d`, healthy） |
| ingress | app→14445 / id→14443 / code→14446 / ha→14447 / `*`→404 |
| DNS | app/id/code/ha の CNAME → `9d97b864-….cfargotunnel.com` |

## 使い方（`scripts/cf-api.sh`）

```bash
scripts/cf-api.sh verify          # トークンの有効性
scripts/cf-api.sh capabilities    # 各 API（Zone/DNS/WAF/Access 等）の可否を実測
scripts/cf-api.sh zone            # zone id
scripts/cf-api.sh tunnels         # tunnel id / name / status
scripts/cf-api.sh ingress <id>    # 現在の ingress
scripts/cf-api.sh dns             # DNS レコード

# 変更（既定は dry-run。--apply で反映）
scripts/cf-api.sh ingress-add <tunnel-id> ha.serpent.pp.ua http://127.0.0.1:14447 --apply
```

ingress は最後の catch-all の直前に挿入し、既存ルールの順序を保つ。同じ hostname はスキップ。

## Workers へのデプロイ（実測 2026-12-03）

`scripts/deploy-muse-relay.sh` は API だけで Worker を更新する。つまずいた点:

- multipart のモジュール名は **filename** が使われる。`main_module` と一致させる
  （`-F "worker.js=@path;filename=worker.js;type=application/javascript+module"`）。
- Durable Object の束縛は `bindings` 内の `{type:"durable_object_namespace", name, class_name}`。
  トップレベルの `durable_objects` は API では無視される。
- `migrations` はオブジェクト（配列は 10021）。タグは前進のみで、再送すると 10079。
  一度適用したら以後は送らない。
- DO を使うには `workers.dev` サブドメインが必要（`dsh-serpent` を作成済み）。
- 権限は Account の **Workers Scripts: Edit** で足りる。カスタムドメインは
  `workers/domains` で割り当てる（Routes 権限は不要）。
- 反映確認は `GET /accounts/<id>/workers/scripts/<name>/settings` の bindings。

## 注意

- トークンは git・チャットに置かない。`~/.config` 配下で 0600。
- Edit を含むため、漏えい時は DNS/ingress を変更され得る。疑いがあれば即 Revoke。
- 変更前に `ingress <id>` / `dns` の出力を控える。
- `CF_ACCOUNT_ID` か `~/.config/cloudflare/account-id` があれば Account Settings Read は不要。
