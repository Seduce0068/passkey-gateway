---
type: Report
title: "Gemini API の無料枠と課金・デポジットの関係"
description: "Gemini API の Free / Paid ティア、$5 プリペイド、$300 Welcome credit の扱いを公式情報から整理する。"
tags:
  - gemini
  - api
  - billing
  - quota
  - pricing
generated: 2026-12-04T15:20:00+09:00
status: approved
---

## 結論

**支払い方法を設定したり、デポジットを入れたりしても「無料枠が大きくなる」わけではない。**
課金を設定して **$5 以上をプリペイド**すると、Free ティアから **Paid ティア**に移る。
Paid ティアは無料枠の拡大ではなく、**レート上限が上がり、高度なモデルが使え、
利用分がプリペイド残高から引かれる**。

「$300 の無料クレジットで Gemini API の無料枠が増える」という理解も、現在は正しくない。
2026 年 3 月以降、Gemini API は Google Cloud の $300 Free Trial の対象外。

## 公式のティア

| ティア | 条件 | 上限 |
| --- | --- | --- |
| **Free** | 有効なプロジェクト、または Free Trial。一部は verification が必要 | 上限なし（無料枠の範囲） |
| **Tier 1** | 有効な請求先アカウントをリンク | $250 / 月 |
| **Tier 2** | $100 支払い + 初回支払いから 3 日 | $2,000 / 月 |
| **Tier 3** | $1,000 支払い + 初回支払いから 30 日 | $20,000〜$100,000+ / 月 |

- ティアは**請求先アカウント単位**。リンクされた全プロジェクトに適用される。
- Free から Tier 1 への移行は通常即時。Tier 2 以降は約 10 分で反映。
- Free に戻すには、各プロジェクトの billing を無効化する。

## Free ティア

- 一部のモデルだけ、入力・出力トークンが無料。
  - 例: Gemini 4 Hydrogen、Gemini 3.8 Flash、Gemini 3.6 Flash、
    Gemini 3.5 Flash-Lite、Gemini 4 Live など。
  - Gemini 4 Neon / Carbon は Free ティアでは使えない。
- レート制限はモデルごとに異なる（RPM / TPM / RPD）。
  正確な現在値は AI Studio の Rate limit ページで確認する。
- Free ティアの入力・出力は、Google の製品改善に使われる可能性がある。
  秘密情報・個人情報・未公開の議論を送らない。

## Paid ティア

- 請求先アカウントをリンクし、**最低 $5 をプリペイド**する。
  - 新規ユーザーは Prepay が既定。
  - 既存の Postpay アカウントは、Postpay のまま使える場合もある。
- 得られるもの:
  - 高いレート上限
  - 高度なモデル（Neon / Carbon など）
  - Context caching、Batch API（50% 割引）
  - 入力・出力が Google の製品改善に使われない（Paid Services の条件）
- 利用分はプリペイド残高から差し引かれる。無料ではない。

## プリペイド（デポジット）の仕様

| 項目 | 内容 |
| --- | --- |
| 最低購入額 | $5 |
| 最大残高 | $5,000 |
| 有効期限 | 購入から 12 か月 |
| 返金 | 原則不可（Postpay へ切り替えた場合を除く） |
| 残高ゼロ | 全プロジェクトの API が HTTP 402 で停止 |
| 自動リロード | 任意。月次の自動課金上限を設定できる |
| 対象 | Gemini API の利用のみ。他の Google Cloud サービスには使えない |

- 残高がゼロになっても、自動で Free ティアには戻らない。
  Free に戻すには billing を無効化する。
- プリペイドは「無料クレジット」ではなく、**前払いした自分の利用料**。

## $300 Welcome credit / Free Trial

- Google Cloud の $300 Welcome credit は、**Gemini API / AI Studio には使えない**。
  - 2026 年 3 月以降、Gemini API は Free Trial の対象外。
  - 2026 年 3 月 2 日以降に開設した請求先アカウントでは、Welcome credit を
    Gemini API に使えない。
  - それ以前に付与された残高は、有効期限（90 日）まで使える場合がある。
- Welcome credit は他の Google Cloud サービス（Compute、Storage など）には使える。
- 「$300 入れると Gemini の無料枠が増える」は、現在は誤り。

## 実務的な選び方

### 無料で済ませる

- Free ティアのモデル（Hydrogen / 3.8 Flash / 3.5 Flash-Lite など）を
  レート制限内で使う。
- 秘密情報を送らない。Free ティアは製品改善に使われる可能性がある。
- レート制限は AI Studio で確認する。固定値を前提にしない。

### 有料にする

- 高度なモデル、高いレート上限、データ保護が必要なら、
  **専用プロジェクト**で billing を有効化し、$5 をプリペイドする。
- プロジェクトの月次 spend cap と、Prepay の月次 auto-charge limit を設定する。
- いきなり $100 以上を入れない。まず $5〜$10 で試す。
- 不要になったら billing を無効化して Free に戻す。
- メインのプロジェクトを billing にリンクすると、その請求先アカウントの
  ティア・上限が全プロジェクトに適用される。分離したいなら別の請求先アカウントにする。

## この環境の現状（2026-12-04 の監査）

- 7 プロジェクトのうち、billing 有効は 2、無効は 5。
- Gemini API キーは 3 プロジェクトに存在。
  - `gen-lang-client-0742085763`（billing 有効）
  - `gen-lang-client-0742942391`（billing 無効）
  - `mineral-brand-475004-n0`（billing 無効、API Keys API 無効で制限未監査）
- 有料化するなら、既存の本番プロジェクトではなく、
  **検証専用プロジェクト**で $5 プリペイド + spend cap を設定するのが安全。

## 未確認

- 各モデルの Free ティアの具体的な RPM / TPM / RPD は、AI Studio の
  アカウント別 Rate limit ページでしか確認できない。固定値をこの文書に書かない。
- 日本のアカウントでの Welcome credit の付与履歴と残高。
- 既存の 2 つの billing 有効プロジェクトが Tier 1 か Tier 2 か。

## 参照

- [Gemini API Pricing](https://ai.google.dev/gemini-api/docs/pricing)
- [Gemini API Billing](https://ai.google.dev/gemini-api/docs/billing)
- [Gemini API Rate limits](https://ai.google.dev/gemini-api/docs/rate-limits)
- [Available regions](https://ai.google.dev/gemini-api/docs/available-regions)
- [Google Cloud Free Trial](https://docs.cloud.google.com/free/docs/free-cloud-features)
