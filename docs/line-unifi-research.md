---
type: Report
title: "LINE Unifi（旧 Unify Project）の調査：ステーブルコインウォレット、リワード、AI エージェント活用"
description: "LINE NEXT の Unifi を、JPYC/USDT、利息、Mission & Reward、Pay、ウォレット SDK、AI エージェント連携の観点で整理する。"
tags:
  - line
  - unifi
  - stablecoin
  - jpyc
  - rewards
  - ai-agent
generated: 2026-12-04T17:30:00+09:00
status: approved
---

## 名前の確認

「LINE の Unify」は、LINE NEXT のステーブルコインウォレット **Unifi**（旧称 **Unify Project**）を指すと解釈した。
LINE ヤフーには別に「Connect One」「Agent i」があるが、Unify/Unifi はこのステーブルコイン基盤。

## 結論

Unifi は「LINE の中で完結する、非カストディアルのステーブルコインウォレット」。
AI エージェントとの相性は、**個人のポイ活自動化**よりも、**パートナーとして Mission & Reward を発行する**、
**Unifi Pay で決済を受ける**、**ユーザー承認付きのウォレット署名**に向く。

- 個人利用: JPYC/USDT の保管、送金、リワード、Unifi Pay、利息。
- 事業者利用: Mission & Reward API、Unifi Pay Classic/Direct、Wallet Provider SDK。
- AI エージェント: ヘッドレス署名 API はない。署名はユーザーのウォレット承認が前提。
- 「放置で稼ぐ」用途ではない。利息は変動し、元本保証はない。

## Unifi の基本

| 項目 | 内容 |
| --- | --- |
| 運営 | LINE NEXT Inc.（LINE ヤフーグループ） |
| 正式ローンチ | 2026-03-09（ベータ 2026-02-12） |
| 旧称 | Unify Project |
| 形態 | 非カストディアル（自己管理）ウォレット |
| 入口 | LINE アプリ、公式サイト、LINE ミニアプリ「Unifi mini」 |
| ログイン | LINE / Apple / Google / Naver / Kakao |
| チェーン | Kaia（EVM 互換） |
| 対応資産 | USDT、JPYC（2026-05-22 対応） |
| 主な機能 | 預入・送金・決済・リワード・利息・Dapp/Mini Dapp |

### 日本での主な日付

| 日付 | 出来事 |
| --- | --- |
| 2026-01-20 | LINE NEXT と JPYC が Unifi での JPYC 活用に向けた MOU を締結 |
| 2026-05-22 | JPYC 正式対応（Kaia） |
| 2026-06-19 | 日本向け LINE ミニアプリ「Unifi mini」リリース（公式発表は 06-22） |
| 2026-06-30 | JPYC 利息サービス開始（年 5%） |
| 2026-08-06 | 決済「Unifi Pay」正式ローンチ、K-Pick |
| 2026-08-24 | Unifi 画面内で JPYC の発行・償還（JPYC EX 連携、eKYC） |
| 2026-09-01 | JPYC 利息が基本年率 2% へ |
| 2026-09-24 | 韓国モバイル商品券の追加販売 |

## 利息・リワードの注意

- 利息は **変動**。2026-12-04 時点の公式金利 API は、**USDT BASIC 年 3% / PLUS 年 7% / JPYC 年 2%**。
- KAIA ブースト（最大 +3%）は **2026-11-03 で終了**。現在は 0%。
- JPYC は 2026-06-30 に年 5% で始まり、2026-09-01 から基本年率 2%。
- ローンチ時の最大 8%、2026-08 の最大 10% は限定キャンペーン。現在の上限は PLUS 7%。
- 利息の原資は外部パートナー **SuperEarn**。Unifi も SuperEarn も元本を保証しない。
- 運用先は Kaia の USDT を Ethereum の Morpho vault などへ配分。bridge / vault / 相手先リスクがある。
- 利息は毎日 00:00 UTC に前日の時間加重平均残高（TWA）で日割り計算し、元本に組み入れて複利化する。
- 金利・条件はアプリ内のお知らせで確認する。記事の数字を固定値として扱わない。

### 公式表記の不整合（2026-12-04）

