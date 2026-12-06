---
type: Report
title: "serpent.pp.ua セキュリティレビュー（2026-12-03）"
description: "Cloudflare ゾーン・Tunnel・Access・公開ホストの設定を棚卸しし、TLS/WAF/ヘッダ/認証の観点で指摘と優先順をまとめた。"
tags: [security, cloudflare, review, tunnel, access]
generated: 2026-12-03T23:45:00+09:00
---

## 対象と方法

- 対象: `serpent.pp.ua` の公開面（DNS、Tunnel ingress、Access、公開ホスト 13 件）
- 方法: Cloudflare API の読み取り、外部からの HTTP/TLS 観測、ローカル設定の確認
- 変更は行っていない（レビュー中に復旧が必要な 1 件のみ実施）

## 構成の実測

| ホスト | 経路 | 認証 |
| --- | --- | --- |
| app / code / ha / search | Tunnel → 14445/14446/14447 | パスキーゲート（oauth2-proxy） |
| id | Tunnel → 14443 | Pocket ID |
| ha-api | Tunnel → 8123 | Cloudflare Access（サービス トークン）＋ HA トークン |
| ssh | Tunnel → ssh://localhost:22 | Access（サービス トークン） |
| jarvis-mcp | Tunnel → 8082 | Access（サービス トークン） |
| mcp / memory-gw / memory-mcp / muse-relay / jarvis-gw | Workers | OAuth または Bearer |

- ゾーン設定: `ssl=full`、`min_tls_version=1.2`（2026-12-03
  適用）、`always_use_https=on`、`security_level=medium`、`browser_check=on`
- WAF: カスタムルールなし、マネージドルールセット未適用
- レート制限: `/oauth2/*` 10 回/10 秒（auth-throttle）のみ
- Access アプリ: 3 件（ssh / ha-api / jarvis-mcp）。いずれもサービス トークンのみ
- HSTS: 有効（max-age 15552000、includeSubDomains、preload なし）
- DNSSEC: 無効、TXT レコードなし（SPF/DMARC なし）

## 指摘

| ID | 重大度 | 指摘 | 根拠 | 推奨 |
| --- | --- | --- | --- | --- |
| S-1 | ~~高~~ 解消 | TLS 1.0 / 1.1 を受け付けていた | 当初は `min_tls_version=1.0`。2026-12-03 に 1.2 へ変更し、13 ホストすべてで TLS 1.1 が `alert 70 (protocol version)` で拒否されることを実測 | 完了 |
| S-2 | 情報 | SSL モードが `full` | ゾーン設定。ただし全ホストが Tunnel 経由（cloudflared → ローカルは HTTP）で、edge→origin の TLS 検証は実質使われない | 非トンネルのオリジンを追加する場合のみ `full (strict)`。現状は変更不要 |
| S-3 | 中 → 観察中 | マネージド WAF が未有効 | 2026-12-04 に Cloudflare Managed Free Ruleset（44 ルール）を **Log モード**で配備。1 日観察してから Block へ | 誤検知がなければ overrides を外して Block 化 |
| S-4 | 中 | CSP がない | 全ホストで `content-security-policy` なし | ゲート/Worker に段階的に追加（まず `default-src 'self'`） |
| S-5 | ~~中~~ 解消 | `memory-mcp` は静的 Bearer のみでレート制限なし | 2026-12-03 に per-IP 120 req / 10 秒の Durable Object 制限を追加。200 並列で 120 成功 / 80 拒否（429）を実測 | 完了 |
| S-6 | 中 | DNSSEC 無効 | `dnssec.status=disabled` | 有効化（DS をレジストラへ） |
| S-7 | 低 | SPF / DMARC がない | TXT レコード 0 件 | メールを送る場合のみ `v=spf1 -all` と `p=none` から開始 |
| S-8 | 低 | `search.serpent.pp.ua` が `app` と同じ 14445 を指す | ingress | 不要なら削除して公開面を減らす |
| S-9 | 低 | HSTS preload なし | `security_header` | 意図的なら維持。preload は全サブドメインの HTTPS 固定を約束するため慎重に |
| S-10 | 低 | Pocket ID（id）が公開 | `/` が 200 | サインアップ無効・レート制限・管理者 MFA を確認 |

## 適用した修正（2026-12-03 / 12-04）

- **S-1**: `min_tls_version` を `1.0` → `1.2` に変更。全 13 ホストで TLS 1.1 が拒否、TLS 1.2 / 1.3 は許可されることを実測。
- **S-5**: `memory-mcp` に per-IP レート制限（120 req / 10 秒、超過時 429 + `Retry-After: 10`）を追加。
- **S-3**: `Cloudflare Managed Free Ruleset`（44 ルール）を **Log モード**でゾーン entrypoint に配備（2026-12-04）。
  - entrypoint: `2b3271bc9373478d86741938afdb5d72`、overrides 44 件すべて `log`
  - 通常リクエストへの影響なし（app 302 / mcp・memory-mcp 404 / ha-api 403 を確認）
  - 1 日観察後、誤検知がなければ overrides を外して Block へ切り替える
- **BIC の例外**: 機械間エンドポイントで Browser Integrity Check をスキップする
  WAF カスタムルールを追加（2026-12-04）。
  - 対象: `mcp` / `memory-gw` / `memory-mcp` / `jarvis-gw` / `jarvis-mcp` /
    `ha-api` / `muse-relay` / `ssh`
  - 背景: `memory-mcp` への User-Agent なしリクエストが BIC で 403
  - 確認: `memory-mcp` は UA なしで `/` 404・`/mcp` 401（トークンなし）、
    `app` は 302 のまま

### 検証方法の注意

OpenSSL 3.x は既定の security level 2 で TLS 1.0/1.1 を無効化するため、`openssl s_client -tls1_1` だけでは
「サーバが拒否した」のか「クライアントが試行しなかった」のか区別できない。検証時は
`-cipher 'DEFAULT@SECLEVEL=0'` を併用し、`alert 70` や `Cipher is (NONE)` を確認する。

## レビュー中に修正したもの

- **Tunnel が 23:34 から down**（QUIC の接続タイムアウト）。全 Tunnel ホストが 502。
  - 原因: この回線で UDP 7844（QUIC）が通らない。
  - 対応: `~/.cloudflared/config.yml` に `protocol: http2` を追加し再起動。4 コネクションが `protocol=http2` で登録され、app/code/ha/search は
    302（パスキーゲート）へ復帰。

## 良い状態の点

- 人間向けホストはすべてパスキーゲート配下（302 を確認）
- SSH / HA API / jarvis は Access のサービス トークンで保護
- Worker は OAuth または 256bit トークン必須、`/` は 404
- HA API は Access ＋ HA トークンの二層
- 証明書は 2027-03 まで有効（Let's Encrypt / Google Trust Services）
- `/oauth2/*` の総当たり対策（10 回/10 秒）あり

## 推奨アクション（優先順）

1. WAF を Log で観察（S-3、2026-12-05 まで）→ 誤検知がなければ Block 化
2. CSP の段階導入（S-4）
3. DNSSEC（S-6）
4. `search` の整理（S-8）、Pocket ID の設定確認（S-10）

S-1（TLS）と S-5（レート制限）は適用済み。

## 対象外

- オリジン OS の hardening（UFW の詳細、sshd 設定、コンテナ権限）
- Home Assistant / Pocket ID のアプリ内部設定の網羅
- 可用性監視（今回は Tunnel 断を手動で検知）
