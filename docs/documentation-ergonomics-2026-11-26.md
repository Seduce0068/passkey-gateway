---
type: Report
title: "ドキュメントのエルゴノミクス: 規格とガイドの使い分け"
description: "JIS Z 8530 / ISO 9241 / ISO 24495 / WCAG / JIS X 8341-3 / Diátaxis / Google・Microsoft スタイルガイド / ノーマン /
ゲシュタルト / デジタル庁を整理し、rag_poc への適用判断を提示"
tags:
  - documentation
  - ergonomics
  - accessibility
  - diataxis
  - japanese
generated:
  by: "lead/swarm-unlimited"
  at: "2026-11-26T20:16:24+09:00"
verified:
  - by: "lead/r6-aggregation"
    at: "2026-11-26T20:16:24+09:00"
status: "deprecated"
superseded_by: "documentation-references-extra-2026-11-26.md"
---

> **2026-11-26 時点のスナップショット**: 本レポートの「`rag_poc/README.md` 約773行」、
> 「設定表25行超」「リンクテキスト『出典』8回」「タイムアウト単位の不統一」等は、
> 更新前の README を対象にした 2026-11-26 時点の観測値である。現行値は
> `rag_poc/README.md` を参照すること。正本は `superseded_by` の今回レポートへ統一済み。

## 結論

「エルゴノミクス的ドキュメントのほうが良いか」という問いへの答えは
**「はい。ただし『規格への全文準拠』ではなく『認知負荷の設計』として採用する」** である。

定義: **読者の今の目的に必要な情報が、考えること少なく見つかり、次の操作が
自分で説明できる文書**。人間工学を条項の網羅ではなく、読者の認知コストを
下げる設計活動として扱うのが実務的な解釈である。

## 規格・ガイドの分類

| 区分 | 対象 | 理由 |
| --- | --- | --- |
| 必須 | Diátaxis の4区分意識、Google の文書原則（能動態・second person・prescriptive）、「目的→前提→最初のコマンド→検証→詳細」の並び | 技術 README の構造と文体に直接効く。費用対効果が高い |
| 推奨 | ISO 9241-110/210 の原則（自己記述性・期待適合・学習適性）、JIS Z 8530（原理のみ）、ノーマンの可視性・フィードバック・メンタルモデル、ゲシュタルトの近接・類似、ISO 24495-1（平易語） | チェックリスト化して使う。全文準拠や認証は不要 |
| 参考 | WCAG 2.2 AA、JIS X 8341-3:2016、デジタル庁ガイドブック／デザインシステム、WAIC ガイドライン | Markdown README では一部適用のみ。**公開 Web 化した時点で必須へ格上げ** |
| 不要 | JIS Z 8530 の全文準拠、ISO 9241 の正式ユーザビリティ検証、README への WCAG 監査、認証取得 | PoC の README には不採算 |

## 規格の相互関係（一次情報）

- **JIS Z 8530:2021 ≒ ISO 9241-210:2019 (MOD)**。ISO/TC 159/SC 4 管轄で、
  対話型システムの人間中心設計をライフサイクル全体で規定する。現行・有効。
- **ISO 24495-1:2023（Plain language）は ISO/TC 37 管轄**で、
  ISO 9241 系（TC 159/SC 4）とは別系列。補完関係にある。
  平易語は「見つける・理解する・使う」という読み手の成功を基準とし、
  可読性公式のような機械指標ではない。
- **JIS X 8341-3:2016 = ISO/IEC 40500:2012 (IDT) = WCAG 2.0**。
  デジタル庁は「WCAG の最新は 2.2、2.0 は JIS X 8341-3:2016 と互換」と説明。
  WCAG 2.2 適合は 2.0/2.1 にも適合する（後方互換）。
- **W3C の Understanding SC 3.1.5（Reading Level）は ISO 24495-1 を関連資料に
  挙げており**、読みやすさ条項と平易語規格が接続されている。
