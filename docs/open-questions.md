# 本番化の前に決めること

> **2026-12-02 追記**: 本手順は Tailscale 前提の旧版です。現行構成（Cloudflare Tunnel + app/id.serpent.pp.ua）
> での手順は設計レポート §8.1 と passkey-gateway の README を参照してください。



## 1. LANのDNS — 未確定

再確認では、設定中のDNS `192.168.128.100` はA／AAAA照会に応答せず、近隣探索もFAILEDでした。その機器自体の正体は未特定ですが、**設定の出所は判明**しました。NetworkManagerの接続プロファイルでIPv4 DNSに手動追加されている値です。HR02からDHCPで配布されているDNSは `192.168.128.1` だけで、PCは自動DNSも取り込む設定でした。したがって「HR02が100を配布した」という当初の説明は訂正します。

ルーター `192.168.128.1` は応答しましたが、現在のts.netホストのA／AAAA回答はありませんでした。Docker上のAdGuardHomeがrunningというだけではLANのDNSに使える証明になりません。ユーザー回答では100の機器は不明、所有済み独自ドメインはなし。DNS・DHCP・接続設定はまだ変更していません。

**HR02の「静的DNS」は、配布するDNSサーバーのアドレス指定です。任意のホスト名→IPのレコード追加機能としては公式資料に記載されていません。**

候補は、到達性を確認したAdGuard等へローカルレコードを置き、対象端末が実際にそのDNSを使う構成です。家全体のDHCPを変えるか、PC／Galaxyの対象Wi-Fiだけを調整するかはユーザーが選びます。

- AndroidのプライベートDNS、EdgeのセキュアDNS（DoH）がローカルDNSを迂回することがある。
- 予備DNSが公衆DNSだと、必要なローカル回答にならないことがある。「第2DNSは常に順番どおりの故障時だけ」という前提は置かない。
- LinuxのhostsだけではGalaxyを解決できない。スマホのhosts書換えやroot化は提案しない。
- Tailscale OFFの自宅Wi-Fiと、モバイル回線＋Tailscaleを実際のEdgeで確認する。
- WAN開放、Funnel、開放再帰DNSは不要。

## 2. ログイン専用ホスト名 — 登録前に選択

**推奨は専用のログインホスト名。** 同じホストの8443／443というポート分けではCookieは隔離されません。HttpOnlyもサーバーへ送られることは防ぎません。

- 独自ドメインの専用名、または専用Tailscaleノード等の別ホスト名を用意できるか確認する（取得・登録・作成は別途承認）。
- 同一ts.netホストの8443案を選ぶ場合、Cookieの名前・送信先の限定などを実装・試験し、共有ホストの残る信頼境界を明示する。
- 「後から別名へ移す」はパスキー再登録が伴うので、安易に先に登録しない。

## 3. DSH認証との整合 — 未検証

- DSHの起動トークン＋署名Cookieは残す。
- HTTPのDSHは、X-Forwarded-ProtoだけではSecure Cookieを発行しない。ネイティブTLSまたは限定的なプロキシ補強を別途確認する。
- 別DSH_HOMEの3080／3081で、同じ公開オリジンのCookie名が衝突する可能性がある。秘密を表示しない方式で、共有状況・実ログイン動作を確認する必要がある。
- 起動トークンはプロセス再起動で変わる。Cookieは既定で絶対30日期限であり永久認証ではない。
- まずパスキーでログインしてから、必要時にDSHのトークンURLを開き直す。トークンをOIDC stateや共有ログへ送らない。

## 4. 証明書とサービス管理

CaddyのTailscale証明書連携は**標準機能（2.5以降）**であり、追加プラグイン必須ではありません。ただしローカルtailscaledへの適切な権限が必要です。権限の大きいソケットをコンテナへ安易に渡しません。

別案は証明書ファイルの管理・更新と限定的な再読込／再起動です。現在のファイルは2027-01-30が期限で、更新責任者・方式はまだ未確定。`admin off`のままでは通常の `caddy reload`は使えません。

LAN利用時は「クライアントのTailscaleがOFFでよい」のか、「ホストのtailscaledまでOFFでも動く必要がある」のかも区別します。後者は待受アドレスと証明書更新の依存関係に影響します。

## 5. 本人・セッション・復旧

- 許可する利用者／グループとログインの持続時間。
- パスキーの保存先と、独立した予備鍵。
- このGUIを使わない手元の端末／安全なSSHでの復旧。
- 1時間のログインコードはオンデマンド発行。事前発行の保存は復旧手段にならない。
- データ＋同じ暗号鍵の保護バックアップ、証明書障害の検出方法。

## 公式参照

- [HR02 詳細取扱説明書](https://www.docomo.ne.jp/binary/pdf/support/manual/HR02_J_syousai.pdf)（LAN DHCP／DNS設定、印刷ページ45・58）
- [Android プライベートDNS](https://support.google.com/android/answer/9654714?hl=ja)
- [Edge DoHポリシー](https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/DnsOverHttpsMode)
- [CaddyとTailscale証明書](https://tailscale.com/docs/integrations/web-servers/caddy/caddy-certificates.md)
- [Pocket ID設定](https://pocket-id.org/docs/configuration/environment-variables)
- [OAuth2 Proxy設定・Cookie鍵生成](https://oauth2-proxy.github.io/oauth2-proxy/configuration/overview/)

## 9. 2026-11-08 深夜の追記（DNSの実際の挙動）

- このPCではTailscaleのsplit DNSが `ts.net.` をTailscaleの公共リゾルバ（199.247.155.53 / 2620:111:8007::53）へ振り向ける。そのため **LAN内でも `*.ts.net` の名前をローカルDNSで上書きできない**。
- 直接問い合わせると、その公共リゾルバはこのホスト名へ **NXDOMAIN** を返した（TailscaleのMagicDNSを使う端末だけが解決できる）。
- ルーター `192.168.128.1` も **A/AAAAなし（NXDOMAIN）**。
- 結論: **現行ホスト名でLAN端末（特にスマホ）からHTTPS接続させるには、端末がTailscale経由で解決するか、別名の導入が必要。**
- 別名候補: 専用Tailscaleノードは追加設定とIaC管理が必要。独自ドメインは現在未所有。既存のワイルドカード証明書の有無は未確認。
- 判断のため: 追加ノードを許容できるか、独自ドメインを取得するか、LANはTailscale経由に割り切るか。
