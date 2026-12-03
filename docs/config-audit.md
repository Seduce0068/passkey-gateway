---
type: Reference
title: 設定監査の原則と横断監査（config-audit）
description: 設定はAIが常時読める形で管理し、1コマンドで横断監査するための方針・対象・ギャップ。
tags: [governance, audit, configuration, automation]
generated: 2026-12-03T16:20:00+09:00
---

## 原則

1. **設定は機械可読な経路で管理する**。人が UI でしか見られない設定は、AI が監査できない。
   - 優先順: API（読み取りトークン）→ 設定ファイル（git/0600）→ コンテナ内の設定（docker exec）。
2. **AI が設定変更をリードする**。変更はコード（compose/Caddyfile/unit）に落とし、レビュー可能にする。
3. **監査はオンデマンド + 定期**。`scripts/config-audit.sh` をいつでも実行でき、日次でも記録する。
4. **秘密は読めるが出力しない**。監査はキー名・フラグ・件数のみを出し、値は表示しない。

## 横断監査（`scripts/config-audit.sh`）

```bash
cd ~/document/deepseek-harness/default-workspace/passkey-gateway
scripts/config-audit.sh
```

出力（Markdown）: Pocket ID / Cloudflare / ゲート / Home Assistant / コンテナ / systemd・ホスト /
**監査できない設定（ギャップ）**。日次は `docs/config-audit.log` に追記される
（`dsh-config-audit.timer`、毎日 08:30）。

## 対象と取得経路

| システム | 取得経路 | 認証・前提 | 状態 |
| --- | --- | --- | --- |
| Pocket ID | 管理 API `/api/...` | `~/.config/pocket-id/api-key` | 取得可 |
| Cloudflare | API（DNS/Tunnel） | `~/.config/cloudflare/api-token`（`dsh-cli`） | 取得可 |
| 入口/ゲート Caddy | 設定ファイル + `gate-reload --check` | なし | 取得可 |
| oauth2-proxy | `docker inspect` の引数 | docker アクセス | 取得可 |
| Home Assistant | `docker exec` で `.storage` を読む | docker アクセス | 取得可（生 JSON） |
| コンテナ | `docker ps/inspect` | docker アクセス | 取得可 |
| systemd / ホスト | `systemctl` / `sysctl` / `df` / `sshd_config` | なし | 取得可 |
| UFW | `dsh-root-helper ufw-status` | NOPASSWD | 取得可 |

## ギャップと対応方針

| ギャップ | 現状 | 対応 |
| --- | --- | --- |
| Cloudflare Zone Settings / WAF / Access | トークン未付与 | 必要になったら `dsh-cli` に Zone Settings Read / Zone WAF Read を追加 |
| HA の統合設定（意味単位） | `.storage` の生 JSON のみ | HA の長期アクセストークンを発行して `/api/config` を読む（要判断） |
| sudoers / `pocketid-sudo.conf` | root 専用 | `collect-sudoers` でバックアップ済み。監査用に read-only helper verb を追加する余地あり |
| Cloudflare Access（Zero Trust） | 未使用/未取得 | 使う場合に Read を追加 |

## 運用

- 設定を変えたら `config-audit.sh` を実行し、レポートの差分を確認する。
- 監査で「取得できない」が出たら、**UI 依存の設定を API/ファイルへ移す**か、読み取り専用の経路を追加する。
- トークンは最小権限・短い TTL を基本とし、監査に必要な Read だけを追加する。

## 関連

- `../scripts/config-audit.sh`
- [Cloudflare API](cloudflare-api.md)
- [Pocket ID API](pocket-id-api.md)
- [Pocket ID セキュリティレビュー](pocket-id-security-review-2026-12-03.md)
