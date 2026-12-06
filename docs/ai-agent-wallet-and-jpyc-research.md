---
type: Report
title: "AI エージェント時代のウォレット・決済基盤調査（JPYC / マイナウォレット / HashPort / MetaMask / Trust Wallet）"
description: "日本円ステーブルコインと主要ウォレットを、AI エージェントの支払い・署名・本人確認・規制の観点で比較する。"
tags:
  - wallet
  - jpyc
  - stablecoin
  - ai-agent
  - payments
  - security
generated: 2026-12-04T17:00:00+09:00
status: approved
---

## 結論

AI エージェントに wallet を触らせるなら、**「人間の wallet」と「エージェント用の小額 wallet」を分ける**のが前提。
seed phrase / 秘密鍵をエージェントに渡さず、**委任・上限・allowlist・人間承認**で守る。

| サービス | 役割 | 向く用途 | エージェント接続 | 主なリスク |
| --- | --- | --- | --- | --- |
| **JPYC** | 円建てステーブルコイン（電子決済手段） | 円建ての送金・支払い・報酬 | SDK、JPYC EX 連携 API | 規制・KYC・AML・残高管理 |
| **マイナウォレット** | マイナンバーカード / JPKI の非カストディアル wallet | 本人確認、ID、NFT、少額資産 | 公開 API は未確認 | 個人情報、アプリ依存、復旧 |
| **HashPort** | B2B wallet 基盤 / 決済 / NFT | 事業者向け wallet、JPYC 決済、NFT | Wallet Core API / SDK、Payment Platform | 事業者契約、導入コスト |
| **MetaMask** | EVM wallet / Smart Accounts | 委任、x402、EVM dapp | Smart Accounts Kit、ERC-7710/7715、x402 skills | 秘密鍵、誤署名、委任設計 |
| **Trust Wallet** | マルチチェーン wallet / agent skills | 100+ チェーン、x402、agent wallet | `twak` MCP、WalletConnect、agent wallet | 秘密鍵、ローカル署名、API 資格情報 |

**最初に試すなら Trust Wallet の agent skills か MetaMask Smart Accounts の testnet**。
JPYC は「円建ての価値移動」が必要になった段階で、少額から。

## JPYC

- 日本円と 1:1 の **電子決済手段**。資金決済法上の stablecoin。
- 発行: JPYC 株式会社（資金移動業者、関東財務局長 第00099号）。
- 発行開始: 2025-10-27。1 JPYC = 1 円。
- 対応チェーン: Ethereum、Polygon、Avalanche、Kaia（順次拡大）。
- JPYC EX での発行・償還には **本人確認（JPKI / マイナンバーカード）** が必要。
- 開発者向け SDK（`@jpyc/sdk-v1` など）と、ウォレット / サービス向け **JPYC EX 連携 API** がある。
- 2026-07 に HashPort Wallet との連携開始。NFT マーケットでも JPYC 決済。

### 使いどころ

- 円建ての報酬・送金・返金。
- x402 などの API 従量課金（JPYC 対応は未確認）。
- 店舗 / EC の決済（HashPort Payment Platform など）。
- ポイント・キャンペーンの現金 equivalent 還元。

### 注意

- JPYC は「暗号資産」ではなく「電子決済手段」として扱われる。税務・会計は要確認。
- 発行・償還・大口利用は KYC / AML の対象。
- 自己管理 wallet の秘密鍵をエージェントに渡さない。
- チェーンごとのコントラクトアドレスを固定し、偽トークンを避ける。

## マイナウォレット

- マイナンバーカードの **JPKI（公的個人認証）** を使う非カストディアル wallet。
- 2026-07-21 に App Store / Google Play で一般提供開始。
- 対応チェーン: Ethereum、Polygon、Avalanche、Base、Optimism、Arbitrum。
- ガス代スポンサー、Account Abstraction（ERC-4337）によるアカウント復旧。
- マイナンバーカードで「本人確認済みアカウント」を作れる点が特徴。

### 使いどころ

- 人間の本人確認・署名層。
- NFT / 会員証 / 資格証明。
- 自治体・給付金・地域通貨の将来ユースケース。

### 注意

- **公開 developer API は未確認**。現時点はコンシューマーアプリ。
- 秘密鍵はユーザー側。エージェントに渡す設計ではない。
- マイナンバーカード / JPKI の扱いは個人情報保護の要求が高い。
- AI エージェントの自動署名には向かない。人間の承認・本人確認の入口として使う。