同じ公式サイト内でも数字が揃っていない。**アプリ内の最新表示を優先**する。

| 論点 | 公式 A | 公式 B |
| --- | --- | --- |
| USDT PLUS の年利 | FAQ は「年 5%」 | 2026-08-06 告知と金利 API は「年 7%」 |
| Unifi Pay の精算リワード | Developers トップは「最大年 5%」 | Direct ページは「最大年 7%」 |
| Classic の JPYC | Classic ページは「対応予定」 | Direct ページは「JPYC 対応中」 |
| Unifi mini の開始日 | 2026-06-22 の公式発表 | 別リリースでは「2026-06-19 にリリース」 |
| 追加報酬 | トップは「最大 4.6% の報酬＋特別特典」 | 内訳・対象・期間が公式に明記されていない |

## 開発者向け機能

### 1. Wallet Provider SDK

- npm: `@linenext/dapp-portal-sdk`（v1.6.0）
- EIP-1193 準拠の WalletProvider。
- Kaia の testnet `1001` / mainnet `8217`。
- 主なメソッド:
  - `kaia_accounts` / `kaia_requestAccounts`
  - `personal_sign` / `kaia_connectAndSign`
  - `kaia_getBalance`
  - `kaia_sendTransaction`
  - `getErc20TokenBalanceWithDepositedBalance`
- Unifi は USDT/JPYC を内部の interest vault に自動預入するため、
  残高確認は `getErc20TokenBalanceWithDepositedBalance` を使う。
- USDT（Kaia）: `0xd077a400968890eacc75cdc901f0356c943e4fdb`
- JPYC（Kaia）: `0xE7C3D8C9a439feDe00D2600032D5dB0Be71C3c29`
- 署名・送金は **ユーザーのウォレット承認** が入る。ヘッドレス署名ではない。

### 2. Mission & Reward

- パートナーがミッションを作成し、ユーザーが完了すると Unifi の中央リワードウォレットから
  USDT / JPYC が支払われる。
- ミッションは Mission Group > Individual Mission。
- 種類: `DAILY`（毎日、JST リセット） / `ONE_TIME`。
- パートナーの統合:
  - Partner ID / API Key
  - Outbound IP の firewall 許可
  - ユーザーマッピング: `GET /v1/mission-users`、`POST /v1/mission-users/connect`
  - 達成報告: `POST /v1/achieve`
  - LINE ミニアプリ環境、Unifi Auth API、ワンタイムトークン
- リワードは Unifi 側が支払う。パートナーが送金するのではない。
- 不正対策・達成条件は Unifi との事前協議。

### 3. Unifi Pay

| 項目 | Classic | Direct |
| --- | --- | --- |
| 概要 | 既存 PG/PSP 連携で stablecoin 決済を法定通貨精算 | スマートコントラクトで販売者ウォレットへ直接精算 |
| 精算 | 法定通貨。精算周期は 7 日以内（協議可） | USDT / JPYC。Kaia mainnet へ即時（平均 1 秒） |
| 手数料 | 技術連携手数料 **最大 2%**（PG 手数料は別） | プロトコル手数料 **1%**（加入費・固定費なし） |
| ウォレット | 不要 | 販売者の Kaia mainnet ウォレットが必要 |
| 導入期間 | 問い合わせから平均 2 週間 | セルフ連携で平均 10 分、審査不要 |
| 対応資産 | USDT 対応中。**JPYC・IDRP は「対応予定」** | **USDT・JPYC 対応中**。IDRP は対応予定 |
| 受付状況 | 問い合わせ受付中 | **新規登録を一時停止中**（既存アカウントは利用可） |
| 返金 | PG の手続きに依存 | 販売者が Unifi Wallet から署名して実行。**1% は返金されない** |

- 利用者側の Unifi 独自決済手数料は 0%。プロトコル手数料等は別途。
- Direct の精算資産を預けると最大年 7% のリワード（SuperEarn 経由）。Developers トップは「最大 5%」と表記。
- 事業者向け。個人の AI エージェントから直接叩くものではない。

### 開発者 API の実測メモ（2026-12-04）

