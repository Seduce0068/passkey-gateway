---
type: Playbook
title: "AI 情報収集の方法（発見・検証・定着）"
description: "X / ZENN / Qiita / GitHub などの役割を分け、発見→一次確認→定着の3層で AI 情報を収集・検証・採用する手順。"
tags:
  - ai-environment
  - information-gathering
  - sources
  - review
  - workflow
generated: 2026-12-04T12:55:00+09:00
status: approved
---

## 結論

AI 情報は「どこで探すか」より「どの層で使うか」で分ける。

| 層 | 目的 | 主なソース | 成果物 |
| --- | --- | --- | --- |
| 発見 | 候補を拾う | X、ZENN、Qiita、GitHub Releases、HN、HF、arXiv | URL と 1 行の理由 |
| 検証 | 事実にする | 公式 docs / changelog / release notes、コード、論文、model card | 一次ソースと再現条件 |
| 定着 | 環境を変える | 自分の環境、ベンチ、ログ | 採用/却下と測定結果 |

**X は起点になりやすいが、根拠にはならない。** X で見た話題は、ZENN / Qiita で整理され、
GitHub の release / code で確定する。この順番を固定する。

## 各ソースの役割

| ソース | 役割 | 強み | 弱み | 使い方 |
| --- | --- | --- | --- | --- |
| X（Twitter） | 発見 | 速い、実務者の生の声、障害・ベンチ・tips が先に出る | 権威なし、文脈欠落、誤情報、API 制限 | リストと検索で候補だけ拾う |
| ZENN | 発見・実装例 | 日本語、コード付き、失敗談、トレンド | 宣伝、鮮度ムラ、二次情報 | 公式・コードで裏取り |
| Qiita | 発見・実装例 | 日本語、検索しやすい、入門記事 | 古い記事、コピペ、版の不一致 | 日付とバージョンを確認 |
| GitHub | 一次確認・発見 | コード、release、issue、一次情報 | discovery は弱い、ノイズ | release atom / `gh` / code 検索 |
| 公式ブログ・changelog | 一次確認 | 権威、日付、版、移行手順 | 発表が遅い、PR を含む | 最終判断 |
| モデルカタログ / キャンペーン | 発見・一次確認 | 新モデル、無料・高速・枠緩和 | 期間・条件が変わりやすい | `opencode models` 差分と公式告知 |
| arXiv / HF | 発見・一次確認 | 論文、model card、重み | 実装・運用の情報は薄い | 論文→コード→再現 |
| Hacker News / Reddit | 発見 | 技術者の議論、失敗談、反例 | ノイズ、偏り、RSS 不安定 | 候補発見のみ |
| Discord / Slack | 発見 | 一次に近い、速い | ログ検索が弱い、非公開 | 参加時のみ |

### X が起点になる理由

- リリース、障害、ベンチ、非公式の修正が最初に出る。
- 公式アカウントや開発者の引用が、一次ソースへの入口になる。
- ただし投稿単体では「誰が、いつ、どの版で」が抜けやすい。
- スクリーンショットの転載は劣化する。必ず元投稿か一次ソースへ戻る。

### ZENN / Qiita の使い方

- 日本語の実装例、ハマりどころ、比較記事は強い。
- 記事の日付と対象バージョンを最初に確認する。古い版の手順を最新に適用しない。
- 「動いた」と「設計として正しい」は別。公式 docs とコードで確認する。
- 宣伝目的の記事は、主張と利害関係を分けて読む。

### GitHub の使い方

- 一次情報は release notes、tag、commit、issue、discussion、code。
- discovery は弱いので、X / ZENN / HN で見つけた候補を GitHub で確認する。
- release は Atom で追える: `https://github.com/<owner>/<repo>/releases.atom`
- `gh release list -R <owner>/<repo>`、`gh api repos/<owner>/<repo>/releases` も使う。
- star 数は採用理由にしない。保守状況、issue の対応、ライセンス、依存を見る。

## 3層の方法

### Layer 1: 発見（Scan）

- 毎日 10 分、または週次 30〜45 分。
- 見る順: X リスト → GitHub Releases → ZENN / Qiita → HN / HF / arXiv。
- 記録は「URL、見つけた日、1 行の理由」だけ。本文は読まない。
- 週次の候補は 10〜20 件まで。それ以上は絞る。

### Layer 2: 検証（Verify）

- 候補ごとに一次ソースを開く。
  - 公式 docs / changelog / release notes
  - コード / tag / commit
  - 論文 / model card
- 確認する項目: 日付、バージョン、再現手順、ライセンス、利害関係、反例。
- 一次ソースが見つからないものは「未確認」として保留し、主張にしない。
- 人間にブラウザ操作を指示する場合は、最新 UI を web grounding する
  （`docs/ui-grounding-for-human-instructions.md`）。
- ツール: `context7`（ライブラリ仕様）、`deepwiki`（リポジトリ理解）、
  `gh`（release / issue / code）、`exa` / `tavily`（探索）、Firefox（ログイン必須ページ）。

### Layer 3: 定着（Adopt）

- 台帳に書き、週次では 0〜3 件に絞る。
- **週次では採用しない。** 週次は triage まで。
- 採用は月次。1 回に 1 実験だけ。
- before / after を測る。2 週間で価値が説明できなければ却下。
- 採用したら、元の情報源と測定結果を同じ行に残す。

### Layer 4: 退役（Retire）

- 四半期に情報源・観点・ルールを見直す。
- 3 か月変化のないソースは削る。使わない RSS は外す。
- 古い記事を根拠にしたルールは、一次ソースが更新されたら見直す。

## 週次の手順（30〜45 分）

