---
type: Reference
title: コンテナツールチェーンのセットアップ（2026-11-21）
description: OpenTofu・Docker・Kiri の導入と動作確認の記録
tags: [setup, opentofu, docker, kiri]
generated: 2026-11-21T15:44:44+09:00
---

## 概要

Ubuntu 26.04.1 LTS（x86_64、ユーザー `<user>`）に OpenTofu と Kiri を導入し、
既存の Docker と併用できる状態にした記録。作業日は 2026-11-21。

## 導入したもの

| 項目 | バージョン | 導入方法 |
| --- | --- | --- |
| OpenTofu | 1.13.9 | `mise use -g opentofu@latest` |
| Docker | 29.1.3 | 既存（再インストール不要） |
| Kiri | 0.2.2 | 公式 install.sh が選択した `.deb` を apt で導入 |

`~/.config/mise/config.toml` に `opentofu = "latest"` を追加した。
Kiri の `.deb` は配布元の `SHA256SUMS-linux` と照合してから導入した。

## 実行したコマンド

```bash
mise use -g opentofu@latest
# Kiri 公式インストーラの内容を確認してから、root 権限で実行
bash /tmp/kiri-install.sh
sudo kiri host-access <user>
```

root 権限が必要な 2 コマンドは
`passkey-gateway/scripts/agent-sudo.sh` 経由で実行し、
Pocket ID の device flow で承認した。

## 設定結果

- `kiri.service` は enabled で active。
- グループ `kiri`（gid 980）に `<user>` が所属。
- グループ `docker`（gid 129）にも `<user>` が所属（既存）。
- ソケットは分離している。
  - 既存 Docker: `/run/docker.sock`（root:docker）
  - Kiri: `/run/kiri/docker.sock`（root:kiri）

## 検証結果

- `tofu version` → OpenTofu v1.13.9。
- `tofu fmt -check` / `tofu init -backend=false` / `tofu validate` → 成功。
- 対話シェル（`.bashrc` の mise activate）で `tofu` が PATH 上にある。
- `docker info` → Server 29.1.3。既存コンテナ 9 個は稼働を継続。
- `kiri run --rm alpine echo hello` → `hello`。
- `kiri ps -a` → テストコンテナは `--rm` で削除済み。

このエージェントの bash セッションは起動時の古い補助グループ情報を保持するため、
検証では `/usr/bin/sg docker -c ...` と `/usr/bin/sg kiri -c ...` を
使い分けた。新しいログインでは両グループが付与される。

## 注意点

- `kiri` グループは `docker` グループと同様に root 同等の権限を持つ。
- Kiri の apt リポジトリは登録していない。更新時は手動で `.deb` を入れる。
- Kiri の GUI（`kiri ui`）は起動していない。エンジンの設定は完了している。

## 出典

- <https://github.com/libracoder/kiri>
- <https://runkiri.com/linux/>
- <https://runkiri.com/releases/>
