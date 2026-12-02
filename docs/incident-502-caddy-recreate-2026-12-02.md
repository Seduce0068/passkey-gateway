---
type: Incident
title: Cloudflare 502（入口 Caddy 再作成）— 2026-12-02
description: app.serpent.pp.ua の 502 は入口 Caddy コンテナ再作成中の接続拒否。無停止 reload と上流再試行を導入した記録。
tags: [incident, cloudflare, caddy, reload, zero-downtime]
generated: 2026-12-02T22:56:00+09:00
---

## 概要

2026-12-02 22:39:42 JST、`https://app.serpent.pp.ua/` が Cloudflare の 502 を返した
（Ray ID `a63abd3bcd5d7b37`）。原因は Cloudflare 側ではなく、入口 Caddy
（`dsh-passkey-login-caddy`）の再作成中に `127.0.0.1:14445` が接続拒否になったこと。
cloudflared は接続拒否をそのまま 502 として返す。

## 時系列（JST）

| 時刻 | 事象 |
| --- | --- |
| 22:36–22:39 | passkey ゲートの compose 更新（Caddyfile 変更を含む） |
| 22:39:42 | cloudflared: `dial tcp 127.0.0.1:14445: connect: connection refused`（502 応答） |
| 22:39:48 | `dsh-passkey-login-caddy` 起動（`State.StartedAt=13:39:48Z`） |
| 22:40 | 外部 3 ホストとも 200/302 に復帰 |

## 原因

Caddyfile の変更を `docker compose up -d` で反映しており、その際にコンテナが作り直される。
`network_mode: host` の Caddy が停止している数秒間は 14443/14445/14446 の待受が消えるため、
cloudflared の ingress（`http://127.0.0.1:14445`）が接続拒否になる。

実測では再作成 1 回あたり **約 8.7 秒**の接続拒否だった（100ms 間隔の probe で 87 件）。

## 対処

1. **admin unix socket を有効化**（`admin unix//tmp/caddy-admin.sock`、TCP 非公開）。
   待受を維持したまま `caddy reload` で設定だけを差し替えられるようにした。
2. **`scripts/gate-reload.sh` を追加**。検証 → reload → health 確認を 1 コマンド化。
   `--all` で入口とゲートの両方、`--check` で検証のみ、admin socket が無ければ終了コード 3。
3. **上流の再試行**（`lb_try_duration`）。入口は 15 秒、ゲートは 20 秒。
   下流（oauth2-proxy / ゲート Caddy / DSH / Pocket ID）の短い再起動を 502 にせず待つ。
   ゲート Caddy はスニペット `(upstream_retry)` を各 `reverse_proxy` / `forward_auth` で import。
4. **loopback 専用の health エンドポイント**（`:14490` 入口 / `:14491` ゲート、`/__health`）と
   compose healthcheck。`watchdog.sh` の健全判定にも追加し、待受消失を検知できるようにした。
5. **`start-gate-stack.sh`** の最後に `gate-reload.sh --all` を実行。
   Caddyfile だけの変更なら再作成せずに反映される。
6. 入口 Caddy に json-file のログ上限（10MB × 3）を設定。

## 検証（実測）

| 試験 | 結果 |
| --- | --- |
| 設定検証（validate） | 入口・ゲートとも `Valid configuration` |
| reload 中の連続 probe（100ms × 120） | **302 が 120/120、接続拒否 0** |
| ゲート Caddy を 6 秒停止 → 再開 | クライアントは **6.27 秒待って 302**。502 なし |
| 再作成時（対策前） | 約 8.7 秒の接続拒否 |
| 外部 3 ホスト | app 302 / id 200 / code 302 |

## 残存リスク

- イメージ更新や compose 定義（環境変数を含む）の変更は今も再作成を伴い、**約 8–9 秒の停止**が残る。
  設定だけの変更は `scripts/gate-reload.sh` を使うこと。更新は停止を許容できる時間帯に行う。
- `lb_try_duration` は接続失敗時の再試行であり、上流が応答を返し始めた後の再送はしない。
  長時間の停止では従来どおり 502（入口・ゲートの `handle_errors` が案内ページを返す）。

## 再発防止（検出）

2026-12-02 23:08:38–23:10:06 JST に、別セッションの停止・再作成で `:14446` が 88 秒停止し、
watchdog（2 分間隔）の走査隙間に入って検出できなかった。検出を 2 系統追加した。

| 仕組み | 単位 | 内容 |
| --- | --- | --- |
| `scripts/gate-guard.sh` + `dsh-gate-guard.timer` | 15 秒 | 14443/14445/14446 の LISTEN と、入口/ゲート Caddy・oauth2-proxy×2・Pocket ID・DSH・opencode を**応答時間の予算付き**で判定。`DOWN`（接続拒否）と `HANG`（接続は受けるが応答しない）・`SLOW`・`BAD` を区別し、連続 3 回（約 45 秒）で 1 回通知 |
| `scripts/gate-events-watch.sh` + `dsh-gate-events.service` | 常駐 | `docker events` を購読し、ゲート 3 プロジェクトの create/start/die/destroy を `docs/gate-events.log` に記録。die/kill/destroy/stop で通知 |
| `scripts/watchdog.sh` | 2 分 | 異常時は**失敗したコンポーネントだけ**を再起動（gate Caddy / oauth2-proxy / Pocket ID / agentrouter）。入口 Caddy 自体が落ちている場合のみスタック再起動。opencode は自動再起動せず通知のみ |

- ハングの切り分け: `curl -w '%{http_code} %{time_connect}'`。`time_connect>0` かつ `code=000` は「受けたが返さない」＝ハング。
- Caddy 側は `transport http { response_header_timeout 30s }` により、上流のハングを
  Cloudflare の 100 秒待ち（524）ではなく 30 秒で 502（案内ページ）に変換する。

- どちらも**復旧はしない**（watchdog の役割を侵さない）。停止が意図した操作かの判断材料を残す。
- ログ: `docs/gate-guard.log`（状態遷移と ALERT）/ `docs/gate-events.log`（ライフサイクル）。
- 通知は `~/.local/bin/dsh-notify.sh`（同一タイトル 30 分のクールダウン）。
- `gate-guard` は試験用に `GATE_GUARD_PORTS` / `GATE_GUARD_HEALTH` / `GATE_GUARD_STATE_DIR` /
  `GATE_GUARD_LOG` / `GATE_GUARD_NOTIFY` を環境変数で差し替えられる（実機を止めずに検証済み）。

## 関連

- [502 インシデント（agentrouter 停止）](incident-502-agentrouter-2026-11-22.md)
- `../login-entry/Caddyfile.login` / `../trial/caddy/Caddyfile.gate`
- `../scripts/gate-reload.sh` / `../scripts/start-gate-stack.sh` / `../scripts/watchdog.sh`
- `../scripts/gate-guard.sh` / `../scripts/gate-events-watch.sh` / `../systemd/dsh-gate-*.{service,timer}`