| 機能 | エンドポイント / メソッド | 前提・制約 |
| --- | --- | --- |
| Wallet SDK | `@linenext/dapp-portal-sdk` 1.6.0 | EIP-1193。Kaia `1001`（testnet）/ `8217`（mainnet） |
| 接続・署名 | `kaia_requestAccounts` / `personal_sign` / `kaia_connectAndSign` | ユーザーのポップアップ承認が必須。拒否は `-32001` |
| 送金 | `kaia_sendTransaction` | ユーザー承認必須。USDT/JPYC は `depositTokenAddress` / `depositAmount` が必要（Web/Liff のみ） |
| 残高 | `getErc20TokenBalanceWithDepositedBalance` | USDT/JPYC は interest vault に自動預託されるため、通常の `getErc20TokenBalance` では 0 に見える |
| ミッション確認 | `GET /v1/mission-users?partnerUid=...` | `X-Partner-Id` / `X-Api-Key` |
| ログイン誘導 | `GET /v1/mission-users/auth?...` | 302 で LINE LIFF へ。ブラウザ遷移が必要 |
| マッピング登録 | `POST /v1/mission-users/connect` | `token` / `partnerUid` / `region` |
| 達成報告 | `POST /v1/achieve` | Outbound IP allowlist。`completed: true` は取消不可 |
| Pay Direct | `POST /api/seller/v2/payment/link` ほか | HMAC、API v2、Kaia mainnet settlement、Protocol Fee 1% |
| Pay Direct Webhook | `POST {callbackUrl}` | `PAID` / `CONFIRMED` の 2 回。200 応答必須 |
| Pay Direct 返金 | `POST /api/seller/v2/payment/refund/direct` | 受付は API、実行は販売者の Unifi Wallet 署名が必要 |

- Mission & Reward のリワードは **Unifi の中央ウォレット**が支払う。パートナーは送金しない。
- ミッション作成・Mission Key 発行はセルフサービスではなく、Unifi との事前合意。
- Pay Direct は **新規登録を一時停止中**（既存アカウントと招待リンクのみ）。
- ヘッドレス署名 API は公式ドキュメントに存在しない。ユーザーのログイン・署名・送金は代行できない。
- 自動化できるのは、HMAC/API Key/IP allowlist で守られた**サーバー間 API** の範囲。

### 公式事実の確定（2026-12-04）

| 項目 | 確定内容 |
| --- | --- |
| チェーン | Kaia mainnet（8217）のみ |
| 保有資産 | USDT、JPYC、KAIA、IDRP（API のトークン一覧には BORA も含む） |
| 預託対象 | Kaia 上の USDT・JPYC のみ |
| USDT（Kaia） | `0xd077A400968890Eacc75cdc901F0356c943e4fDb`（6 decimals） |
| JPYC（Kaia） | `0xE7C3D8C9a439feDe00D2600032D5dB0Be71C3c29`（18 decimals） |
| 公開 API | `api.unifi.me/api/v1/interest/rate`（金利）、`api.unifi.me/api/v1/policies/tokens`（トークン一覧）。認証なしで読める |
| 預託 | 規約同意と Approve で自動預託。翌日から利息 |
| 返還 | 申請から契約上 **30 営業日以内**。USDT PLUS は Basic 切替後 24 時間で出金可 |
| Unifi 規約 | v1.0.0、カリフォルニア州法、サンタクララ郡の裁判所 |
| 貸借約款 | SUPEREARN との契約、v1.0.0、2026-02-12、日本法、東京地方裁判所 |
| 責任上限 | Unifi は請求発生前 2 か月の支払額、Wallet は **1 万円** |
| 価値保証 | 法定通貨との 1:1 固定価値・交換比率を保証しない |
| JPYC 発行・償還 | 1 回 3,000〜1,000,000 JPYC。eKYC（JPKI）と本人名義口座が必要 |

**読み方**: 公開されているのは「金利」「トークン一覧」のような**方針 API** まで。
ユーザーの残高・ミッション・履歴を外部から読む API は確認できない。
「ノンカストディアル」は鍵の自己管理を指し、預託資産が手元に残る意味ではない。

