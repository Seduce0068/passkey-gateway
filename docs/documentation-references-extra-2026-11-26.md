---
type: Report
title: "ドキュメント系・デザイン系リファレンス追加調査"
description: "前回の documentation-ergonomics-2026-11-26.md で扱った規格・ガイド以外の一次情報（日本語作法 / plain language / 情報設計 / デザインシステム /
認知UX / API・DevEx / 日本語組版 / workspace 内資産）を調査"
tags:
  - documentation
  - reference
  - design
  - accessibility
  - japanese
generated:
  by: "lead/swarm-unlimited"
  at: "2026-11-26T20:35:11+09:00"
verified:
  - by: "lead/r6-aggregation"
    at: "2026-11-26T20:35:11+09:00"
status: "stable"
---

> **正本**: 本レポートが 2026-11-26 のドキュメントエルゴノミクス調査の正本である。
> 前回の `documentation-ergonomics-2026-11-26.md` は `status: deprecated` /
> `superseded_by: documentation-references-extra-2026-11-26.md` へ変更済み。

## 目的

前回レポートで扱った JIS Z 8530 / ISO 9241 / ISO 24495-1 / WCAG /
JIS X 8341-3 / Diátaxis / Google・Microsoft スタイルガイド / ノーマン /
ゲシュタルト / デジタル庁アクセシビリティ章 **以外**のリファレンスを、
エージェントチーム8観点で並列調査した。各主張には URL・原文引用・
取得日・鮮度・確信度を付与し、親が Runtime Proof で確認した。

## 結論（追加で採用すべきもの）

1. **言い換えより構造設計が重要**。IPLF の分析では ISO 平易語標準の
   約485項目のうち語句選択は約7%で、残りは構造・探しやすさ・理解しやすさ・
   使いやすさに関する。rag_poc では用語置換よりセクション順・見出し・
   表／リストの設計を先に整える。
2. **要件は `must`、リンクは内容を示す**（米国国立公文書館 Checklist）。
   `shall` と `must` の混在を避け、「こちら」「click here」を禁止する。
3. **ARID（Accept some Repetition In Documentation）**。Diátaxis の
   情報分離に対して、重要事実の意図的な重複を認める Write the Docs の
   明示的な差分。RAG ではチャンクを過度に一意化しない。
4. **英文は1文15〜20語平均・最長30〜35語**（PLAIN）。和文では文字数換算
   ではなく「1文1情報」へ置き換える。
5. **ISO 24495-2:2025（Legal communication）が出版済み**、Part 3:2026
   （Science writing）も出版、Part 4 は開発中。法的文書を扱うなら
   Part 2 を参照先に加える。
6. **情報タイプは複数体系がある**。Information Mapping（7型版／古典6型版）、
   DITA（concept/task/reference + 再利用）、GitLab CTRT（Concept/Task/
   Reference/Troubleshooting）。目的別ラベルを frontmatter に付けると
   RAG が意図で絞り込める。
7. **静的サイトのナビゲーション設計**。MkDocs は明示 `nav:`、
   Docusaurus はファイルシステム自動生成。どちらか一方に統一する。
8. **ドキュメントもコードと同じゲートへ**（Docs as Code / Write the Docs）。
   マージ時にドキュメント更新を必須化できる。

## 重要な訂正（誤情報の拡散防止）

- **「NASA Simplified English は約800語」は未確認**。アクセスできた
  一次情報（NASA / IPLF / ASD 公式）では確認できず、確認できたのは
  Ogden の Basic English が850語、ASD-STE100 が約900承認語（二次情報）。
  800語は両者の混同の可能性があるため、rag_poc 文書には書かない。
- **Clarity に「International English」専用ページは存在しない**（新旧
  サイト内検索で未検出）。同団体は言語中立の定義を採るため、
  「固有名詞・略語・イディオム回避」を実務ルールとして自前で定義する。
- **Apple HIG の旧「Clarity / Deference / Consistency」は
  2026-06-08 に再編**。現行は Purpose / Agency / Responsibility /
  Familiarity / Flexibility / Simplicity / Craft / Delight。旧三原則を
  根拠にしない。
- **環境省「わかりやすい環境省の文章」は完全一致ページ0件**。同等の
  原則は文化庁「公用文作成の考え方」（令和4年）に存在する。

## 観点別まとめ

### 日本語作法・組版

- 文化庁「公用文作成の考え方」: 一文は50〜60字程度、主語と述語を明示し
  主語を文中で変えない、常用漢字表外は振り仮名。
- JIS Z 8301:2019: 同一記述事項には同じ表現、1語1義、
  「…すること。」のこと止めを要求表現に使わない。
- 日本新聞協会「新聞用語集」2022年版（全面改訂、誤変換例を追加）、
  朝日新聞「用語の手引」改訂第2版（2025-11-07）。
