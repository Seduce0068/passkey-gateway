---
type: Report
title: "IPv4 WAN TCP データ転送タイムアウト調査と DSH 委譲・policy-guard 復旧記録"
description: "github.com / mcp.exa.ai / dsh-free のタイムアウト根因（IPv4 WAN TCP データ再送・ドロップ）と回避策・切り分け手順"
tags:
  - network
  - ipv4
  - ipv6
  - tcp
  - adguard-cli
  - dsh
  - policy-guard
generated:
  by: agy
  at: "2026-12-07T13:59:21+09:00"
verified:
  - by: agy
    at: "2026-12-07T13:59:21+09:00"
status: stable
---

## 要約

- 2026-12-07 13:40〜13:59 JST の実測において、**IPv4 WAN の TCP データ転送**（ポート 22 / 80 / 443 すべて）が
  高確率で再送・タイムアウトし、`github.com`・`mcp.exa.ai`・`integrate.api.nvidia.com` など **IPv4 専用（AAAA=0）
  ホストが全面不能**になっていた。
- 一方、IPv6 WAN HTTPS（`google.com`、`cloudflare.com`、`opencode.ai`、`generativelanguage.googleapis.com`、
  `memory-mcp.serpent.pp.ua`）は 0.25〜1.35 秒で正常応答していた。
- `dsh-free`（`subq`）はデュアルスタックの `opencode.ai` に対し Node.js が IPv4 側で詰まっていたため、
  `~/.config/opencode/scripts/dsh-task.sh` に `NODE_OPTIONS="--dns-result-order=ipv6first"` を自動付与して復旧した
  （`worker-dispatch --profile dsh-free --dsh-patch subq` で `status=0`・25.39s を確認）。
- IPv4 側の根因は、ローカルの `adguard-cli`（`proxy_mode: auto` / NFQUEUE）の干渉、または上流ドコモ home 5G
  （HR02）および `enp4s0` 静的 `MTU 1280` 経路での IPv4 データ不調のいずれかであり、切り分けには `sudo` または
  ルータ・別端末操作が必要。

## 観測された実測データ（2026-12-07 JST）

| 対象・条件 | 結果 | 所要時間 / 詳細 |
| --- | --- | --- |
| LAN IPv4 (`192.168.128.1:80`) | 正常 | TCP 1〜15ms、HTTP 200 (0.43s) |
| WAN IPv6 HTTPS (`www.google.com` / `cloudflare.com` / `opencode.ai`) | 正常 | HTTP 200/301 (0.25〜1.35s) |
| WAN IPv4 ICMP (`1.1.1.1`) | 正常 | 100〜1252B DF すべて 0% ロス |
| WAN IPv4 ICMP (`20.27.177.113` GitHub) | 一部不可 | 56B 0% ロス、100B DF 以上で全滅 |
| WAN IPv4 TCP SYN (`1.1.1.1:443` / `github.com:443` / `mcp.exa.ai:443`) | 正常 | 5/5 接続確立（50〜229ms） |
| WAN IPv4 TCP データ転送 (`1.1.1.1:443` / `github.com:443` / `example.com:443` / `:80` / SSH `:22`) | 異常 | `ss -ti`: `mss=1228 pmtu=1280 bytes_acked=1 retrans=1/4..1/9`、`Connection/Operation timed out`（`http://1.1.1.1:80` のみ `adguard-cli` 経由で 301 が通ることがある一方、Python 直ソケットの `:80` や全 `:443` はタイムアウト） |
| `adguard-cli status` | 異常 | `adguard-cli` 自身の外部 HTTPS も `Unable to connect`、`:8000` 経由 `https://github.com/` も 5s タイムアウト（`CLOSE-WAIT` ソケット蓄積） |

## 原因仮説

1. **ローカル `adguard-cli` 透過プロキシ / NFQUEUE 干渉（最有力）**:
   - `proxy_mode: 'auto'` かつ `detect_outbound_interface: true`（NFQUEUE で全発信を検査）で 2026-12-04 から
     連続稼働（CPU 累計 16 時間超、swap 847MB、`CLOSE-WAIT` 蓄積）。
   - `/usr/local/sbin/adguard-https-bypass.sh` は `nat` テーブルの TCP/443 のみ `RETURN` するが、NFQUEUE や
     `adguard-cli` 自身の接続・他ポート通信、あるいは `adguard-watchdog.sh` が見るリダイレクトポート以外の経路で
     IPv4 データパケットに影響している可能性がある。
2. **上流回線（HR02 / ISP IPv4 変換層）または `MTU 1280` 複合不調**:
   - `enp4s0` の `MTU 1280`（実測 `mss=1228`）環境で `Ip: FragOKs = 3,762,130` が出ており、IPv6 は正常なまま
     IPv4 側（464XLAT / CGNAT / ルータ NAT）のみセッションデータ転送が破棄・詰まりを起こしている可能性。

## 実施した回避・修復措置

- **DSH 委譲復旧 (`dsh-task.sh`)**: `~/.config/opencode/scripts/dsh-task.sh` で未指定時に
  `NODE_OPTIONS="--dns-result-order=ipv6first"` を自動付与し、デュアルスタック `opencode.ai` を使う
  `dsh-free:subq` を復旧させた。
- **`mcpfs-mount.sh` 障害分離**: `exa`（`mcp.exa.ai` IPv4 専用）タイムアウト時に自動スキップし、`firefox` /
  `playwright` / `memory`（IPv6 到達可）の FUSE マウントを維持する構成へ改修済み。
- **`policy-guard.rs` 改修**: `betterleaks dir` 単独スキャンから、git リポでは履歴全体＋staged/unstaged 差分＋
  未追跡ファイル（`--exclude-standard`）を `.betterleaks.toml` / `.betterleaksignore` 準拠で検査する構成へ変更し、
  `~/.agents` の dogfooding 通過を確認した。

## 最短の A/B 切り分け手順（管理者権限・実機操作用）

```bash
# 1. ローカル adguard-cli 起因かの切り分け（一時停止して IPv4 HTTPS を 1 回確認）
sudo systemctl stop adguard-watchdog.timer adguard-https-bypass.timer adguard-tailscale-bypass.timer adguard-cli.service
curl -4 -I --max-time 5 https://github.com/
# → 通れば adguard-cli 側（設定・NFQUEUE・状態リセット）が原因
# → 確認後は必要に応じて再起動:
# sudo systemctl start adguard-cli.service adguard-tailscale-bypass.timer adguard-https-bypass.timer adguard-watchdog.timer

# 2. 1 で改善しない場合: 上流（HR02 ルータ再起動、または別端末からの https://github.com/ 接続確認）
# 3. 復旧後、保留中の公開リポ反映と mcpfs 再マウントを実行:
git -C ~/.agents push
systemctl --user restart mcpfs-mount.service
```
