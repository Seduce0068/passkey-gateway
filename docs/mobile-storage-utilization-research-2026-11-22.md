---
type: Report
title: "スマホ空きストレージ約300GBの有効活用 調査レポート"
description: "空き容量をキャッシュで埋める発想を一次情報とローカル実証から検証し、実効性のある代替手段を整理した調査結果"
tags:
  - mobile
  - storage
  - cache
  - research
generated:
  by: "hy4-flash-free"
  at: "2026-11-22T12:43:42+09:00"
verified:
  by: "hy4-flash-free"
  at: "2026-11-22T12:43:42+09:00"
status: review
---

## 調査の概要

2026年11月22日に、Galaxy S26 Ultra の空きストレージ約300 GB を「キャッシュなどで有効活用したい」という依頼を受けた。調査は swarm-research の
hybrid（ローカル資料と外部一次情報）で行った。制限プロファイルは同時起動上限 5・深度 1 とし、実際の同時起動数は最大 5、累計起動数は 9、停止理由は調査テーマの枯渇である。使用モデルは子エージェントが
`opencode-go`、集約が `hy4-flash-free`。R1 から R5 を並列で実行し、R4 は別エージェントで出典の反証を行った。外部検索は DeepSeek API バックエンドの `web_search` と
`rustxng` が禁止されているため、`web_fetch` と GitHub 検索のみを使った。

対象外としたのは、実機のストレージ計測、消費電力の A/B テスト、キャリア規約の確認、UI の目視確認である。いずれも実機操作または権限が必要で、今回は実施していない。親による一次情報の実在確認は MDN のストレージクォータ記事と
Chromium の `cache_util.cc` に対して行い、子の引用が原文と一致することを確かめた。

## 結論

「空きをキャッシュで埋める」は、手段と目的が入れ替わっている。キャッシュは再利用の見込みと古さに基づいて項目を追い出す仕組みであり、保存バイト数を増やしても再取得回数は減らない。この環境では
2026年11月20日に適用した先描画キャッシュを 11月22日に撤回しており、往復回数も `open()` の解決時刻も変わらなかった。必要なのは追加のキャッシュ領域ではなく、既に見たデータの再取得を減らす経路である。

ただし、キャッシュ自体を否定する調査結果ではない。Android
公式は総ダウンロード量を減らすために積極的なキャッシュを推奨する。ただし内部キャッシュは空き容量が少なくなるとフラッシュされ得る。したがって方針は「手で埋める」ではなく、再利用する見込みのあるデータだけを、失われても再取得できる前提で置くことになる。

300 GB を実質的に使う選択肢は、一次情報で裏付けられる範囲では次の3つに絞られる。

1. 自宅 Wi-Fi でオフラインデータを取得し、月20 GB のモバイル回線を守る。
2. Kubuntu の PC と Syncthing などで差分同期し、作業領域とバックアップ先として使う。
3. Termux と proot-distro の上に開発環境やローカル推論環境を置く。

いずれも初期データの取得は自宅 Wi-Fi で行い、常時小刻みな同期は避ける。ブラウザのキャッシュ容量を手動で拡大する設定は、調査した一次情報には存在しない。

## 確認できた事実

### キャッシュの仕組みと反証

Chromium の `kDefaultCacheSize` は 80 MiB である。ただし実効値は固定ではなく、`PreferredCacheSize` が空き容量に応じて 80%、80 MiB、10%、2.5 倍、1%
を切り替える。非 Windows の `DISK_CACHE` は係数が 4 倍で、上限も 4 倍になる。300 GB 単位でキャッシュを確保する定数や設定は確認できなかった。追い出しの基本方針は LRU で、SQL バックエンドの実装にも
least recently used の記述がある。一方で priority-aware eviction が既定で有効なため、純粋な LRU 固定と言い切るのは避ける。Android と Fuchsia では `simple`
バックエンドが既定で、PC 版 Edge の挙動をそのまま外挿できない。

