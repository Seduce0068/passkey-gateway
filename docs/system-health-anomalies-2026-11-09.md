# システム健康 anomalies（2026-11-09 03:20）

24時間のjournalを走査して検出。健康点検に一部を常時チェックとして追加済み。

## 1. [中] HDD `/dev/sda` に未読（pending）セクター8件

- デバイス: **TOSHIBA DT01ACA100 931.5G**（`/dev/sda`, `sda1`は**未マウント**）
- `sda1` は **NTFS / ラベル「新加卷」**（旧Windowsデータディスクの可能性）。fstab登録なし。
- smartd: 「Device: /dev/sda [SAT], 8 Currently unreadable (pending) sectors」が24hで51回
- 意味: 読み出し不能セクターが8つ存在（代替処理待ち）。**劣化のサイン**。
- 影響: 現在sda1は未使用のため直ちの実害なし。ただし使い続ける場合はリスク。
- 対応（要root）:

  ```bash
  sudo /usr/sbin/smartctl -a /dev/sda        # SMART全体（Reallocated/Pending/Uncorrectable, 温度, 時間）
  sudo /usr/sbin/smartctl -t long /dev/sda   # 時間があるとき（数時間）
  ```

  - 重要データを置かない。書き込み・再フォーマットで pending が解消する場合もあるが、
    Reallocated が増えるなら**交換**を検討。
- 常時監視: 健康点検に `disk pending sectors` を追加（WARNで通知）。

## 2. [中] 起動時更新が失敗（Warp aptリポジトリの署名）

- `system-all-update-boot.service`: `ExecMainStatus=1`（2026-11-08 19:00）。
- 原因: `https://releases.warp.dev/linux/deb/` の **Release.gpg 取得/公開鍵エラー**で
  `apt update` が非0終了 → ラッパーが「Some update tasks failed」でexit 1。
- 実際の更新: 他リポジトリは処理済み、アップグレード0件（Warpは導入済み `0.2026.10.21...`）。
- 原因詳細: 鍵ファイル自体は無期限だが、**署名鍵がローテーション済み**。
  リポジトリのReleaseは新鍵 `D272B58E4BF4EA3E7CB958A55AC01A19A09FA9A6` で署名されており、
  ローカルkeyring（`7FF7AB39D60F803F`系）に**新鍵がない**（`gpgv`で「公開鍵がありません」）。
  旧鍵は`EXPKEYSIG 31F4254AFE49E02E`。
  公式手順（Warp docs「Linux: Refreshing the package signing key」）:

  ```bash
  curl -fsSL https://releases.warp.dev/linux/keys/warp.asc | gpg --dearmor | \
    sudo tee /etc/apt/trusted.gpg.d/warpdotdev.gpg > /dev/null
  sudo apt update && sudo apt install warp-terminal
  ```

  不要なら `/etc/apt/sources.list.d/warpdotdev.sources` を無効化。
- 常時監視: 健康点検に `boot update`（ExecMainStatus≠0でWARN）を追加。

## 3. [履歴・解消済み] watchdog失敗

- 2026-11-08 16:35〜16:44 に6回失敗（gate移行作業中の停止に起因）。18:31に自動復旧（1s）。
- 現在は正常（健康点検・watchdogログともOK）。対応不要。

## 4. [低] その他

- failed user units: `app-nvidia-settings-autostart`, `obex.service`（GUI/Bluetoothの cosmetic 失敗）
- `amd_pstate: min_freq(0)...` カーネル警告（既知の無害なquirk）
- flatpak/flathub のタイムアウト（一時的なネットワーク）
- `pam_howdy` glob警告、KDE powerdevilのi2c権限警告（無害）
- 温度警告21件はjournal文字列の誤検知（実際の過熱イベントなし）
- **NVMeのエラーカウントが9358→9360に増加**（smartd記録）。`sudo /usr/sbin/smartctl -a /dev/nvme0` で
  Media and Data Integrity Errors を確認推奨。カーネルI/Oエラーは24hで0件。
- smartdの通知ランナー失敗（MTAなし）: 通知は届かないが、健康点検が代替。

## 現在の健康点検

`SUMMARY: warn=2 fail=0`（上記1・2をWARNとして検知）。要対応は1と2。
