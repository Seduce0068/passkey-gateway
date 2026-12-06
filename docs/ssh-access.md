---
type: Reference
title: 外出先からの SSH（Cloudflare Tunnel + Access）
description: Tailscale 退役後も Termux から SSH するための公開経路・トークン・クライアント設定。
tags: [ssh, cloudflare, access, termux, tunnel]
generated: 2026-12-03T17:15:00+09:00
---

## 構成

```text
Termux (cloud)
  → ssh.serpent.pp.ua          [Cloudflare Access: Service Auth]
  → Tunnel ingress ssh://localhost:22
  → sshd 127.0.0.1:22
```

- Access app: `8b2d88e3-9f07-4393-a5a3-8f0682c3484e`（policy `8fc00940-18ac-4791-a6a0-79008feb0b99`）
- サービス トークン: `termux-ssh`（`a31993ab-7099-427a-9d13-359ff1664411`）
- 値: `~/.config/cloudflare/termux-ssh.env`（0600、3 行）
  - `TUNNEL_SERVICE_TOKEN_ID` / `TUNNEL_SERVICE_TOKEN_SECRET` … cloudflared が使う
  - `ACCESS_TOKEN_ID` … 管理用（Revoke するときの ID。端末には不要）
- UFW の 22/tcp は LAN のみ許可のまま（トンネルは loopback 接続）

## 検証（実測）

| 条件 | 結果 |
| --- | --- |
| サービス トークンあり | SSH バナー `SSH-2.0-OpenSSH_10.2p1` を取得 |
| トークンなし | `websocket: bad handshake`（Access が拒否） |

## Termux 側の設定（クライアント）

PC 側の変更は不要（sshd と Cloudflare 設定は完了済み）。Termux で必要なのは
**cloudflared・DNS 回避・CA 証明書**の 3 点。

### 1. cloudflared

```bash
pkg update && pkg install curl proot ca-certificates
curl -L -o "$PREFIX/bin/cloudflared" \
  https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-arm64
chmod +x "$PREFIX/bin/cloudflared"
cloudflared --version
```

`uname -m` が `armv7l` なら `cloudflared-linux-arm` を使う。

### 2. サービス トークン（2 行だけ）

```bash
mkdir -p ~/.config/cloudflared
cat > ~/.config/cloudflared/termux-ssh.env <<'EOF'
TUNNEL_SERVICE_TOKEN_ID=...
TUNNEL_SERVICE_TOKEN_SECRET=...
EOF
chmod 600 ~/.config/cloudflared/termux-ssh.env
```

### 3. DNS（Android には `/etc/resolv.conf` が無い）

Go 製の cloudflared は `/etc/resolv.conf` を読むため、無いと `lookup ... [::1]:53: connection refused` になる。
`$PREFIX/etc/resolv.conf` を作り、`proot` で `/etc/resolv.conf` に見せて実行する。

```bash
mkdir -p "$PREFIX/etc"
printf 'nameserver 1.1.1.1\nnameserver 8.8.8.8\n' > "$PREFIX/etc/resolv.conf"
```

### 4. CA 証明書

`x509: certificate signed by unknown authority` が出る場合は CA バンドルを指定する。

```bash
pkg install ca-certificates
echo 'export SSL_CERT_FILE="$PREFIX/etc/tls/cert.pem"' >> ~/.bashrc
export SSL_CERT_FILE="$PREFIX/etc/tls/cert.pem"
```

### 5. `~/.ssh/config`

```text
Host pc
  HostName ssh.serpent.pp.ua
  User <user>
  ProxyCommand sh -c 'set -a; . ~/.config/cloudflared/termux-ssh.env; export SSL_CERT_FILE="$PREFIX/etc/tls/cert.pem"; exec proot -b "$PREFIX/etc/resolv.conf:/etc/resolv.conf" cloudflared access ssh --hostname %h'
  ServerAliveInterval 30
  ServerAliveCountMax 3

Host pc-lan
  HostName 192.168.128.111
  User <user>
  ServerAliveInterval 30
  ServerAliveCountMax 3
```

- `Host pc` は **1 つだけ**にする（重複すると先頭の HostName が優先される）。
- 旧 Tailscale の `Host pc`（`100.x`）が残っているとトンネル設定が効かない。

### 6. 接続

```bash
ssh pc        # 外出先（Cloudflare Access 経由）
ssh pc-lan    # 自宅 Wi-Fi
```

初回はホスト鍵の確認が出るので `yes`。`known_hosts` に `ssh.serpent.pp.ua` が追加される。

### 7. TCP フォワード方式（ProxyCommand が不安定な場合）

```bash
set -a; . ~/.config/cloudflared/termux-ssh.env; set +a
proot -b "$PREFIX/etc/resolv.conf:/etc/resolv.conf" \
  cloudflared access tcp --hostname ssh.serpent.pp.ua --url 127.0.0.1:2223
# 別セッション
ssh -p 2223 <user>@127.0.0.1
```

既に 2222 を使っているプロセスがあると `address already in use` になる。`pkill -f cloudflared` で止めるか、別ポートを使う。

### 実測（2026-12-03）

`ssh pc` で Ubuntu 26.04 のログインプロンプトまで到達（ホスト鍵は LAN/Tailscale 時と同一）。

## 認証

- SSH は鍵認証（`~/.ssh/authorized_keys` に 2 鍵）。
- Cloudflare Access はサービス トークンのみ（人間の IdP ログイン不要）。

## 失効

- Access: Zero Trust → Access → Applications → `SSH (termux)` を削除
- トークン: Zero Trust → Service Credentials → `termux-ssh` を削除
- SSH 鍵: 端末側の鍵を `authorized_keys` から削除

## 注意

- サービス トークンは端末に保存される。端末を紛失したら Access 側で即削除する。
- 自宅 LAN 内は従来どおり `ssh <user>@192.168.128.111`（UFW で許可）。

## 関連

- [設定監査](config-audit.md)
- [Cloudflare API](cloudflare-api.md)