Web の Cache API は Request と Response の組を永続的に保存する仕組みで、容量確保を目的とする API ではない。Chromium 系ではオリジンあたりのクォータがディスク総量の 60% だが、これは
Cache API 単独ではなく IndexedDB や OPFS などを含むオリジン単位の共通クォータである。クォータは総量を基準にしており、指紋採取対策のため実際にそこまで使えるとは限らない。保存領域が逼迫すると best-effort
のオリジンが LRU で選ばれ、そのオリジンのデータは一部分ではなくまとめて削除される。`navigator.storage.persist()` で永続化したオリジンは対象外である。

Cache API の項目は明示的に更新・削除しない限り更新も失効もしない。ただしこの記述は Cache API に限る。HTTP キャッシュは age と max-age によって fresh から stale
へ状態が変わり、再検証されるため、キャッシュ一般に当てはめるのは誤りである。`localStorage` はオリジンあたり 5 MiB、`sessionStorage` と合算して 10 MiB が現行の記述で、超過時は
`QuotaExceededError` になる。

効果の指標としては、再取得の回避、転送量、キャッシュヒット、応答時刻を併せて見るのが安全である。MDN の `PerformanceResourceTiming.transferSize` はローカルキャッシュから取得した場合に 0
を返すため、ヒット判定に使える。「保存バイト数を指標から除外する」という根拠は取得した一次情報になく、この主張は格下げした。

### この環境の実証

ローカルの検証記録では、11月20日のパッチがビルド済み `lib/client.js` に反映されていなかった。キャッシュシンボルは 0
個で、ファイルの内容はパッチ前のバックアップと一致していた。仮に反映されていても、`refreshList()` はキャッシュで Summaries を埋めた後も無条件に `remote.session.list({})` を呼ぶため往復は
1 回も減らない。`doOpen()` もキャッシュで window を入れた直後に follow のスナップショットで上書きされるため、`open()` が解決する時刻は変わらない。会話本文を `localStorage`
に平文で保存し、TTL・容量上限・LRU が無い点も問題とされた。

11月22日の ADR はこの実装を撤回し、予約済みの `SessionListRequest.cursor` を使った差分取得を推奨方針とした。会話履歴の差分化は protocol 変更を伴うため第二段とされている。上流
`deepseek-ai/deepseek-harness` での実装が必要で、この環境の tsdown は Host 側の `@Remote` デコレータを変換できない。

### 20 GB 回線向けのオフラインデータ

Netflix は Android 端末へのダウンロードとオフライン視聴を公式に案内している。保存先はダウンロードに使った端末で、解約するとダウンロードは削除される。データ使用量を抑えるために Wi-Fi
接続下でのダウンロードを推奨し、広告なしプランは端末あたり最大 100 件の同時アクティブダウンロード、広告付きプランは端末あたり 1 カ月 15 件に制限される。ダウンロードには有効期限があり、画質は SD と HD から選べる。1
時間あたりのデータ量は公式ページに記載がなく、20 GB/月でどれだけ節約できるかの定量は未確認である。

Spotify は Premium でアルバム、プレイリスト、ポッドキャストをダウンロードできる。無料版はポッドキャストのみである。デフォルトでは Wi-Fi
を使ってダウンロードし、モバイルデータでのダウンロードは設定で許可する形になっている。上限は最大 5 台の端末にそれぞれ 10,000 曲で、30 日以上オンライン接続がないとダウンロードが消える。1 GB
以上の空き容量を確保するよう案内している。

Google マップと YouTube については、公式ヘルプのタイトルは取得できたが本文を取得できなかった。オフライン保存の可否、保存先、有効期限、Wi-Fi 設定は未確認のままである。R2 と R5 の双方で複数の URL
を試したが、本文が返らなかった。Google Play の自動更新を「Wi-Fi のみ」に設定する手順はコミュニティ資料に記載があるが、公式本文は取得できていない。