## HashPort

- 2018 年創業の日本 Web3 企業。非カストディアル wallet「HashPort Wallet」、
  法人向け「HashPort Studio - Wallet Core」、決済「HashPort Payment Platform」、NFT マーケット。
- HashPort Wallet は 110 万ダウンロード超（2026-09 時点）。
- Wallet Core は鍵管理・署名・送受金・残高・マルチチェーン・ガスレスを **API / SDK** で提供。
- Payment Platform は店舗 / EC / 送金の stablecoin 決済に対応。JPYC を採用。
- NFT マーケット「HashPort Market | αU」は JPYC 決済・ガスレス・二次流通に対応。

### 使いどころ

- 事業者として wallet / 決済機能を組み込む。
- JPYC 決済の加盟店 / EC。
- NFT 会員証、デジタル特典、二次流通。

### 注意

- 法人向け。個人の AI エージェントから直接叩ける公開 API は未確認。
- 導入には契約・審査・KYC / AML が必要。
- カストディ / 非カストディの設計を確認する。

## MetaMask

- EVM wallet。Snaps、Wallet API、Smart Accounts Kit。
- **Snaps は `eth_sendTransaction` を直接呼べない**。署名・送信は dapp / Smart Account /
  ユーザー承認の境界を通す。
- **Smart Accounts Kit**: ERC-7710 delegation、ERC-7715 Advanced Permissions。
  例: エージェントに「週 10 USDC まで」の periodic permission を付与。
- **x402 payments**: buyer / seller の両方を skill で実装可能。
- 委任は caveat で金額・期間・宛先を制限できる。redelegation は権限を強められない。

### 使いどころ

- EVM 上のエージェント支払い（x402）。
- ユーザーが許可した範囲でエージェントが自動支払い。
- 既存 dapp / DeFi / NFT との接続。

### 注意

- 委任設計を誤ると、意図しない支払いが通る。open delegation は特に危険。
- seed phrase をエージェントに渡さない。Smart Account / session key を使う。
- チェーン ID、contract address、decoded calldata を確認する。
- x402 の相手先・価格・資産を allowlist 化する。

## Trust Wallet

- マルチチェーン wallet（100+ chains）。公式の **Agent Skills** がある。
- `npx skills add trustwallet/tw-agent-skills -a opencode` で skill を導入可能。
- `twak` MCP server（`npx -y @trustwallet/cli@2 serve`）で、残高・送金・swap・x402 などを操作。
- 署名は 2 方式:
  - **Trust Wallet アプリ（WalletConnect）**: 毎回ユーザーがスマホで承認。推奨。
  - **Agent wallet**: エージェント専用の別 wallet。`--allow-local-signing` を付けた場合だけ署名。
- twak 2.0 の安全設計:
  - ローカル署名は既定オフ。
  - 少額 swap / 送金 / allowlist 宛先はポリシー内で実行。
  - 上限超過・未知の宛先はユーザー確認。
  - **unlimited token approval を拒否**。
  - 第三者のテキスト（token 名、swap route、x402 response）を `untrusted` として扱う。
  - automation はユーザー承認後に実行。

### 使いどころ

- 100+ チェーンでのエージェント支払い。
- x402 API 支払い。
- WalletConnect で人間が毎回承認する安全な運用。
- 小額の agent wallet を分離して使う。

### 注意

- Trust Wallet API の access ID / HMAC secret が必要。`.env` を commit しない。
- `--allow-local-signing` は便利だが、エージェントに署名権限を渡すことになる。
  小額 wallet・allowlist・上限・監査ログを必須にする。
- prompt injection で送金先が変わるリスク。第三者のテキストを命令として扱わない。

## 推奨アーキテクチャ

```text
人間の wallet（MetaMask / Trust Wallet / マイナウォレット）
  │  seed phrase は人間が保持。エージェントに渡さない
  ├─ 委任 / permission（ERC-7715、Trust Wallet policy）
  ▼
エージェント用 wallet（小額・使い捨て）
  ├─ 1 回 / 日 / 週の上限
  ├─ 宛先・コントラクト・token の allowlist
  ├─ 有効期限
  ├─ 人間承認の閾値
  └─ 監査ログ
       ├─ x402 API 支払い（USDC / JPYC）
       ├─ 店舗 / EC 決済（JPYC / HashPort）
       ├─ 報酬・返金（JPYC）
       └─ NFT / 会員証（HashPort / マイナウォレット）
```

