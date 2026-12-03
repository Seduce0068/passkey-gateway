---
type: Reference
title: 秘密情報の暗号化バックアップ（secrets.tar.gz.gpg）
description: ENCRYPTION_KEY 等を GPG 公開鍵で暗号化してオフサイトバックアップへ同梱する仕組みと復号手順。
tags: [backup, secrets, gpg, pocket-id, encryption]
generated: 2026-12-03T15:40:00+09:00
---

## なぜ必要か

Pocket ID の DB は `ENCRYPTION_KEY` で暗号化されたデータ（署名鍵など）を含む。
`backup-offsite.sh` は `*.env` を**除外**するため、DB だけ復元しても鍵が無ければ復号できない。
そこで「復元に必要な秘密」だけを別途、**公開鍵暗号で暗号化**して同梱する。

## 対象

| ファイル | 内容 |
| --- | --- |
| `register/pocket-id.env` | `ENCRYPTION_KEY`（最重要） |
| `trial/oauth2-proxy/oauth2-proxy.env` | `OAUTH2_PROXY_CLIENT_SECRET` / `COOKIE_SECRET` |
| `~/.cloudflared/config.yml` | Tunnel token |
| `~/.config/dsh-notify.env` | ntfy の URL/トピック |

## 仕組み

- ホストには **公開鍵だけ**（`~/.config/dsh-backup/recipient` に fingerprint）。
- `scripts/backup-secrets.sh` が tar → `gpg -e` して `secrets.tar.gz.gpg` を生成。
- `backup-offsite.sh` がステージに同梱（失敗時は WARN をログに残して継続）。
- 秘密鍵はホストに置かないため、**このホストが消えてもバックアップは復号できる**。

## 初期設定（2026-12-03 実施済み）

```text
鍵: DSH Backup 2026 <backup@dsh.local>（RSA4096, 暗号化専用, 2年）
fingerprint: ~/.config/dsh-backup/recipient
秘密鍵の書き出し: ~/.config/dsh-backup/private-backup-key.asc（0600）
```

**重要**: `private-backup-key.asc` はパスワードマネージャ等の**ホスト外**へ移し、
ホストからは削除する（未実施の間はホスト侵害＝復号可能）。

```bash
# 例: パスワードマネージャへ添付した後
shred -u ~/.config/dsh-backup/private-backup-key.asc
```

## 復号・復元

```bash
# 1) オフサイトから secrets.tar.gz.gpg を取り出す
gpg -d secrets.tar.gz.gpg > secrets.tar.gz
tar -xzf secrets.tar.gz -C /tmp/secrets

# 2) Pocket ID を停止し、ENCRYPTION_KEY を復元してから DB を戻す
docker stop dsh-passkey-register-pocket-id
# /tmp/secrets/pocket-id.env の ENCRYPTION_KEY を register/pocket-id.env に反映
# pocket-id.db を register/data/ に戻す
docker start dsh-passkey-register-pocket-id
```

- `ENCRYPTION_KEY` が違うと DB の復号に失敗する（署名鍵が読めず起動しない）。
- Tunnel token を戻す場合は `~/.cloudflared/config.yml` を上書きし、`cloudflared` を再起動。

## 注意

- 秘密鍵を失うと `secrets.tar.gz.gpg` は**永久に復号できない**。DB バックアップも実質無効になる。
- 秘密鍵は 1 か所（パスワードマネージャ）に保管し、ホスト・外付けディスク・git に置かない。
- 鍵の更新（2 年）時は新しい鍵で再暗号化し、古い秘密鍵の扱いを決める。

## 関連

- `../scripts/backup-secrets.sh`
- `../scripts/backup-offsite.sh`
- [バックアップと復元](backup-restore.md)