### PC との同期・バックアップ

Syncthing はファイルを 128 KiB から 16 MiB のブロックに分割し、各ブロックの SHA256 を計算してブロックリストの差分だけを転送する。初回は全量転送になるため、自宅 Wi-Fi
で初期同期を終わらせてから差分運用に移行するのが妥当である。全デバイス間の通信は TLS で保護され、ピアは証明書フィンガープリントで検証される。Untrusted Device の暗号化フォルダは XChaCha20-Poly1305 と
AES-SIV、鍵導出は scrypt だが、公式仕様に beta / testing と明記されている。

Android ラッパーの保守状況は転換期にある。公式の `syncthing/syncthing-android` は archived で最終 push が 2024年12月3日、後継の
`researchxxl/syncthing-android`（Syncthing-Fork）は archived ではなく最終 push が 2026年11月21日である。Syncthing-Fork は Wi-Fi のみ、指定 SSID
のみ、非従量 Wi-Fi のみ、充電条件、時間スケジュールを組み合わせられる。20 GB/月の回線では、モバイルデータを無効化し、自宅 SSID をホワイトリストに登録し、充電時のみ実行する組み合わせが候補になる。

Nextcloud はセルフホスト型で、ファイル、連絡先、カレンダーを複数端末間で同期し、暗号化機構を備える。Linux 向けデスクトップクライアントは同期対象を選べるほか、File Provider
によるオンデマンドダウンロードに対応する。Android アプリの Wi-Fi 限定設定は今回の一次情報で確認できなかった。rclone は既転送分をスキップする copy、クライアント側暗号化の
crypt、帯域制限のタイムテーブル指定を備える。Android 側の実行方法と Wi-Fi 限定トリガは未確認である。FolderSync の公式サイトには到達できず、評価していない。

### 開発・ローカル推論

Termux の APK と bootstrap のインストール容量は、universal が約 180 MB、アーキテクチャ固有が約 120 MB である。F-Droid は universal のみを配布する。フルサポートは
Android 7 以上で、Google Play 版はポリシー対応のため機能不足とバグがあり、F-Droid 版から更新しても `sharedUserId` が削除されているため失敗する。README は Android 12
以上で不安定になる場合があると警告し、全アプリ合計で 32 を超えるファントムプロセスと過度な CPU 使用プロセスを OS が強制終了すると記載する。

Termux のストレージは内部、共有、外部の3種で、共有と外部では chmod/chown、特殊ファイル、実行ファイルが使えない。`termux-setup-storage` で権限を与えると `$HOME/storage`
にシンボリックリンクが作られる。開発ファイルと GGUF は共有ストレージではなく `$HOME` 配下に置く必要がある。

proot-distro は root、カーネルモジュール、Docker デーモンなしで Linux userland を動かし、Docker/OCI イメージを直接導入できる。実行データは
`$PREFIX/var/lib/proot-distro/` 配下に置かれる。一方で ptrace によるシステムコール傍受のためファイル集約型の処理は遅く、真の root、systemd などの
init、cgroups、namespaces、ネストは使えない。Android では `/proc/stat` などの一部ファイルが固定値に置き換わる。

llama.cpp は Termux で Linux と同様にビルド・実行でき、GGUF は `~/` に置くことが推奨される。context-size は 4096
程度から始めるよう案内されており、大きすぎるとメモリがスパイクして端末のシェルが落ちる。Qwen2.5-7B-Instruct-GGUF の q4_K_M は 2 分割で、サイズは 3,993,201,344 bytes と
689,872,288 bytes、合算は 4,683,073,632 bytes である。加算は親と R4 で再計算し一致した。300 GB に対して容量上は十分だが、16 GB RAM の実機で動作するかは未確認である。

### 空き容量を消費する際のリスク