- **JIS X 8341-3:2016 は JIS マーク表示制度の対象外**。試験をしていないなら
  「準拠」ではなく「配慮」と書くのが正確。

## Diátaxis とスタイルガイド

- Diátaxis の4形態: **tutorial（学習） / how-to guide（作業） / technical
  reference（知識） / explanation（理解）**。コンパスは
  「action or cognition?」「acquisition or application?」の2問で決める。
- 公式に README 専用の象限は無いが、実用的な技術 README は
  **how-to を主軸に、reference と explanation を補助的に含む入口**と解釈できる。
- Google: 能動態（行為者を主語に）、second person（you/your）、
  prescriptive（選択肢の列挙ではなく推奨経路）、一貫性のための選択は正当。
- Microsoft: 「話すように書く」「Warm and relaxed / Crisp and clear /
  Ready to lend a hand」。
- 三者の使い分け: **構造は Diátaxis、文体は Google を主・Microsoft を補助**。
  Google は自らを業界標準や他ガイドの代替ではないと明言しており、
  ガイド間の矛盾はこの割り切りで解消できる。

## 認知工学・ゲシュタルト

- ノーマンの7段階（Goal → Execution: intention→specification→execution →
  Evaluation: perception→interpretation→comparison）は README の
  「目的→手順→確認」構造に対応する。各手順に期待出力（フィードバック）を
  添えると gulf of evaluation が狭まる。
- メンタルモデルは読者の予測と操作を規定する。一般的な CLI 慣習に合わせ、
  独自挙動だけを明示する。
- 近接・類似の法則: 関連行を連続させ、グループ境界に空行を入れる。
  表の罫線・列幅・コードフェンスを揃える。色だけに依存せず文字ラベルも置く。
- Miller の 7±2 は比喩として使い、設定項目は5〜9個の意味的チャンクへ分割。
  Sweller の extraneous load は提示方法由来なので、探索コストを表へ集約して削る。

## デジタル庁／公開リポジトリの実務

- ガイドブックは行政官だけでなく事業者向けで、専門用語を排し図解を多用する。
  初出の略語に意味を添え、長文を箇条書き・表へ置き換える。
- 総務省「みんなの公共サイト運用ガイドライン」は公的機関向けで民間に法的強制は
  及ばない。民間なら WAIC の「公共・民間を問わず」ガイドラインを根拠にできる。
- GitHub 公式は README の最低項目として「何をするか／なぜ有用か／始め方／
  助けを得る場所／誰が維持するか」の5つを挙げる。
- public リポジトリでは LICENSE（個人方針は AGPL-3.0-or-later）、
  CONTRIBUTING、SECURITY 等のコミュニティヘルスファイルが推奨される。

## rag_poc への適用（監査結果と提案）

2026-11-26 時点のスナップショットでは `rag_poc/README.md` は約773行で、
tutorial / how-to / reference / explanation が1ファイルに混在していた。
設定表は25行超でグループが無く、
補助変数3個が散文に隠れる。リンクテキスト「出典」が8回繰り返され、
スクリーンリーダーのリンク一覧が文脈を失う。タイムアウトの単位表記
（300 に単位無し／30（秒）／60 秒）も不統一である。

推奨の実施順（効果の8割は30分で出る）:

1. H1 直下に **TL;DR 5行**（何か／前提／最初のコマンド／検証／詳細への導線）。
2. 設定表を **頻用5項目＋全量リファレンス（5グループ）** へ分離。
3. 汎用リンクテキストを主張を含む名前に変更（例: 「Anthropic の失敗検索49%削減」）。
4. 見出し直下に説明を置き、設定表の関連行を連続させる（近接の法則）。
5. 単位・区切り・ウォームアップ表記を統一（ISO 24495 の plain language）。
6. 完成版として `docs/tutorial.md` / `docs/how-to/*.md` / `docs/reference.md` /
   `docs/explanation.md` へ分割し、README は40〜60行の導線マップに留める。

