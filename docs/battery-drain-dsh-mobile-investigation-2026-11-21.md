---
type: Report
title: "スマホから DSH 利用時のバッテリー消費 調査レポート"
description: "WebSocket の常時接続と 2 秒 Ping を最有力候補として、コードと一次情報から整理した調査結果"
tags:
  - battery
  - mobile
  - dsh
  - websocket
  - sse
generated:
  by: "hy4-flash-free"
  at: "2026-11-21T21:21:32+09:00"
verified:
  by: "hy4-flash-free"
  at: "2026-11-21T21:21:32+09:00"
status: "review"
---

## 調査の概要

2026-11-21 に、Galaxy S26 Ultra（Android 16 / Microsoft Edge Stable）から
DSH Web GUI を使うとバッテリーの減りが早いとの申告を受けた。

調査は swarm-research の hybrid（ローカル実装と外部一次情報）で行った。
制限プロファイルは同時起動上限 5・深度 1 で、実際の子エージェント起動数は 12。
R1 から R5 を実行し、R4 は別エージェントで出典の反証を行った。

対象外としたのは、実機での消費電力計測、DSH を止める A/B テスト、
ルーター操作、認証情報を含む設定ファイルの読み取りである。
いずれも実機操作または権限が必要で、今回は実施していない。

## 結論

コード上の構造とブラウザの一次情報を突き合わせると、最も整合する仮説は
「セッション中に張られる WebSocket と 2 秒ごとの Ping により、タブが
非表示でもブラウザと無線が目覚め続ける」というものである。
実機の消費電力は計測していないため、因果関係は未確認である。

候補の優先順位は次のとおり。

1. `/api/remote.mux` の WebSocket とホスト側の 2 秒 Ping（最有力）。
2. HMR の `/plugins/events` SSE 常時購読（有力、副次）。
3. 通知ポーリング（既定 10 分。影響は小さいと推定）。
4. 端末側の Wi-Fi 省電力と Edge のタブ抑制なし（条件要因、因果未確認）。

## 確認できた事実

### WebSocket が通常セッションで使われる

- 接続先はページと同一オリジンの `/api/remote.mux` で、
  https なら `wss`、http なら `ws` に切り替わる。
  根拠: `dsh-api-gateway/src/stream-protocol.ts:7` の
  `REMOTE_STREAM_MUX_PATH = '/api/remote.mux'`、
  `dsh-client-connection/src/client/socket.ts:61-65`、
  `dsh-api-gateway/src/client/stream-client.ts:506-508`。
- ブラウザのトランスポートは `connection.rpc.open` を省略する。
  その場合 `ClientRemoteService` が `streams.start()` で物理ソケットを確保する。
  つまり CLI 専用の経路ではなく、通常の Web GUI セッションでも張られる。
  根拠: `dsh-client-connection/src/rpc.ts:313` の
  "Browser transports omit this method; API Gateway owns their WebSocket mux."、
  `dsh-api-gateway/src/client/index.ts:170-172` と `:159-162`。
- Ping はホスト側（Node の ws）からブラウザへの control frame である。
  ブラウザ側から Ping を送るコードはなく、`ConnectionWebSocket` にも
  `ping` は存在しない。
  根拠: `dsh-api-gateway/src/stream-server.ts:130-148` の `socket.ping()`、
  `dsh-client-connection/src/client/socket.ts:12-21`。
- Ping 間隔の既定値は 2000ms、未応答は 2 回で terminate する。
  根拠: `dsh-api-gateway/src/index.ts:149` の
  `DEFAULT_WEBSOCKET_HEARTBEAT_INTERVAL_MS = 2_000`、
  `dsh-api-gateway/src/stream-server.ts:42` の `MAX_MISSED_HEARTBEATS = 2`。
- タイマーは最初の upgrade 後に 1 回だけ作られ `unref()` される。
  `clearInterval` は `mux.close()` のときだけである。
  コード上、タブの可視性やアイドル状態で止める条件は存在しない。
  根拠: `dsh-api-gateway/src/stream-server.ts:117-119` と `:130-131`。