Google 公式は OS 更新前に Wi-Fi 接続と 75% 以上の充電を推奨する。更新障害の見出しに「Not enough space available」があるが、必要な推奨空き容量の GB
数は今回取得した一次情報に記載がなく未確認である。Smart Storage
は空き容量が少なくなるとバックアップ済みの写真・動画の端末内コピーを自動削除する。空きが不足するとアプリの自動アーカイブが働き、新規アプリ用の空きを確保する。大容量データで埋めると、OS 更新やゲーム更新の際にこの経路が動き得る。

Android 10 以降の端末は File-Based Encryption が必須である。Credential Encrypted ストレージは既定の保存先で、利用者がロックを解除した後のみ使える。Device Encrypted
ストレージは Direct Boot 中も使えるが、パスワードや認証トークンをそこへ移すべきではないと公式に案内されている。CE
ストレージは解除後、再起動まで利用可能なため、解除済み端末の盗難では暗号化だけでは守られない可能性がある。主な防御は画面ロックと Secure Element または TEE によるレート制限で、Find My Device
による遠隔消去を併用するのが妥当である。

Android 7.0 以降の Data Saver は従量課金ネットワークでバックグラウンド通信を遮断する。アプリ側も `isActiveNetworkMetered()`
を見て、非従量回線でのみ同期やダウンロードを行うのが公式の指針である。ネットワーク要求はセルラーまたは Wi-Fi のラジオを起こすため消費電力の主要因で、15 秒ごとの要求でもモバイルラジオが常時 ON
になり得る。定期更新はバッチ化し、充電中または非従量回線まで遅延させるのが望ましい。Android 公式はプリフェッチキャッシュが空き容量に与える影響も考慮するよう案内している。

この環境の既存調査では、セッション中の `/api/remote.mux` の WebSocket とホスト側の 2 秒 Ping がバッテリー消費の最有力候補とされた。コード上、タブの可視性やアイドル状態で止める条件はなく、HMR の
SSE も常時購読される。ただし実機の消費電力は計測しておらず、因果関係は未確認である。PWA の Service Worker は `/api` を素通しで、ゲート切れの 302
もキャッシュしないため、キャッシュ層を増やしても常時通信は削減できない。

## 断定を避けた事柄

| 仮説 | 判定 | 根拠 |
| --- | --- | --- |
| 空き 300 GB の実測値 | 未確認 | ユーザー申告のみ。実機のストレージ設定で未計測 |
| ドコモ HOME 5G が実質無制限 | 未確認 | 公式ページが取得できず、公平利用規約と速度制限を確認していない |
| Android 版 Edge の実効キャッシュ容量 | 未確認 | Android は simple バックエンドで、PC 版の数値を外挿できない |
| Google マップ・YouTube のオフライン機能の詳細 | 未確認 | 公式ヘルプの本文が R2 と R5 の双方で取得できなかった |
| 20 GB/月で削減できる定量 | 未確認 | サービス別の 1 時間あたりデータ量を一次情報から取得できなかった |
| 16 GB RAM で 7B モデルが動くか | 未確認 | 容量とビルド手順は確認済みだが実機未検証 |
| 解除済み端末の盗難時に FBE が守るか | 可能性どまり | CE ストレージが再起動まで利用可能と確認。実機検証は未実施 |
| 空き容量と fstrim / TRIM の関係 | 未確認 | 今回の一次情報で定量的な記述を取得できなかった |
| WebSocket と 2 秒 Ping が消費の主因 | 最有力だが未証明 | コード上は停止条件なし。実機の Ping/Pong 観測と A/B は未実施 |

## 推奨される次の一手