**十分ライン**: 新しい読者が5分で最初のクエリを動かせた時点で停止し、
残りはバックログへ回す。JIS Z 8530 全文準拠・ISO 9241 正式検証・WCAG 監査は
PoC 段階では行わない。

## 出典

### 規格・公式

- [JIS Z 8530:2021（JSA 規格検索）](https://webdesk.jsa.or.jp/books/W11M0090/index/?bunsyo_id=JIS+Z+8530:2021)
- [ISO 9241-210:2019（JSA）](https://webdesk.jsa.or.jp/books/W11M0090/?bunsyo_id=ISO%209241-210:2019)
- [ISO 24495-1:2023（JSA）](https://webdesk.jsa.or.jp/books/W11M0090/?bunsyo_id=ISO%2024495-1:2023)
- [ISO 24495-1（iso.org OBP、本文は403のため検索インデックス引用）](https://www.iso.org/obp/ui#!iso:std:iso:24495:-1:ed-1:v1:en)
- [W3C Understanding SC 3.1.5 Reading Level](https://www.w3.org/WAI/WCAG22/Understanding/reading-level.html)
- [JIS X 8341-3:2016（JSA）](https://webdesk.jsa.or.jp/books/W11M0090/index/?bunsyo_id=JIS%20X%208341-3:2016)
- [W3C: WCAG 2.0 is now also ISO/IEC 40500](https://www.w3.org/blog/2012/wcag-20-is-now-also-isoiec-405/)
- [W3C Recommendation WCAG 2.2](https://www.w3.org/TR/WCAG22/)
- [デジタル庁 デザインシステム アクセシビリティ](https://design.digital.go.jp/dads/guidance/accessibility/)

### ドキュメントガイド・認知工学

- [Diátaxis](https://diataxis.fr/) / [Diátaxis Compass](https://diataxis.fr/compass/)
- [Google developer documentation style guide: voice](https://developers.google.com/style/voice) /
  [person](https://developers.google.com/style/person) / [prescriptive
  documentation](https://developers.google.com/style/prescriptive-documentation) /
  [philosophy](https://developers.google.com/style/philosophy)
- [Microsoft Writing Style Guide: top 10 tips](https://learn.microsoft.com/en-us/style-guide/top-10-tips-style-voice) /
  [brand voice](https://learn.microsoft.com/en-us/style-guide/brand-voice-above-all-simple-human)
- [NN/g: Mental models](https://www.nngroup.com/articles/mental-models/) /
  [Proximity](https://www.nngroup.com/articles/gestalt-proximity/) /
  [Similarity](https://www.nngroup.com/articles/gestalt-similarity/) /
  [Chunking](https://www.nngroup.com/articles/chunking/)
- [The Design of Everyday Things（7 stages of action）](https://en.wikipedia.org/wiki/The_Design_of_Everyday_Things)
- [Miller 1956: The Magical Number Seven](https://psychclassics.yorku.ca/Miller/) / [Cognitive
  load](https://en.wikipedia.org/wiki/Cognitive_load) / [Gestalt
  psychology](https://en.wikipedia.org/wiki/Gestalt_psychology)
- [デジタル庁 ウェブアクセシビリティ導入ガイドブック](https://www.digital.go.jp/resources/introduction-to-web-accessibility-guidebook)
- [WAIC ガイドライン](https://waic.jp/guideline/) / [総務省
  みんなの公共サイト運用ガイドライン](https://www.soumu.go.jp/info-accessibility-portal/webaccessibility/guideline/index.html)
- [GitHub: About
  READMEs](https://github.com/github/docs/blob/main/content/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes.md)
  / [Community
  profiles](https://docs.github.com/en/communities/setting-up-your-project-for-healthy-contributions/about-community-profiles-for-public-repositories)