- ソケットが閉じるのは、クライアントの effect dispose 時
  （`socket.close(1000, 'disposed')`）、ピアの scope dispose 時
  （`close(1001, 'peer left')`）、および mux 終了時である。
  根拠: `stream-client.ts:235`、`stream-server.ts:463-468`。

### HMR の SSE は常時購読される

- クライアントは `ctx.effect` 内で `new EventSource(EVENTS_ROUTE)` を張り、
  dispose で `source.close()` する。
  根拠: `dsh-client-hmr/src/client/index.ts:83` と `:85`。
- `visibilitychange` / `pagehide` / `beforeunload` のリスナーは
  dsh-client-hmr パッケージ全体を走査しても見当たらない。
  再接続は EventSource のブラウザ既定に委譲されている。
- HMR は既定で有効である。
  根拠: `dsh-web-app/cordis.patch.yml:218` の "always mounted"、
  `dsh-client-hmr/package.json:35` の `"immediately": true`。
- サーバ側に应用型 heartbeat はない。接続時に `: connected` コメントと
  graph のフルスナップショットを 1 回送るだけである。
  根拠: `dsh-client-hmr/src/index.ts:174` と `:176`。
- 同ファイルの 500ms ポールは `node:fs` の `statSync` によるホスト側の
  ファイル監視であり、ブラウザからのネットワーク要求ではない。
  根拠: `dsh-client-hmr/src/index.ts:10`、`:36`、`:149`。
- R1 が引用した `events.ts:2` はコメント行だった。
  実定数は `:44` の `EVENTS_ENDPOINT` と `:50` の `EVENTS_ROUTE` である。

### その他の周期処理

- 通知ポーリングの初期間隔は既定 600,000ms（10 分）で、
  README には "Polling continues in the background." とある。
  ポーラー自体に表示状態の判定はない。
  根拠: `dsh-client-ui-account-notifications/src/config.ts:11`、
  `README.md:25`、`notification-controller.ts:180`。
- ただし表示イベントの送出には `visibilityState` と
  `visibilitychange` による判定がある。R3 の「可視性ゲートなし」は
  ポーラーについてのみ正しく、R4 で修正した。
  根拠: `AccountNotifications.tsx:119` と `:137`。
- 1 秒の UI クロックは、実行中のターンまたはカタログのドロップダウン
  展開時だけ張られ、アイドル時は残らない。
  根拠: `dsh-client-ui-chat/src/client/chat/RunningStatus.tsx:28-31`、
  `dsh-client-ui-subagent/src/client/SubagentHeaderLineage.tsx:252-256`。
- 相対時刻の更新は 1 秒ではなく既定 30 秒で、マウント中は生存する。
  根拠: `dsh-client-ui-schedule/src/client/relative-clock.ts:11` と `:41`。
- Service Worker 登録・push 購読・periodicSync は、走査した範囲の
  DSH アプリ本体に見当たらない（実験用 inspector のベンダーコードを除く）。

### ホスト側の実行状態

- 確認時点で `scripts/dev-web.ts --poll --no-serve`（CPU 32.5%）、
  `tsc -b tsconfig.client.json --watch --watchFile fixedPollingInterval`
  （17.0%）、`vite build --watch` が 18 時間以上継続していた。
- これは PC 側の消費でありスマホのバッテリーそのものではない。
  ただし HMR watcher が実稼働し、リビルド時に SSE イベントが届く
  条件にあることは示している。
- client 側の live inspect は 10 秒タイムアウトで未確認だった。
  GUI の接続が切れている可能性がある。

## 外部一次情報

- MDN Page Visibility API は、WebSocket と WebRTC を使うタブが
  unthrottled であると明記する。SSE への言及は原文になく、
  R4 がソース全文で確認した。
  <https://developer.mozilla.org/en-US/docs/Web/API/Page_Visibility_API>
- WHATWG HTML の SSE 節では、再接続時間が implementation-defined であること、
  メッセージ間でブラウザが省電力のため sleep することを想定する注記がある。
  Living Standard（2026-11-20 更新）。
  <https://html.spec.whatwg.org/multipage/server-sent-events.html>
