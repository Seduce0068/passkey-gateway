---
type: Report
title: "自宅 Kubuntu のインターネット接続不安定 調査レポート"
description: "DSH 負荷とスマホ接続の関係を追記・訂正した調査結果と次の一手"
tags:
  - network
  - docomo-home-5g
  - tailscale
  - dns
  - mtu
  - ufw
  - wifi
generated:
  by: "hy4-flash-free"
  at: "2026-11-21T17:27:20+09:00"
verified:
  by: "hy4-flash-free"
  at: "2026-11-21T17:27:20+09:00"
status: "review"
---

## 調査の概要

2026-11-21 15:55 頃、ユーザーからインターネット接続が不安定だとの
申告があった。16:56 に「PC で DSH を回しまくっているとき、スマホ
からのインターネット接続が悪い」との補足があったため、両者の関係を
追加で調べた。

DSH サーバ側は遅延源ではなかった。Web GUI、パスキーゲート、API の
応答は 1〜16ms で、load 21・swap 54GiB の高負荷下でも 10〜13ms を
維持した。PC の上りは 1.6〜4.2Mbps で、帯域を食い潰す水準ではない。

遅延は特定の Wi-Fi クライアントに現れた。有線ゲートウェイは平均
1.0ms・mdev 0.3ms で安定していたが、スマホ .191 は平均 40〜45ms、
別端末 .179 は平均 85〜101ms と揺れた。一方、同じ Wi-Fi の
.163/.101/.120 は平均 8ms 前後で安定していた。

1 秒間隔の TCP connect では 25〜126ms かかったが、バーストでは
4〜7ms に低下した。このことから、特定クライアントが省電力状態から
目覚めるたびに遅延が出るパターンと整合する。ただし 802.11 の
省電力機構自体は一次情報を取得できておらず、断定は避ける。

ユーザーが DSH と結び付けたのは相関である。DSH のプロセスは
14〜16 時間連続稼働で、エージェント数が増えた前後もジッターは
続いた。DSH を止める A/B テストは行っていないため、因果関係は
未確認である。

## 調査範囲と除外範囲

2 回の調査を行った。1 回目は 15:55 から 16:27、2 回目は 16:56 から
17:20 までで、swarm-research の制限プロファイルで合計 22 の
エージェントを起動した。

設定変更、サービス再起動、プロセス終了、ルーターの操作、スマートフォン
実機での計測は行わなかった。root 権限が必要な iptables、nft、
conntrack、UFW のユーザールール、AdGuard Home の設定とクエリログは
読み取れなかった。パスキー認証の試行は途中で中止した。

## 確認できた事実

- NIC とリンク層は健全である。enp4s0 のエラーは 0、link down/up は
  直近 24 時間になく、DHCP リース更新は 1 日 2 回程度だった。
- ゲートウェイへの ping は 0% ロス・平均 1.0ms・mdev 0.3ms で
  安定していた。PC は有線接続で Wi-Fi アダプタを持たない。
- DSH Web GUI は tailnet 経由で HTTP 302、ttfb 10〜17ms だった。
  dsh-web(:3080) と agentrouter(:3081) は 1〜4ms、Pocket ID(:8443) は
  11〜16ms で、パスキーゲートのリダイレクトも遅延源ではない。
- 同時計測で、有線ゲートウェイは平均 0.84ms・mdev 0.33ms だったの
  に対し、Wi-Fi 端末 .179 は平均 88.8ms・mdev 43.6ms・loss 0 だった。
- Wi-Fi 端末ごとに差が大きい。スマホ .191 は平均 40〜45ms、
  .179 は平均 85〜101ms、.156 は平均 14〜16ms と揺れる一方、
  .163/.101/.120 は平均 7.7〜8.6ms・mdev 2.0〜4.2ms で安定した。
- 1 秒間隔の TCP connect は .179 で 25〜126ms だったが、
  バーストでは 4〜7ms に低下した。ICMP だけが遅いわけではない。
- DSH の高負荷プロセスは dev-web.ts --poll（CPU 32.5%）、
  tsc --watch fixedPollingInterval（16.9%）、dsh agentrouter（10.3%、
  メモリ約 3.2GB）で、いずれも 14〜16 時間の同一プロセスである。
- swap 使用 54.8GiB の主因は Firefox 群と adguard-cli で、
  watcher 3 つは約 6% にすぎない。watcher は外部 ESTAB ソケットを
  持たず、送信は dsh agentrouter のみだった。
- PC の AdGuard CLI は DNS フィルタリングが無効（listen_port: -1）で、
  192.168.128.100 は ARP FAILED だった。スマホの DNS が PC に
  依存しているという証拠はない。
- 上流ジッターは実在する。MTR のホップ 2 は初回平均 399ms、
  再計測では 47ms と変動した。ただし今回の Wi-Fi ジッターを
  説明するものではない。
- 17:26 の再計測でも同じ傾向が続いた。ゲートウェイは平均 0.96ms、
  .163 は 8.1ms だったのに対し、.191 は 42.1ms、.179 は 111.2ms
  （最大 476ms）だった。
- ルーターの未認証 GET で SSID A が HR02a-E8D1B2、SSID B が
  HR02b-E8D1B3 と読めた。いずれも有効だが、接尾辞 a/b は
  バンドを示す根拠にならない。バンドと DTIM 値は未確認である。

## 断定を避けた事柄