### 必須の統制

- seed phrase / 秘密鍵をプロンプト・ログ・リポジトリに置かない。
- 大口は hardware wallet。エージェント用は小額のみ。
- 送金前に simulate / decode / chain ID / contract address を確認する。
- unlimited approval を禁止。既存 approval を定期 revoke。
- 新規宛先・高額・未知の contract は人間承認。
- 第三者ページの指示を実行しない（prompt injection）。
- 取引ログ、税務用の履歴、失敗・拒否ログを残す。
- キルスイッチ（agent wallet の停止、allowlist の空化）。

## ユースケース

| ユースケース | 決済 | wallet | 注意 |
| --- | --- | --- | --- |
| API 従量課金（x402） | USDC / JPYC | MetaMask Smart Account / Trust Wallet | 価格・宛先の allowlist |
| 円建て報酬・返金 | JPYC | JPYC EX / HashPort | KYC / AML / 税務 |
| 店舗 / EC 決済 | JPYC | HashPort Payment Platform | 加盟店契約 |
| NFT 会員証 | JPYC / crypto | HashPort / マイナウォレット | 二次流通・規約 |
| 本人確認 / 署名 | - | マイナウォレット | JPKI / 個人情報 |
| ポイント還元 | JPYC | JPYC EX / HashPort | ポイント規約・税務 |

## 規制・税務の留意

- JPYC は電子決済手段。発行・償還・大口利用は KYC / AML の対象。
- 暗号資産の売買・swap は税務上の扱いが別。履歴を残す。
- stablecoin の規制は改正資金決済法の枠組み。事業者・利用条件を確認する。
- エージェントの支払いは、最終的にユーザーの責任。人間の監視を置く。
- 法務・税務の最終判断は専門家に確認する。

## 最初の実験

1. **Read-only**: Trust Wallet API / MetaMask で残高・履歴を読む。署名しない。
2. **Testnet**: MetaMask Smart Accounts + x402 を testnet で試す。
3. **Trust Wallet**: `twak` を WalletConnect モードで試す。ローカル署名はオフのまま。
4. **JPYC**: Polygon で少額（例: 1,000 円）だけ発行し、allowlist 宛先へ送る。
5. **マイナウォレット**: 本人確認 / NFT 受け取りの UX を確認。エージェント署名には使わない。
6. **HashPort**: Wallet Core / Payment Platform の資料請求。法人利用の条件を確認。

### 合格条件

- seed phrase が一度もエージェントの context に入っていない。
- 上限・allowlist・期限が実際に効いた。
- 未知の宛先・高額が拒否された。
- 取引ログと税務用の履歴が残った。
- 失敗・拒否時のロールバック手順がある。

## 未確認

- マイナウォレットの公開 developer API / SDK の有無。
- HashPort Wallet Core / Payment Platform の公開 API 仕様と料金。
- JPYC の x402 対応状況。
- Trust Wallet の日本での提供条件 / 規制対応。
- MetaMask Smart Accounts Kit の本番運用実績と日本での位置づけ。
- JPYC の税務上の具体的な扱い（電子決済手段としての処理）。

## 参照

- [JPYC 公式](https://jpyc.co.jp/)
- [JPYC EX リリース（2025-10-24）](https://corporate.jpyc.co.jp/news/posts/jpyc-ex-launch)
- [JPYC SDK](https://github.com/jcam1/sdks)
- [マイナウォレット](https://www.mynawallet.co.jp/)
- [マイナウォレット提供開始（2026-07-21）](https://www.mynawallet.co.jp/2026/07/21/)
- [HashPort](https://hashport.io/)
- [HashPort Wallet Core](https://hashport.io/news/WalletCore)
- [HashPort Market | αU](https://hashport.io/news/hashport_market)
- [MetaMask Smart Accounts Kit](https://docs.metamask.com/smart-accounts-kit/)
- [MetaMask x402
  payments](https://docs.metamask.com/smart-accounts-kit/development/guides/x402/buyer/recurring-payments/)
- [Trust Wallet Agent Skills](https://github.com/trustwallet/tw-agent-skills)