- JLREQ: 和欧文間に全幅の1/8〜1/4、句読点・括弧の禁則、
  表セルはインラインと同じ組方向。W3C i18n: `lang` 属性、ルビ、
  `writing-mode: vertical-rl`、UTF-8 保存。
- 見出し・ラベル・短い箇条書きは名詞形で終えてよい（個人 OSS のドラフト、
  二次情報として扱う）。

### Plain language / 制御英語

- IPLF の定義: wording / structure / design で reader が find / understand /
  use できること（ISO 24495 系の基礎、言語中立）。
- PLAIN: 5領域（Audience and Purpose / Structure / Design / Expression /
  Evaluation）、送出前に評価、文長の具体的目安。
- NARA Checklist: `must` で要件、`shall` 回避、リンク文言の具体化。
- ASD-STE100: 2025年1月版は53ルール＋約900承認語、
  「1語1品詞1意味」。辞書は著作権転載不可。
- WCAG 2.2 SC 3.1.5（AAA）: 高度な読解力を要するなら補足／易しい版を提供。

### 情報設計・デザインシステム

- Information Mapping: 7型版（Concept/Procedure/Principle/Process/Fact/
  Structure/Classification）と古典6型版がある。
- DITA 1.3: トピック指向文書型＋conref で pull/push 再利用。
- GitLab CTRT: Concept を先に、続いて Task/Reference/Troubleshooting。
- MkDocs `nav:` 明示／Docusaurus `sidebarPath` 未指定なら FS 自動生成。
- Write the Docs: ARID、Skimmable / Cumulative / Addressable、Docs as Code。
- GOV.UK: "Plain English is mandatory for all of GOV.UK"、sentence case 見出し。
- USWDS: "Write for the web. Expect users to skim and scan."、18F Content Guide。
- Material Design 3: typography トークン30種、layout ブレークポイント適応。
- Apple HIG 現行: "Be concise."、"Keep visuals and interactions consistent."
- デジタル庁: 情報構造と文書構造の一貫粒度、目次文言と見出し文言の一致。
- NN/g: progressive disclosure、Fitts、recognition over recall。
- Hick の法則の過剰単純化警告（Smashing Magazine）。
- IBM Carbon / Microsoft Fluent: sentence-style capitalization、
  名詞句ラベル、1〜2語の動詞 CTA。

### API・DevEx

- Stripe Quickstarts: 完全な対話型コードサンプル＋スクロール連動ハイライト。
- Twilio Docs: API reference / quickstarts / SDK / multi-language samples を
  入口で分離。quickstart は最短ルートを先に、cURL→SDK へ案内。
- GitHub Docs: README は `.github` / root / `docs` の順で自動表示、
  500 KiB 超で切詰、長文は wiki へ。
- OpenAPI: description は CommonMark 基本構文のみ（MUST は CommonMark-0.27）。

### workspace 内既存資産

- `work/openrustbooks/docs/architecture.md:208-209`: Diátaxis + Google の
  起点参照。外部ガイドへの直接リンクはこの2つのみ。
- `passkey-gateway/docs/documentation-ergonomics-2026-11-26.md`: 前回レポート（deprecated、本レポートが正本）。
- `.agent-bridge/README.md:20-70`: タスク文面・結果の雛形（frontmatter、
  目的、受け入れ条件、検証方法、禁止事項、成果物）。
- `security-review/findings/pipeline.md`: 重大度5段階と指摘テンプレート。
- `security-review/Argus/docs/AGENTS.md`: README（公開・短い）/ docs /
  AGENTS.md の受众分層、結論先述、実測条件の明記。
- 既存スキル: `doc-create`（6テンプレート）、`gemini-doc`（BLUF、
  注入対策）、`yomiyasu`（意味保持・不増補、13分類）、`test-spec`
  （4層基準、Traceability）。

## rag_poc への推奨（前回の6ステップに追加）

1. 情報タイプを frontmatter に1つ付与し、RAG が意図で絞り込めるようにする。
2. 要件記述を `must` / `must not` / `should` / `may` に統一し、
   「〜すること。」のこと止めを避ける。
3. リンク文言から「こちら」を除去し、遷移先を書く。
4. 重要事実（バージョン・前提・注意）は意図的に重複させる（ARID）。
5. 見出しを sentence case／名詞形で統一し、安定アンカーを RAG 引用先にする。
6. docs のナビゲーションは MkDocs なら明示 `nav:`、Docusaurus なら FS
   自動生成のどちらか一方へ統一する。
7. Docs as Code: README/docs の更新を PR ゲートに載せる。
8. HTML 化時は `lang="ja"`、UTF-8、SC 3.1.3/3.1.4/3.1.5 を適用する。

## 出典

### 日本語作法・組版（出典）

