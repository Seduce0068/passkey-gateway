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

## Termux 側の設定

端末には `TUNNEL_` で始まる 2 行だけを置く（`ACCESS_TOKEN_ID` は管理用）。

```bash
pkg update && pkg install openssh curl
# cloudflared の導入（arm64 の静的バイナリ）
curl -L -o "$PREFIX/bin/cloudflared" \
  https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-arm64
chmod +x "$PREFIX/bin/cloudflared"
cloudflared --version
# cloudflared がリポジトリに無い場合:
# curl -L -o $PREFIX/bin/cloudflared \
#   https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-arm64
# chmod +x $PREFIX/bin/cloudflared

mkdir -p ~/.config/cloudflared
cat > ~/.config/cloudflared/termux-ssh.env <<'EOF'
TUNNEL_SERVICE_TOKEN_ID=...
TUNNEL_SERVICE_TOKEN_SECRET=...
EOF
chmod 600 ~/.config/cloudflared/termux-ssh.env
```

`~/.ssh/config`:

```text
Host pc
  HostName ssh.serpent.pp.ua
  User <user>
  ProxyCommand sh -c 'set -a; . ~/.config/cloudflared/termux-ssh.env; exec cloudflared access ssh --hostname %h'
```

接続:

```bash
ssh pc
```

TCP フォワード方式（ProxyCommand が不安定な場合）:

```bash
set -a; . ~/.config/cloudflared/termux-ssh.env; set +a
cloudflared access tcp --hostname ssh.serpent.pp.ua --url 127.0.0.1:2222 &
ssh -p 2222 <user>@127.0.0.1
```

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