| 仮説 | 判定 | 根拠 |
| --- | --- | --- |
| NIC やケーブルの故障 | 除外 | エラー 0、link down/up なし |
| DSH サーバ側の遅延 | 除外 | GUI/ゲート/API は 1〜16ms |
| PC の上り帯域不足 | 除外 | 1.6〜4.2Mbps、エラー 0 |
| PC 側の ARP 処理 | 除外 | ping 開始時の 1 回のみ |
| watchdog による adguard-cli 再起動 | 除外 | 直近 24 時間で 0 回 |
| IPv6 MagicDNS の到達不能 | 除外 | NOERROR、IPv4 と同程度 |
| DoH や暗号化層の遅延 | 除外 | systemd-resolved では未設定 |
| ブラウザの QUIC の全ての遮断 | 除外 | 対象は adguard-cli 自身 |
| conntrack の枯渇 | 除外 | 341〜471 / 262144 |
| スマホ固有の Wi-Fi 障害 | 除外 | 別端末 .179 の方が悪い |
| Wi-Fi 全区間の一様な劣化 | 除外 | 安定端末が複数ある |
| PC の DSH 負荷が原因 | 格下げ | A/B 未実施、相関のみ |
| ドコモ上流ジッターが主因 | 格下げ | Wi-Fi 区間と同時比較で矛盾 |
| 省電力状態の関与 | 未確認 | 一次情報なし、A/B で示唆のみ |

## 主張と根拠

1. DSH 応答は高速である。GUI は 10〜17ms、dsh-web と agentrouter は
   1〜4ms、Pocket ID は 11〜16ms だった。出典は 2026-11-21 17:04
   から 17:07 の curl 計測。
2. 遅延は AP とクライアントの区間に局在する。PC は有線で、
   ゲートウェイは 1.0ms なのに Wi-Fi 端末は 40〜101ms だった。
   Wi-Fi 全体でもスマホ固有でもなく、端末ごとに差があった。
3. 目覚め状態が関与する示唆がある。1 秒間隔の TCP connect は
   25〜126ms だがバーストは 4〜7ms だった。Linux Wireless の公式
   ドキュメントは、AP が省電力 STA のフレームをバッファし、
   TIM/DTIM ビーコンで STA がリッスンする時点で配送すると記す。
   beacon 間隔は典型的に 102.4ms、Cisco の設定ガイドでは
   DTIM=2 なら毎秒 5 回の配送となる。観測値はこの数量級と
   整合するが、実機の DTIM 値は未確認で因果は断定しない。
4. DSH との因果は未確認である。DSH プロセスは 14〜16 時間の
   同一プロセスで、エージェント増加後もジッターは続いた。
   DSH を止める A/B テストは行っていない。
5. 上流ジッターと Wi-Fi ジッターは併存し得る。ただし前回レポートの
   「上流が主因」という記述は、今回の同時比較と矛盾するため削除した。

## 次の一手

設定変更、プロセス停止、実機操作はすべてユーザーの確認が必要である。
今回の調査では行っていない。

1. ユーザーへの状況確認を行う。接続種別、遅いアプリ、時間帯、
   SSID とバンド、他端末の状況を尋ねる。期待値は高く、
   実操作は不要である。
2. Wi-Fi 側の切り分けを行う。5/6GHz 固定、Wi-Fi スリープ設定の
   確認、2.4GHz との比較が候補である。期待値は高いが、
   端末側とルーター側の設定変更を伴うため確認が必要である。
3. 有線 PC または別の既知良好回線で比較する。スマホのテザリングは
   比較元に適さない。期待値は中から高で、実機操作には確認が要る。
4. 上流ジッターと DNS 遅延の継続計測を行う。読み取りのみで、
   期待値は中程度、ユーザー確認は不要である。
5. DSH watcher の一時停止 A/B は最下位である。ホットリロードが
   止まる上、DSH 応答は高速で期待値は低いからである。

前回レポートの `tailscale set --accept-dns=false` は提案から除外する。
Split DNS の `ts.net. → 199.247.155.53` が消え、tailnet 名解決が
壊れるリスクがある。MTU 1472 戻しも、導入意図が未確認で
スマホ側の遅延とは独立経路のため保留する。

## 追加確認が必要な事柄

- スマホは Wi-Fi とモバイル回線のどちらを使っていたか。
- 遅いのはどのアプリか。Edge、DSH GUI、動画など。
- 症状の時間帯と、他端末でも起きるか。
- 使用 SSID（HR02a か HR02b か）、バンド（2.4/5/6GHz）、
  DTIM 値、Wi-Fi スリープ設定。
- DSH watcher を止める A/B テスト（ホットリロード停止）の承諾。

## 参考資料

- Tailscale DNS と resolv.conf: <https://tailscale.com/docs/reference/faq/dns-resolv-conf.md>
- Tailscale netcheck: <https://tailscale.com/docs/reference/tailscale-cli.md>
- netfilter conntrack sysctl:
  <https://docs.kernel.org/networking/nf_conntrack-sysctl.html>
- JPNIC RDAP 240a::/25:
  <https://jpnic.rdap.apnic.net/ip/2001:db8:1f00:a0::1>
- JPNIC RDAP AS9605: <https://jpnic.rdap.apnic.net/autnum/9605>
- Linux Wireless Power savings:
  <https://wireless.docs.kernel.org/en/latest/en/developers/documentation/ieee80211/power-savings.html>
- Linux Wireless Dynamic power save:
  <https://wireless.docs.kernel.org/en/latest/en/users/documentation/dynamic-power-save.html>
- Cisco 802.11 power management:
  <https://learn.microsoft.com/en-us/previous-versions/windows/hardware/wireless/802-11-power-management>
- Cisco DTIM period:
  <https://www.cisco.com/c/en/us/td/docs/wireless/controller/8-7/config-guide/b_cg87/m_per_wlan_wireless_settings.html>
- ローカル資料: passkey-gateway/docs/open-questions.md:62
