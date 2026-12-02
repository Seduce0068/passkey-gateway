# 現行構成サマリ（2026-12-02 時点）

引き継ぎ用の 1 ページ。変更したらこのファイルと README を同時に更新する。

## 公開

| ホスト | 役割 | オリジン | 未認証時 |
| --- | --- | --- | --- |
| `app.serpent.pp.ua` | DSH Web | `127.0.0.1:14445` → `:18889` → `:3081` | 302 → `/oauth2/sign_in` |
| `id.serpent.pp.ua` | Pocket ID（パスキー IdP） | `127.0.0.1:14443` → `:14111` | 200 |
| `code.serpent.pp.ua` | opencode Web UI | `127.0.0.1:14446` → forward_auth `:14183` → `:49374` | 302 → `/oauth2/sign_in` |

- 経路: Cloudflare Tunnel（cloudflared 4 接続、外向きのみ、ingress はダッシュボード管理）
- 認証: oauth2-proxy（agent `:14181` / code `:14183`）→ Pocket ID v2.19.3
- セッション: app は `--cookie-expire=168h`（7 日）、**code は 24h**。いずれも `--cookie-refresh=0`
  （IdP の refresh token 回転と衝突するため）
- 許可ユーザー: app は `allowed-users.staging.txt`、**code は `allowed-users-code.txt`（分離・0600・非追跡）**

## 主要ポート

| ポート | 用途 | 待受 |
| --- | --- | --- |
| 14443 / 14445 / 14446 | 入口 Caddy（id / app / code） | loopback |
| 14181 / 14183 | oauth2-proxy | loopback |
| 14111 | Pocket ID | loopback |
| 18889 | ゲート Caddy | loopback |
| 3081 | DSH agentrouter | loopback |
| 20242 | cloudflared metrics | loopback |
| 14490 / 14491 | 入口/ゲートの health エンドポイント | loopback |

## 運用コマンド

```bash
# ワンコマンド診断（回帰・静的検証・監視）
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/doctor.sh

# 個別
scripts/health-report.sh     # 監視レポート
scripts/verify-gate.sh       # ゲート回帰（ホスト検査・リダイレクト・ログアウト）
scripts/selftest.sh          # 構文・Caddy validate・compose config・unittest
scripts/backup-offsite.sh    # 手動バックアップ
scripts/verify-backup.sh     # 最新世代の整合性検証
```

## 復旧

手順は `docs/backup-restore.md`（RTO/RPO・起動順・鍵の取得を含む）。

- スタック: `sudo systemctl restart dsh-passkey-stack`
- トンネル: `systemctl --user restart cloudflared`（`config.yml` 変更時は自動再起動が入る）
- ログイン不能時: `scripts/health-report.sh` の `token freshness` / `ingress hosts` を確認

## 注意

- `ENCRYPTION_KEY` はバックアップに含まれない。`scripts/export-encryption-key.sh` で暗号化して別媒体へ。
- イメージは `pull_policy: never`。`docker prune` 後は復旧できないため `docker save` で退避する。
- `/gate-done` は内部用。直接開いてもトークンは注入される。