## AI エージェントとの組み合わせ

| 用途 | 実現性 | 注意 |
| --- | --- | --- |
| ミッションの発行・達成報告 | **向く**（パートナー API） | Partner ID / API Key、IP 許可、規約 |
| リワードの支払い | **向く**（Unifi が中央 wallet から支払い） | 原資・不正対策・税務 |
| 決済の受け取り | **向く**（Unifi Pay） | 事業者契約、KYC、settlement |
| ユーザーの残高確認 | **向く**（Wallet SDK） | ユーザー接続が必要 |
| ユーザーの送金・署名 | **条件付き** | ユーザー承認が必須。ヘッドレス署名なし |
| ミッションの自動達成 | **非推奨** | 規約・不正認定・アカウント停止 |
| 利息を「放置収入」にする | **非推奨** | 変動金利、元本保証なし、相手先リスク |

### 設計の非対称性（重要）

- Unifi は **「読む・提案する」には開かれ、「確定する・署名する」には閉じている**。
- サーバー間 API で自動化できる: 決済リンク発行、決済状態照会、Webhook 検証、
  精算突合、ミッション達成報告。
- 自動化できない: ユーザーのログイン、ウォレット接続、署名、送金、返金の実行。
  ヘッドレス署名 API は公式に存在しない。
- 個人ユーザーの残高・ミッション一覧・リワード履歴を外部から読む公式 API は
  確認できない。`openPaymentHistory()` はユーザー署名が完了条件。
- `POST /v1/achieve` の `completed: true` は**取消不能**。AI に直接叩かせず、
  `propose`（提案）→ ルール検証 → `commit`（決定論的層）の二段階にする。
- Pay Direct の Webhook は本文を信じない。受信後に status API を HMAC 付きで叩き、
  `transactionId` / 金額 / 通貨 / `storeId` を突合する。
- エージェント用の小額 wallet は Unifi と分ける。Unifi は報酬と決済の本線、
  自律支払いは MetaMask Smart Accounts / Trust Wallet の小額 wallet に限定する。
- Unifi Pay の精算リワードは公式ページ間で 5% / 7% の表記差があり、いずれも変動。
  固定収入として扱わない。

### 個人のポイ活として使う場合

- Unifi mini の JPYC リワード、K-Pick、Unifi Pay は正規の導線。
- AI エージェントには「新着ミッションの整理、期限、残高、リワード履歴の通知」までを任せる。
- **ミッションの自動達成、複数アカウント、虚偽の達成報告はしない**。
- ポイントサイトの自動化より、Unifi の公式ミッションの方が規約的に安全。

### 事業者として使う場合

- Mission & Reward で、自社アプリのチェックイン・イベント・招待に USDT/JPYC を配れる。
- Unifi Pay Direct で、海外ユーザーから stablecoin 決済を受け取り、USDT で settlement。
- AI エージェントは「ミッション達成の検証」「不正検知」「リワード計算」「通知」を担当できる。
- ただし、リワードの原資・税務・AML・利用規約は事業者側の責任。

## 90 日検証プラン

| Phase | 期間 | 内容 | 合格条件 |
| --- | --- | --- | --- |
| 0 | Day 1–14 | 公式 docs 精読、Partner 申込、Outbound IP 確定、Pay Direct API Key、台帳設計 | HMAC で `GET /api/v2/server/time` に疎通。IP が固定できる |
| 1 | Day 15–35 | Kaia testnet で Wallet SDK、ユーザーマッピング A/B、`achieve` の冪等、Webhook | リトライ 10 回で付与 1 回。Webhook 再送 5 回で計上 1 回 |
| 2 | Day 36–60 | 少額 mainnet 決済 1 件、返金 1 件（人間署名）、報酬 1 件、精算照合 | `CONFIRMED` まで到達。net 額が手計算と一致 |
| 3 | Day 61–90 | ミッション本番、不正検知を shadow → hold、read-only アシスタント、Runbook | 二重付与 0。誤検知率を測定。キルスイッチが 1 コマンド |

**中止・保留の条件**: Partner 契約で AI 利用が不可、Outbound IP を固定できない、
レート制限や API 仕様が要件に合わない、日本の規制整理が得られない、監査要件を満たせない。

