---
type: Runbook
title: "smartd の未読セクター警告の切り分け（2026-12-01）"
description: "ヘルスレポートが /dev/sda と誤記していた警告を調査し、実際は /dev/sdb の 8 セクターであることと利用状況を確定した記録"
tags:
  - ops
  - hardware
  - smart
generated:
  by: dsh-agent
  at: "2026-12-01T17:05:00+09:00"
verified:
  by: dsh-agent
  at: "2026-12-01T17:03:00+09:00"
status: stable
---

## 症状

ヘルスレポートが `disk pending sectors WARN (smartd alerts=48 (check /dev/sda))`
を出していた。48 件という数字から複数ディスクの異常を疑ったが、実態は違った。

## 判明した事実

### 警告は 1 種類のメッセージの繰り返し

```text
Device: /dev/sdb [SAT], 8 Currently unreadable (pending) sectors
```

24 時間で 48 行あったが、**ユニークなメッセージは 1 種類**である。
smartd が約 30 分ごとに同じ状態を再通知しているだけで、
48 個の異常ではない。

### デバイス名の誤り

| デバイス | 実体 | 状態 |
| --- | --- | --- |
| `/dev/sdb` | TOSHIBA DT01ACA100 931.5 GB | **8 個の未読セクター** |
| `/dev/sda` | BUFFALO 447 GB（USB SSD） | 問題なし。`/mnt/timeshift` の実体 |
| `nvme0n1` | Samsung 970 EVO Plus 1 TB | システムディスク。問題なし |
| `/dev/sdc` | USB フラッシュ 28.9 GB | 問題なし |

ヘルスレポートは `(check /dev/sda)` と固定文字列で書いていたため、
**バックアップ先の正常なディスクを疑わせる**表示になっていた。

### 温度は正常

`Temperature_Celsius` の raw 値は 181〜193 で推移しており、
10 分の 1 スケールで 18〜19 ℃ にあたる。冷却は問題ない。

### sdb は現在使われていない

- パーティション: `sdb1` 931.5 GB、NTFS、ラベル「新加卷」
- **マウントされていない**
- `/etc/fstab` に記載なし

つまり現時点でこのディスクへの読み書きは発生しておらず、
即座にデータを失う経路はない。ただし NTFS のデータは残っている。

## 修正

`scripts/health-report.sh` の検出を次のように変えた。

1. 固定文字列 `/dev/sda` をやめ、**ログに書かれたデバイス名をそのまま出す**
2. 生の行数ではなく**デバイスと件数の組をユニーク化**して数える

```sh
journalctl -t smartd --since '24 hours ago' --no-pager -o cat \
  | sed -nE \
    's|^Device: (/dev/[a-z0-9]+).*, ([0-9]+) Currently unreadable.*|\1(\2)|p' \
  | sort -u | paste -sd, -
```

表示は `WARN (/dev/sdb(8))` になり、48 という誤解を招く数字は消えた。

## 推奨する扱い

1. **sdb をマウントして書き込む前に、NTFS のデータを退避する。**
   未読セクターは該当箇所の読み出し失敗を意味し、書き込みで
   リマップが試みられると内容を失う可能性がある。
2. `8` が増えるか監視する。増加は劣化進行の指標になる。
3. 交換を急ぐ必要はない（未使用・温度正常）。ただし長期保管先としては
   信頼しない。
4. `smartctl -a /dev/sdb` の詳細（再割当セクター数、自己診断履歴）は
   root が必要なため今回は取得していない。判断を精密化するなら
   `agent-sudo.sh` 経由で一度取得する。