1. 先に目的を決める。通信量の削減なのか、オフラインでの可用性なのか、開発環境の確保なのかで選ぶツールが変わる。保存バイト数を KPI にしない。
2. 実機で空き容量とアプリ別のモバイルデータ使用量を測り、20 GB の内訳を確定する。
3. 大容量の初期同期は自宅 Wi-Fi で行う。Data Saver を有効にし、Syncthing-Fork ではモバイルデータを無効化して自宅 SSID をホワイトリストに登録し、充電時のみ実行する。
4. キャッシュは再取得可能なデータだけに限定し、TTL、容量上限、LRU、明示的な無効化を付ける。会話本文のような平文データは置かない。
5. DSH のキャッシュは 11月22日の ADR に従い、cursor による差分取得を上流で実装する。先描画ハックは戻さない。
6. バッテリー対策はキャッシュ層ではなく接続層で行う。WebSocket の Ping/Pong と SSE の可視性ゲートを DevTools で切り分けてから設定を変える。

## 追加確認が必要な事項

- 実機の空き容量、アプリ別データ使用量、Edge のキャッシュ上限。
- ドコモ HOME 5G の公平利用規約と速度制限の定義。
- Google マップと YouTube の公式ヘルプ本文を実機で目視確認した結果。
- Netflix と Spotify の 1 時間あたりデータ量と、20 GB/月での実際の削減額。
- 16 GB RAM で 0.5B から段階的にモデルを動かした結果。
- WebSocket と SSE を開いた場合と閉じた場合の消費電力の A/B。

## 参考資料

- Chromium disk cache 設計: <https://www.chromium.org/developers/design-documents/network-stack/disk-cache/>
- Chromium `cache_util.cc`:
  <https://raw.githubusercontent.com/chromium/chromium/87eedae886cf35faa58de4df32af31a6b6ff04a3/net/disk_cache/cache_util.cc>
- MDN Storage quotas and eviction criteria:
  <https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria>
- MDN Cache API: <https://developer.mozilla.org/en-US/docs/Web/API/Cache>
- Android Data Saver: <https://developer.android.com/develop/connectivity/network-ops/data-saver>
- Android 定期更新の最適化: <https://developer.android.com/develop/connectivity/minimize-effect-regular-updates>
- Android ダウンロード最適化: <https://developer.android.com/develop/connectivity/avoid-unoptimized-downloads>
- Android File-Based Encryption: <https://source.android.com/docs/security/features/encryption/file-based>
- Android Direct Boot: <https://developer.android.com/privacy-and-security/direct-boot>
- Android 空き容量: <https://support.google.com/android/answer/7431795>
- Android OS 更新: <https://support.google.com/android/answer/7680439>
- Netflix オフライン: <https://help.netflix.com/en/node/54816>
- Spotify オフライン: <https://support.spotify.com/jp/article/listen-offline/>
- Syncthing syncing: <https://docs.syncthing.net/users/syncing.html>
- Syncthing security: <https://docs.syncthing.net/users/security.html>
- Syncthing Untrusted: <https://docs.syncthing.net/specs/untrusted.html>
- Syncthing-Fork: <https://github.com/researchxxl/syncthing-android>
- Nextcloud desktop: <https://docs.nextcloud.com/server/latest/user_manual/en/desktop/index.html>
- rclone: <https://rclone.org/docs/>
- Termux README: <https://github.com/termux/termux-app>
- Termux storage: <https://wiki.termux.com/wiki/Internal_and_external_storage>
- proot-distro: <https://github.com/termux/proot-distro>
- llama.cpp Android: <https://github.com/ggml-org/llama.cpp/blob/master/docs/android.md>
- Qwen2.5-7B-Instruct-GGUF: <https://huggingface.co/Qwen/Qwen2.5-7B-Instruct-GGUF>
- ローカル: `passkey-gateway/docs/session-cache-verification-2026-11-22.md`
- ローカル: `passkey-gateway/docs/session-local-cache-adr-2026-11-22.md`
- ローカル: `passkey-gateway/docs/battery-drain-dsh-mobile-investigation-2026-11-21.md`
- ローカル: `passkey-gateway/docs/mobile-maxxing-adoption-2026-11-12.md`