## コミュニティ実測（2026-12-04）

コミュニティ記事・X・個人ブログの実利用報告から、公式だけでは見えにくい点を整理する。
いずれも二次情報で、アフィリエイトリンク付きの記事が多い。

| 項目 | 実測・報告 |
| --- | --- |
| JPYC 利息 | 年 5% は「基本 2% + 期間限定 3%」。2026-06-30〜08-31 の限定で、09-01 09:00 JST から基本 2% |
| Unifi Pay | 2026-08-06 正式ローンチ。Unifi 自身の決済手数料は 0% だが、プロトコル手数料等は別。平均約 1 秒で精算 |
| K-Pick / 韓国商品券 | 2026-09-24 に「1 万ウォン券を 100 円で購入」キャンペーンを再販。数量限定 |
| JPYC 発行停止 | 2026-09-17〜18 に発行予約が一時停止。Upbit 上場で市場価格が一時大きく乖離し、利用者被害の指摘 |
| 償還 | 「JPYC EX で償還予約 → アドレスをコピー → Unifi から同数量を送金 → 銀行着金」の 2 段階 |
| ガス代 | JPYC 送金には Kaia のガス代（KAIA）が必要。約 0.0013 KAIA（約 0.01 円）だが、JPYC だけでは完結しない |
| 残高の見え方 | インタレスト同意中は JPYC/USDT が vault へ移り、同じアドレスを外部ウォレットに入れても 0 表示になる場合がある |
| 復旧 | 同一ソーシャルアカウントなら同一アドレス。ただしリカバリーパスワードのリセットでアドレスが変わる場合がある。旧残高の公式説明はない |
| 収益の主張 | 「500 万円で 5 万円増」は利息・紹介報酬・ラッキーボールの複合値の可能性が高い。純利息ではない |
| 月 5 万円の利息 | 年 5% なら元本 1,200 万円、年 2% なら 3,000 万円が必要 |
| セキュリティ | Unifi 固有の大規模事故は調査範囲では未確認。JPYC を装うフィッシング・偽トークン・類似詐欺サイトは存在 |

**結論**: 「放置で稼ぐ」対象ではない。毎日のチェックイン、キャンペーン監視、出口のアドレス確認、
ガス代準備、税務が発生する。位置づけは「LINE で少額の JPYC リワードと決済を試す導線」。

## 規制・税務の要点（2026-12-04）

| 論点 | 整理 |
| --- | --- |
| JPYC の法的位置づけ | 資金決済法上の**電子決済手段**（暗号資産ではない）。JPYC 株式会社は第二種資金移動業（関東財務局長 第 00099 号） |
| Unifi の登録 | 金融庁の「電子決済手段等取引業者登録一覧」「資金移動業者登録一覧」に **Unifi / LINE NEXT の名称は確認できない**（2026-08-27 時点）。ただし非カストディアル wallet の提供だけで直ちに登録必要とは限らず、交換・媒介・管理の実態で判断される |
| 利息の法的構成 | 利用者が **SUPEREARN に電子決済手段を貸し付ける**構成。預金ではなく、資金決済法上の分別管理の対象外。元本保証なし、返還は原則 30 営業日以内 |
| 契約主体の不明点 | 貸借約款は「SUPEREARN」とのみ記載し、法人名・所在地・登録番号を開示しない。`superearn.io`（Kairos Studio, BVI）と `superearn.com`（XBANKING の清算公告）の同一性も未確認 |
| 税務（JPYC） | 額面 1 円で取得・償還。通常は大きな譲渡損益は生じないが、1 円超での購入は損失になり得る。個人の所得区分は明文なし |
| 税務（USDT） | 一般に暗号資産。売却・交換・決済は原則**雑所得・総合課税**。利息・報酬は受取時の時価で課税 |
| 2028 年以降 | 特定暗号資産の 20.315% 分離課税は成立済み。施行日・対象経路は要確認。JPYC は対象外の見込み |
| AI エージェント | Unifi ToS は Bot / automation による取引を禁止（6.1(b)(4)(5)）。自動達成・自動署名・複数アカウント巡回は規約違反リスクが高い |

