---
type: Incident
title: DSH Web GUI の 502（agentrouter :3081 停止）— 2026-11-22
description: 8445 の 502 は DSH agentrouter の正常終了が原因。再起動と再発防止策を適用した記録。
tags: [incident, dsh, caddy, watchdog, systemd]
generated: 2026-11-22T19:57:39+09:00
---

## 概要

2026-11-22 19:50 JST 頃、Tailnet 経由の DSH Web GUI
（`https://onoderakeita-systemproductname.tailb706b0.ts.net:8445/`）が
502 Bad Gateway を返した。原因はバックエンド
`dsh-web-agentrouter.service`（`:3081`）の停止だった。

## 時系列

| 時刻 (JST) | 事象 |
| --- | --- |
| 19:45:54 | `dsh-web-agentrouter.service` が `status=0/SUCCESS` で終了 |
| 19:50 頃 | ユーザーが 8445 へアクセスし 502 |
| 19:53 | Caddy ログに `:3081` への `connection refused` を確認 |
| 19:54 | `systemctl --user restart dsh-web-agentrouter` で復旧 |
| 19:56 | `Restart=always` と watchdog の直接プローブを適用 |

## 原因

Caddy は 8445 の認証後に `127.0.0.1:3081` へ転送する。
しかし agentrouter が 19:45:54 に正常終了し、
`Restart=on-failure` では再起動されなかった。

自動復旧しなかった理由は 2 点ある。

1. systemd の再起動条件が `on-failure` で、`status=0` の終了を対象外としていた
2. `watchdog.sh` は 8445 の `302`（oauth2-proxy のサインイン
   リダイレクト）のみを見ており、認証前の段階で健全と判定していた

## 対処

- `systemctl --user restart dsh-web-agentrouter`
- `dsh-web-agentrouter.service`: `Restart=on-failure` → `Restart=always`
- `watchdog.sh`:
  - `healthy()` に `127.0.0.1:3081` の直接プローブを追加
  - `:3081` が到達不能な場合にユーザーユニットを再起動する処理を追加
  - `UNHEALTHY detected` ログに `agentrouter=<code>` を追加

## 検証

| 項目 | 結果 |
| --- | --- |
| `bash -n watchdog.sh` | OK |
| `shellcheck -S warning watchdog.sh` | OK |
| `shfmt -d watchdog.sh` | 差分なし |
| `systemctl --user show -p Restart` | `always` |
| watchdog 直接実行 | exit 0（ログに異常なし） |
| 8445 公開エンドポイント | 302（認証リダイレクト） |
| 3081 直接プローブ | 401（DSH 認証応答） |
| Caddy 502（再起動後 3 分） | 0 件 |

バックアップは各ファイルの `.bak-20261122` に保存した。

## 補足

`status=0` で終了した根本理由（DSH 側の終了条件）は未特定。
今回は systemd と watchdog の両方で自動復旧できるようにした。
