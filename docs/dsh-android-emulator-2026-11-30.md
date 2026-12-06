---
type: Runbook
title: "DSH Web の Android エミュレータ検証環境"
description: "実機を使わずに DSH Web GUI を操作確認するための AVD 起動手順、安定化の設定、モバイル描画の計測方法"
tags:
  - dsh
  - android
  - emulator
  - dogfooding
generated:
  by: dsh-agent
  at: "2026-11-30T00:20:00+09:00"
verified:
  by: dsh-agent
  at: "2026-11-30T00:21:00+09:00"
status: stable
---

## 目的

Android 実機を占有せずに DSH Web GUI のモバイル表示を確認する。
パスキーログインは AVD の userdata に残るため、初回だけユーザーが操作すれば
以降は起動して URL を開くだけで使える。

## 前提

- `/dev/kvm` が読める（無いと実用速度にならない）
- SDK: `/home/<user>/.local/share/android-sdk`（`ANDROID_SDK_ROOT` で上書き可）
- AVD: `orb_api36`（`system-images/android-36/google_apis/x86_64`）
- Chrome: `com.android.chrome`（AVD に同梱）
- `scrcpy`（任意。ウィンドウを出さない運用で GUI を操作する場合）

## 起動

```sh
passkey-gateway/scripts/emulator-dsh.sh
```

`--status` はユニット・AVD・接続中デバイスの一覧、`--stop` は停止。

## 安定化のために変えた設定

初期状態の AVD は数分で落ちた。原因は2つで、両方 `config.ini` で解消した。

| 症状 | 原因 | 対処 |
| --- | --- | --- |
| 数分で SIGSEGV | ホスト側 `swiftshader_indirect` の Vulkan 経路 | `-gpu guest` へ変更 |
| ログインが毎回消える | `dataPartition.path=<temp>` で一時ファイル | `userdata-qemu.img` へ変更 |
| メモリ不足気味 | `hw.ramSize=2G` | `4G` に変更 |

`config.ini` のバックアップは同ディレクトリの `config.ini.bak-*` に残している。

## プロセスの生存

`nohup` + `setsid` の単純なデタッチでは、呼び出し元シェルの終了とともに
エミュレータが落ちた。`systemd-run --user --unit=dsh-android-emulator --collect`
でユーザーユニットとして起動すると生存する。ログは
`journalctl --user -u dsh-android-emulator` で読む。

## 初回ログイン

初回は DSH の "Connect to this Host" 画面が出る。実機（サインイン済み）から
"Pair this device" → "Request to pair" でペアリングするか、
Settings → Remote connection のリンクを貼り付ける。

一度ログインすれば userdata に残る。**`-wipe-data` を付けると消える。**

## モバイル描画の計測

```sh
adb -s emulator-5554 shell 'screenrecord --time-limit 5 /sdcard/probe.mp4' &
sleep 1 && adb -s emulator-5554 shell 'input tap <x> <y>'
adb -s emulator-5554 pull /sdcard/probe.mp4 /tmp/probe.mp4
ffmpeg -i /tmp/probe.mp4 -vf fps=10 /tmp/frames/f_%03d.png
```

`adb shell input tap` 自体に遅れがあるため、タップ時刻は記録開始からの
相対位置で近似する。`getevent` は `/dev/input` が root 所有で読めない。

描画コストの切り分けは `dumpsys gfxinfo <package>` の
`50th/90th percentile` と `High input latency` を見る。
2026-11-29 の実測（Edge / S26 Ultra）は 50th 5ms・90th 9ms で描画自体は速く、
`High input latency` が 26,626 件だった。待ちは描画ではなく入力処理側にある。

## 罠

- `pkill -f <pattern>` / `pgrep -f <pattern>` は**自分のコマンドラインにも一致**する。
  シェルの `bash -c` 引数に同じ文字列が入るため、自滅する。
  `qemu-syste[m]` のように文字クラスで切るか、PID を明示して `kill` する。
- `adb devices` が突然空になるのは adb デーモン再起動のことがある。
  TCP 接続の実機は `adb connect <addr>` で繋ぎ直す。

## 関連する変更

モバイルのドロワー開閉が遅いという指摘に対し、
`--ds-transition-duration-slow` を `0.3s` から `0.12s` へ短縮した
（fork `a7231cee4c`、2026-11-30 導入）。このトークンは
AppFrame の `grid-template-columns` / ドロワーの `transform` /
マスクの `opacity` / SidebarRoot の `width` が共有する。

`--dsw-mask-blur` は `none` のため `backdrop-filter` は原因ではない。
