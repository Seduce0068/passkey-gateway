---
type: Runbook
title: "DSH 起動トークンの配布を 10 秒周期に短縮し、抽出を堅牢化した記録"
description: "パスキーゲート通過後も稀に出る「Connect to this Host」画面の原因と、トークン配布の鮮度・検証・原子的更新の修正"
tags:
  - dsh
  - passkey
  - caddy
  - systemd
generated:
  by: dsh-agent
  at: "2026-11-30T00:40:00+09:00"
verified:
  by: dsh-agent
  at: "2026-11-30T00:36:00+09:00"
status: stable
---

## 症状

パスキー認証を通過したブラウザでも、稀に DSH の
「Connect to this Host」画面が出る。リロードすると通る。

## 原因

あの画面はパスキーゲートではなく `@deepseek-ai/dsh-client-remote-connection`
が出す DSH 側の UI である。パスキーゲートは正常に機能していた。

`:8445` の `/` は次の順で処理される（`Caddyfile.staging`）。

1. `forward_auth 127.0.0.1:14181`（oauth2-proxy）。未認証は 302 で sign_in
2. 通ったら `rewrite ?token={file./etc/caddy/dsh-token.txt}` でトークン付与
3. DSH がトークンを検証し 303 + Set-Cookie → Caddy が `/gate-done` に付け替え

`dsh-token.txt` の更新が遅れると、**手順 2 で古いトークンが入り、
手順 3 で DSH が拒否**して Connect 画面になる。リロードで
ファイルが更新されていれば通る、という挙動になる。

## 実測した事実

- `curl :8445/`（Cookie 無し）→ `302 /oauth2/sign_in`
- `curl :14181/oauth2/auth`（Cookie 無し）→ `401`
- つまりゲートに抜けは無い。通過済みブラウザだけが DSH に届く

旧設定のウィンドウは最悪 70 秒だった
（`OnUnitActiveSec=60s` + `AccuracySec=10s`、再起動契機の実行は無し）。

## 修正

### 抽出スクリプトの分離と検証

`passkey-gateway/scripts/dsh-token-export.sh` を新設し、
ユニットのインライン `bash -c` を置き換えた。

- `journalctl --user -u dsh-web-agentrouter --grep 'dsh web:' -n 1`
  で最新行のみを取る（全走査しない）
- 抽出値が空、URL-safe 文字以外を含む、16 文字未満なら**書かずに前の値を残す**
- `mktemp` → `mv` で原子的に差し替え、mode 640
- トークン本体は出力せず、長さと sha256 の先頭 12 文字だけをログに出す

### 周期と再起動契機

- タイマー: `OnUnitActiveSec=10s`、`AccuracySec=1s`、`OnBootSec=15s`
- サービス: `PartOf=dsh-web-agentrouter.service` を追加し、
  再起動時に一度走らせる。ただし起動ログ行はサービス起動より
  少し後に出るため、この即時実行だけでは新しい値を拾えないことがある。
  実際に値を更新するのは 10 秒タイマー側で、即時実行は
  「1 周期ぶん古いファイルを残さない」ための補助と位置づける

## 検証

| 項目 | 結果 |
| --- | --- |
| スクリプト構文 / shellcheck | 通過 |
| 不正値の混入 → 復旧 | 元のトークンに戻ることを確認 |
| 対象ユニット不在 → 保持 | 前の値を維持することを確認 |
| 同一ユニット2行 → 最新を選択 | 2 行目を選ぶことを確認 |
| タイマー周期 | 約10秒（実測 00:34:21 / 32 / 42 / 52 / 00:35:03 / 14） |
| CPU 使用 | 累計 38 ms（無視できる） |
| トークン一致 | 修正前後で sha256 先頭が同一（`ac7e20da5070`） |

## 残る限界

パスキーゲートが唯一の境界であることに変わりはない。一度通れば
DSH はトークン自動付与で二度目を尋ねない。`dsh-token.txt` は
ディスク上のベアラ資格情報であり、`trial/caddy/` の権限管理に依存する。

ユニットのバックアップは
`~/.config/systemd/user/dsh-token-export.{service,timer}.bak-20261130-003318`。