- [文化庁 公用文作成の考え方（建議）](https://www.bunka.go.jp/koho_hodo_oshirase/hodohappyo/93650001.html)
- [文化庁 公用文作成の考え方 PDF](https://www.bunka.go.jp/seisaku/bunkashingikai/kokugo/hokoku/pdf/93651301_01.pdf)
- [e-Gov 公文書管理法](https://laws.e-gov.go.jp/api/1/lawdata/421AC0000000066)
- [JIS Z 8301:2019  Mirror](https://kikakurui.com/z8/Z8301-2019-01.html)
- [日本新聞協会 新聞用語集2022年版](https://www.pressnet.or.jp/news/headline/220412_14619.html)
- [朝日新聞出版 用語の手引 改訂第2版](https://publications.asahi.com/product/25669.html)
- [W3C JLREQ
  和欧文間隔](https://github.com/w3c/jlreq/blob/4a084c4ca908c400a35ec4bd07d5bc603b5960c8/docs/spacing_property/spacing_property.md)
- [W3C i18n 言語宣言](https://www.w3.org/International/questions/qa-html-language-declarations) /
  [ルビ](https://www.w3.org/International/questions/qa-ruby) /
  [縦組み](https://www.w3.org/International/articles/vertical-text/) /
  [エンコーディング](https://www.w3.org/International/questions/qa-html-encoding-declarations)

### Plain language / 制御英語（出典）

- [PLAIN: What is plain language](https://plainlanguage.com/what-is-plain-language/)
- [NARA Plain Writing Checklist](https://www.archives.gov/open/plain-writing/checklist.html)
- [IPLF: About plain language](https://www.iplfederation.org/about-plain-language) / [Advancing
  standards](https://www.iplfederation.org/advancing-standards)
- [Clarity: Plain legal language](https://www.clarity-international.org/plain-legal-language/)
- [Simplified Technical English](https://en.wikipedia.org/wiki/Simplified_Technical_English)
- [W3C Understanding SC 3.1.5](https://www.w3.org/WAI/WCAG22/Understanding/reading-level.html)

### 情報設計・デザインシステム（出典）

- [Structured Markdown: Information
  architecture](https://github.com/Final-State-Press/structured-markdown/blob/main/docs_src/concept/information-architecture.md)
- [OASIS DITA 1.3 Overview](https://docs.oasis-open.org/dita/dita/v1.3/dita-v1.3-part0-overview.html) /
  [conref](https://docs.oasis-open.org/dita/dita/v1.3/errata02/os/complete/part1-base/archSpec/base/conref-overview.html)
- [GitLab Topic types](https://docs.gitlab.com/development/documentation/topic_types/) / [Style
  guide](https://docs.gitlab.com/development/documentation/styleguide/)
- [MkDocs nav](https://www.mkdocs.org/user-guide/configuration/#nav) / [Docusaurus
  sidebar](https://github.com/meta/docusaurus/blob/main/website/docs/guides/docs/sidebar/index.mdx)
- [Write the Docs: Docs principles](https://www.writethedocs.org/guide/writing/docs-principles/) / [Docs as
  Code](https://www.writethedocs.org/guide/docs-as-code/)
- [GOV.UK clear
  language](https://guidance.publishing.service.gov.uk/writing-to-gov-uk-standards/writing-guidelines/clear-language/) /
  [Headings](https://design-system.service.gov.uk/styles/headings/)
- [USWDS Design principles](https://designsystem.digital.gov/design-principles/) / [Getting started for
  designers](https://designsystem.digital.gov/documentation/getting-started-for-designers/)
- [Material typography](https://m3.material.io/styles/typography/overview) /
  [Layout](https://m3.material.io/foundations/layout/layout-overview/overview)
- [Apple HIG Design
  principles](https://developer.apple.com/tutorials/data/design/human-interface-guidelines/design-principles.json)
- [デジタル庁 使い方](https://design.digital.go.jp/dads/guidance/how-to-use/) /
  [目次](https://design.digital.go.jp/dads/components/toc/)
- [NN/g Progressive disclosure](https://www.nngroup.com/articles/progressive-disclosure/) /
  [Fitts](https://www.nngroup.com/articles/fitts-law/) / [Recognition vs
  recall](https://www.nngroup.com/articles/recognition-and-recall/)
- [IBM Carbon Content](https://www.carbondesignsystem.com/building-blocks/foundations/content)

### API・DevEx（出典）

- [Stripe Quickstarts](https://docs.stripe.com/quickstarts)
- [Twilio Docs](https://www.twilio.com/docs)
- [GitHub Docs: About
  READMEs](https://raw.githubusercontent.com/github/docs/main/content/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes.md)
- [OpenAPI Specification](https://spec.openapis.org/oas/latest.html)

### workspace 内（出典）

- [openrustbooks architecture.md](../../work/openrustbooks/docs/architecture.md)
- [前回レポート（deprecated、本レポートが正本）](documentation-ergonomics-2026-11-26.md)
- [.agent-bridge/README.md](../../.agent-bridge/README.md)
- [security-review/findings/pipeline.md](../../security-review/findings/pipeline.md)
- [Argus docs/AGENTS.md](../../security-review/Argus/docs/AGENTS.md)
