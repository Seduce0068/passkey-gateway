---
type: Runbook
title: "トークン自動付与が2日間届いていなかった件（2026-12-01）"
description: "mv による原子的置換が Caddy の bind mount の inode を固定し、新しい起動トークンが反映されないまま古いトークンを配っていた障害の記録と修正"
tags:
  - passkey
  - dsh
  - incident
generated:
  by: dsh-agent
  at: "2026-12-01T21:45:00+09:00"
verified:
  by: dsh-agent
  at: "2026-12-01T21:44:00+09:00"
status: stable
---

## 症状

DSH の Web GUI が「Connect to this Host」画面になることがあり、
リロードすると通る、という不安定な挙動が続いていた。

## 原因

`dsh-token-export.sh` がトークンを `mktemp` + `mv -f` で置換していた。
`mv` は**新しい inode を作る**。一方 Caddy コンテナは
`./caddy/dsh-token.txt` を bind mount しており、bind mount は
**コンテナ起動時に解決した inode を固定する**。
そのためホスト側でファイルを差し替えても、コンテナは古い inode を読み続けた。

実測した証拠（値は出さない）:

| | inode | mtime | sha256 先頭 |
| --- | --- | --- | --- |
| ホスト | 18768155 | 2026-12-01 21:38 | `4e9f57c7be04d537` |
| コンテナ | 18771375 | **2026-11-29 15:33** | `ac7e20da50704e23` |

コンテナは**2日前のトークン**を配り続けていた。
DSH は再起動のたびに新しいトークンを発行するので、
新しいブラウザセッションは必ず拒否される。既に Cookie を持っている
ブラウザだけが動くため「リロードすると通る」ように見えていた。

## 修正

1. `scripts/dsh-token-export.sh` を**同一 inode への上書き**に変更した。
   `mktemp` + `mv` をやめ、検証済みの値で既存ファイルを truncate + write する。
   値は約 40 バイトなので、切り詰めと書き込みの間隙は無視できる。
   ファイルが存在しない場合は bind mount と噛み合わないため、
   勝手に作らずエラーで止める。
   `chmod` の失敗も黙って続行せず警告する。
2. Caddy を再作成して bind mount を解決し直した。

```sh
cd passkey-gateway/trial
docker compose -p dsh-passkey-trial --project-directory "$PWD" \
  -f "$PWD/compose.trial.yaml" -f "$PWD/compose.trial.override.yaml" \
  up -d --force-recreate --no-deps caddy
```

`-f` は `--project-directory` ではなく**カレントディレクトリ基準**で解決されるため、
上のように絶対パスを渡すか、`trial/` に移動してから実行する。

## 検証

| 項目 | 結果 |
| --- | --- |
| スクリプト再実行後の inode | 18768155（変化なし） |
| ホストとコンテナの inode | 一致（18768155） |
| ホストとコンテナの sha256 | 一致（`4e9f57c7be04…`） |
| `:8443` | 200 |
| `:8445` | 302（パスキーへリダイレクト＝正常） |
| `:8446` | 302 |
| `:3081` に公開トークンを付けて要求 | **303（受理）** |
| `:3081` にトークン無しで要求 | 401（対照） |

`:3080` に同じトークンを付けても 401 になるが、これは `dsh-web` が
別のトークンを持つためで問題ない。ゲートが使うのは `:3081` 側である。

## 教訓

**bind mount されたファイルは rename で更新してはいけない。**
コンテナは inode を固定するので、置換は「見えない更新」になる。
同じ問題は設定ファイルのホットリロード全般に当てはまる。
再作成を避けたいなら、ファイルではなく**ディレクトリを mount** する。