- Chrome 88 のブログは隠れタブのチェーンタイマーを抑制し
  CPU とバッテリー使用量を減らすと記す（2021-01-18、dated）。
  「毎分 1 回」は Intensive throttling の場合だけで、通常は毎秒である。
  <https://developer.chrome.com/blog/timer-throttling-in-chrome-88>
- Edge の SleepingTabsEnabled ポリシーは Android が "Not supported" で、
  更新日は 2026-05-22 である。
  <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/SleepingTabsEnabled>
- Linux Wireless は、省電力モードの STA が送信機と受信機を切ること、
  beacon 間隔が典型的に 102.4ms であること、dynamic power save の
  既定値が 100ms であることを記す。
  <https://wireless.docs.kernel.org/en/latest/en/developers/documentation/ieee80211/power-savings.html>
- Cisco の設定ガイド（Release 8.7、2020-07-06、dated）は、
  beacon 100ms で DTIM=2 なら毎秒 5 回の配送となる例を示す。
  <https://www.cisco.com/c/en/us/td/docs/wireless/controller/8-7/config-guide/b_cg87/m_per_wlan_wireless_settings.html>
- WICG Page Lifecycle は Draft Community Group Report（2022-06-09、dated）で、
  モバイル Chrome では 5 分以上バックグラウンドのタブが freeze されうるとする。
  <https://wicg.github.io/page-lifecycle/spec.html>

## 断定を避けた事柄

| 仮説 | 判定 | 根拠 |
| --- | --- | --- |
| WebSocket と 2 秒 Ping が主因 | 最有力だが未証明 | コード上は停止条件なし。実機の消費電力と Ping/Pong の観測が未実施 |
| SSE が常時開いたままバッテリーを食う | 推定 | 常時購読と可視性フック不在は確認。SSE が unthrottled かの一次情報なし |
| 通知ポーリングが主因 | 格下げ | 既定 10 分で周期が長い。有効プラグインかどうかも未確認 |
| Wi-Fi 省電力が説明する | 未確認 | 機構は一次情報で確認。実機の DTIM と A/B は未実施 |
| 5G と Tailscale が主因 | 未確認 | 公式の定量資料なし。Tailscale の Android 向け記述も未確認 |
| DSH サーバ側の遅延が原因 | 除外 | 同日の別調査で GUI と API は 1〜16ms。遅延と消費電力は別現象 |

## 推奨される次の一手

設定変更やプロセス停止は行っていない。以下の順で切り分ける。

1. Edge の DevTools で `wss://<host>/api/remote.mux` の 101 Upgraded と
   Ping/Pong フレームを観測する。タブを非表示にした前後で比較する。
   実機操作が必要だが、期待値は高い。
2. `/plugins/events` の SSE がページ生存中ずっと開いているかを Network 面板で確認する。
   期待値は中から高である。
3. Android の Battery Historian または AccuBattery で、DSH ページを開いた場合と
   閉じた場合の消費を比較する。因果を確定するにはこれが必要である。
4. 通知プラグインを無効化するか `notificationPollIntervalMs` を引き上げる。
   効果は小さいと推定されるが、設定変更は比較のあとに検討する。
5. HMR watcher の停止は最下位である。ホットリロードが止まり、
   PC 側の CPU は下がるがスマホ側の常時接続は解消されない。

## 追加確認が必要な事項

- スマホが Wi-Fi とモバイル回線のどちらを使っていたか。
- 消費が早いのは Edge の DSH タブを開いている間か、閉じた後も続くか。
- セッション実行中とアイドル時の差。
- DSH の通知プラグインと Remote stream が実際のプロファイルで有効か。
  client inspect のタイムアウトを解消して再確認する。
- ブラウザがタブ非表示時に WebSocket の Pong を自動返し続けるか。

## 参考資料

- ローカル: `passkey-gateway/docs/network-investigation-2026-11-21.md`
- ローカル: `passkey-gateway/docs/mobile-access.md`
- ローカル: DSH 実装チェックアウト
  `/home/<user>/.npm-global/lib/node_modules/@deepseek-ai/dsh/`