**注意**: これは公開情報の整理であり、法的助言ではない。利息契約の性質、SUPEREARN の同一性、
個人の所得区分は、弁護士・税理士の確認が必要。

## リスク

| リスク | 内容 | 制御 |
| --- | --- | --- |
| 変動金利 | 2% → 5% → 2% のように変わる | 固定収入として計画しない |
| 元本リスク | SuperEarn / Morpho / bridge の相手先リスク | 少額、分散、規約確認 |
| ステーブルコイン | USDT/JPYC の depeg、発行体リスク | 発行体・準備資産を確認 |
| スマートコントラクト | vault / bridge / dapp の脆弱性 | 監査、実績、少額 |
| アカウント | LINE / ソーシャルログインの乗っ取り | 2FA、端末管理、通知 |
| 誤送金 | Kaia 以外への送金、誤アドレス | チェーン ID、テスト送金 |
| 規制 | JPYC の電子決済手段、KYC/AML、税務 | 公式規約、専門家確認 |
| ミッション不正 | 自動達成、複数アカウント、虚偽報告 | 公式ルール、監査 |
| プラットフォーム | LINE / Unifi / Kaia への依存 | エクスポート、代替手段 |

## 未確認

- Unifi の利息サービスに関する日本の具体的な規制整理（貸付・投資性の有無）。
- **SUPEREARN の法人名・所在地・登録番号・財務**。貸借約款は「SUPEREARN」とのみ記載する。
- `superearn.io`（Kairos Studio, BVI）と `superearn.com`（XBANKING の清算公告）と
  Unifi の SUPEREARN が同一かの確認。
- Mission & Reward API の全文仕様、利用条件、AI パートナーの可否。
- 報酬原資の負担者・請求・税務（JPYC 報酬の会計処理）。
- 「最大 4.6% の報酬」の内訳（対象資産・期間・原資）。
- Unifi mini で利息預託が使えるか、その年率。
- Unifi Pay の個人利用可否、対応国。Pay Direct の新規登録再開時期。
- Unifi の米国・日本以外での提供条件と税務。
- AI エージェントによる Mission 達成報告の不正判定基準。
- Pay Direct Webhook の署名有無と IP allowlist の手続き。
- MetaMask Smart Accounts / Trust Wallet の Kaia 対応状況。
- Unifi Apps SDK 利用規約における AI エージェント／自動化の可否。
- ユーザーの残高・ミッション一覧・リワード履歴を外部から読む公式 API の有無
  （公開の金利・トークン API は確認済み）。

## 推奨

1. **個人**: Unifi mini で JPYC リワードと Unifi Pay を少額から試す。利息は「変動・元本保証なし」として扱う。
2. **AI エージェント**: ミッションの整理・通知・残高確認まで。自動達成・署名の代行はしない。
3. **事業者**: Mission & Reward と Unifi Pay Direct の資料請求。AI は検証・不正検知・通知に使う。
4. **ウォレット**: Unifi は署名をユーザー承認に委ねる。エージェント用の小額 wallet は
   MetaMask Smart Accounts / Trust Wallet と組み合わせる。
5. **「放置で稼ぐ」**: 利息を固定収入として前提にしない。原資・相手先・規制を確認する。

## 参照

- [LINE NEXT、Unifi をグローバルに正式ローンチ（2026-03-09）](https://www.linecorp.com/en/pr/news/global/20260309)
- [Unifi Developers](https://developers.unifi.me/)
- [Unifi Wallet Provider SDK](https://developers.unifi.me/Wallet-Provider/Wallet-Provider)
- [Unifi Mission & Reward](https://developers.unifi.me/Mission-and-Reward/Overview)
- [JPYC、Unifi で利用可能に（2026-05-22）](https://prtimes.jp/main/html/rd/p/000000318.000054018.html)
- [Unifi mini、日本で提供開始（2026-06-22）](https://prtimes.jp/main/html/rd/p/000000023.000145432.html)
- [Unifi の使い方・年率（2026-10-14 更新）](https://www.issoh.co.jp/tech/details/11300/)