1. **5 分**: 前回の台帳を開く。未処理と期限切れを確認。
2. **15 分**: Scan。X リスト → GitHub Releases → ZENN / Qiita → HN / HF / arXiv。
   `opencode models` の差分（`scripts/model-catalog-snapshot.py`）も確認する。
3. **15 分**: Verify。候補の一次ソースを開き、根拠をメモ。
4. **5 分**: Triage。0〜3 件を選び、次アクションと期限を書く。
5. **5 分**: 次回の確認日を決める。

## クエリの型

### 日本語

- `<製品> 変更点 2026`
- `<製品> 移行 失敗`
- `<製品> ベンチ 比較`
- `<モデル> 無料 キャンペーン`
- `<プロバイダ> クオータ 緩和`
- `site:zenn.dev <topic>`
- `site:qiita.com <topic>`

### 英語

- `<product> changelog 2026`
- `<product> breaking changes`
- `<product> benchmark`
- `<model> free unlimited campaign`
- `<provider> rate limit increase`
- `site:github.com <topic>`
- `<product> issue <error>`

### X

- `from:<handle>`（公式・開発者）
- `list:<id>`（自分で作ったリスト）
- `min_faves:50`（ノイズ除去）
- `filter:links`（一次ソース付き）
- `-filter:replies`（返信を除外）

### GitHub

- `repo:<owner>/<name> is:issue is:open label:bug`
- `repo:<owner>/<name> is:pr is:open`
- `path:<dir> <symbol>`
- `gh release list -R <owner>/<name>`
- `gh search issues "<query>" --repo <owner>/<name>`

## ツールの使い分け

| 状況 | ツール | 理由 |
| --- | --- | --- |
| ライブラリ / API / CLI の仕様 | `context7` | バージョン付き一次情報 |
| 一般的な最新情報 | `exa` | 意味検索で候補を拾う |
| 日付・ドメイン・カテゴリ指定 | `tavily` advanced | フィルタが必要 |
| 複数ソースの統合・比較 | `tavily` research | 調査専用 |
| 既知 URL の本文 | `webfetch` / `exa` | 一括取得 |
| JS / 表 / ログイン必須 | Firefox MCP | 実ブラウザで確認 |
| OSS の構造・設計 | `deepwiki` | リポジトリ知識 |
| release / issue / code | `gh` | GitHub の一次情報 |
| ローカルコード | `lsp` / `serena` | 意味解析 |

同じ検索を `exa` と `tavily` に重複して投げない。失敗時は別プロバイダを 1 回だけ試す。

## 台帳の形式

`docs/ai-env-improvement-log.md` に次の列を置く。

| 列 | 内容 |
| --- | --- |
| 日付 | 発見日 / 確認日 |
| シグナル | 1 行の主張 |
| ソース種別 | X / ZENN / Qiita / GitHub / 公式 / 論文 / 内部 |
| 一次ソース | URL、tag、commit、版 |
| 影響 | 何が変わるか |
| 労力 | 小 / 中 / 大 |
| 状態 | watch / test / adopt / reject |
| 測定 | before / after、失敗条件 |
| 次アクション | 誰が、いつまでに |
| 期限 | 再確認日 |

## アンチパターン

- X のスクリーンショットを根拠にする。
- ZENN / Qiita の古い版を最新環境にそのまま適用する。
- GitHub の star 数だけで採用する。
- ベンチの条件（モデル、量子化、ハード、プロンプト）を読まずに比較する。
- 同じ話題を複数の検索ツールで重複して調べる。
- 週次で採用まで決める。
- 情報源を増やしすぎて、どれも読まない。
- 一次ソースがない話題を「未確認」と書かずに断定する。

## 情報源の初期セット

| ソース | URL / 方法 | 備考 |
| --- | --- | --- |
| ZENN 全体 | <https://zenn.dev/feed> | RSS |
| ZENN AI | <https://zenn.dev/topics/ai/feed> | トピック RSS |
| ZENN LLM | <https://zenn.dev/topics/llm/feed> | トピック RSS |
| Qiita 人気 | <https://qiita.com/popular-items/feed> | RSS |
| Qiita LLM | <https://qiita.com/tags/llm/feed> | タグ RSS |
| GitHub Releases | `https://github.com/<owner>/<repo>/releases.atom` | リポジトリごと |
| Hugging Face | <https://huggingface.co/blog/feed.xml> | RSS |
| arXiv cs.AI | <https://rss.arxiv.org/rss/cs.AI> | RSS |
| Hacker News | <https://news.ycombinator.com/rss> | RSS |
| OpenAI News | <https://openai.com/news/rss.xml> | RSS |
| モデルカタログ | `opencode models` + `scripts/model-catalog-snapshot.py` | 週次で差分 |
| Anthropic News | <https://www.anthropic.com/news> | RSS なし。Web で確認 |
| X | リスト + 検索 | API 制限が強い。自動収集を前提にしない |
| Reddit | Web / 検索 | RSS は不安定。必要時のみ |

## 既存運用への接続

- 週次の入口: `docs/ai-environment-review-cadence.md`
- ループ設計: `docs/ai-env-self-improvement-loop.md`
- 自動収集: `ai-env-signal-weekly.timer`（月曜 08:00）
- 台帳: `docs/ai-env-improvement-log.md`
- プラグイン・スキル候補: `docs/plugin-review-policy.md`
- モデルキャンペーン: `docs/model-campaign-tracker.md`

## 参照

- [ZENN](https://zenn.dev/)
- [Qiita](https://qiita.com/)
- [GitHub Releases](https://docs.github.com/en/repositories/releasing-projects-on-github)
- [Hugging Face Blog](https://huggingface.co/blog)
- [arXiv cs.AI](https://arxiv.org/list/cs.AI/recent)
