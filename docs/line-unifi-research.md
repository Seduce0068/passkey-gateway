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
| 2026-05-22 | JPYC 正式対応（Kaia） |
| 2026-06-22 | 日本向け LINE ミニアプリ「Unifi mini」提供開始 |
| 2026-06-30 | JPYC 利息サービス開始（年 5%） |
| 2026-08-06 | 決済「Unifi Pay」正式ローンチ、K-Pick |
| 2026-08-24 | Unifi 画面内で JPYC の発行・償還（JPYC EX 連携、eKYC） |
| 2026-09-01 | JPYC 利息が基本年率 2% へ |
| 2026-09-24 | 韓国モバイル商品券の追加販売 |

## 利息・リワードの注意

- 利息は **変動**。JPYC は 2026-06-30 に年 5% で始まり、2026-09-01 から基本年率 2%。
- USDT は Basic 年 3% / Plus 年 5% などの案内があり、ローンチ時の最大 8% は限定キャンペーン。
- 利息の原資は外部パートナー **SuperEarn**。Unifi も SuperEarn も元本を保証しない。
- 運用先は Kaia の USDT を Ethereum の Morpho vault などへ配分。bridge / vault / 相手先リスクがある。
- 金利・条件はアプリ内のお知らせで確認する。記事の数字を固定値として扱わない。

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

- **Classic**: 既存 PG に近い形で stablecoin 決済を導入。cross-border 手数料を最大 90% 削減。
- **Direct**: セルフサーブ。API key を発行し、USDT（Kaia）で settlement。
  累計 $28M+ の stablecoin 決済。settlement 資産に最大 5% の annual reward。
- 事業者向け。個人の AI エージェントから直接叩くものではない。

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
- Mission & Reward API の全文仕様、利用条件、AI パートナーの可否。
- Unifi Pay の個人利用可否、対応国、手数料。
- Unifi の米国・日本以外での提供条件と税務。
- AI エージェントによる Mission 達成報告の不正判定基準。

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
