---
type: Report
title: "Autoresearch Engineering（Gemini 4 Neon 自己改善ループ）のファクトチェック"
description: "X の長文コース「Autoresearch Engineering」を、Karpathy の autoresearch、Gemini 4 Neon、Shopify、Harris ベンチマークと照合する。"
tags:
  - autoresearch
  - gemini
  - fact-check
  - evaluation
  - ai-agent
generated: 2026-12-04T18:00:00+09:00
status: approved
---

## これは何か

X の **Argona（@Argona0x）** が 2026-12-01 に投稿した長文コース。
Karpathy の `autoresearch` を、プロンプト・ランディングページ・コールドメール・
スクリプトの改善に一般化する、という内容。

- 公式 Google のコースではない。
- 元ネタは **Andrej Karpathy の `karpathy/autoresearch`**（2026-03-06 公開、101k stars）。
- 元リポジトリは **単一 GPU で nanochat の学習を自動改善する**もので、
  プロンプトや LP の改善ツールではない。コースはその考え方を一般化したもの。
- コースの「3ファイルループ」（`target.py` / `eval.py` / `program.md` / `results.tsv`）は
  元リポジトリの `prepare.py` / `train.py` / `program.md` を一般向けに置き換えたテンプレート。

## 元ネタの事実

| 項目 | 確認結果 |
| --- | --- |
| `karpathy/autoresearch` | 実在。2026-03-06 作成、101,022 stars（2026-12-04 時点） |
| 目的 | 単一 NVIDIA GPU で nanochat の学習コードをエージェントが自動改善 |
| 編集するファイル | `train.py` のみ。`prepare.py` は固定、`program.md` は人間が編集 |
| 評価 | 5 分固定の学習、`val_bpb`（低いほど良い） |
| 1 晩の実験数 | 約 100 回（12 回/時 × 8 時間） |
| 必要なもの | NVIDIA GPU（H100 で検証）、Python 3.10+、uv |

**重要**: 元ネタは「LLM の学習研究」であり、一般のプロンプトや LP の改善ではない。
コースの「3ファイル」は応用テンプレートで、Karpathy の公式手順ではない。

## ファクトチェック

| 主張 | 判定 | 根拠・補足 |
| --- | --- | --- |
| Karpathy の autoresearch は 2026-03、100k stars | **ほぼ正確** | 2026-03-06 作成、101k stars |
| Gemini 4 Neon は 2026-11-18 公開 | **正確** | Google 公式ブログ 2026-11-18 |
| Neon は $3/$15、cached $0.15（95% 割引）、1M context | **正確** | 公式 pricing。Free tier では使えない |
| Neon で 100 回のループが $4.65 | **概算** | トークン量・キャッシュ率次第。公式の固定価格ではない |
| Antigravity + Google AI Pro $19.99/月で追加コスト 0 | **条件付き** | Pro の 5 時間 / 週次クォータ内。無制限ではない |
| `agy --model gemini-4-neon --effort high` | **バージョン次第** | 手元の `agy` は `gemini-4-neon-high` などの ID を列挙。`agy models` で確認 |
| Shopify の Tobi Lütke が 974 テストで 53% 高速化 | **正確（ただし overfit 注記）** | Liquid の parse+render が 53% 高速、alloc 61% 減。Tobi 自身が「somewhat overfit」と投稿 |
| Neon が 52 分で 92% の改善、$1.74 | **特定ベンチマークでは正確** | Harris の H100 10 時間比較。API コストのみで GPU 代は含まない |
| Fable 5.2 より 7.6 倍安い | **特定ベンチマークの派生** | 同じ地点に Fable は $13 / 2.5 時間、Neon は $1.74 / 52 分。一般則ではない |
| Opus 5.5 より 1.76 倍強い | **特定ベンチマークでは正確** | held-out の改善量。モデル一般の優劣ではない |
| MacBook $0 で Apple の autocorrect を 91.02% vs 49.66% | **実在するが独立検証なし** | @anshuc の GPT-5.6 Sol + MLX の取り組み。数値は本人投稿ベース |
| Karpathy が「5,000 人が自己改善ループを回す」と言った | **不正確（要約）** | 原文は「約 5,000 人が frontier-grade システムに内部アクセスできる」。自己改善ループの実行者ではない |
| コード背景不要・10 分でセットアップ | **誇張** | ループ自体は簡単だが、**良い評価関数**とガードレールの設計に技術的判断が要る |

## 技術的な評価

この手法の本質は「自己改善 AI」ではなく、**固定された評価関数に対する自動探索（hill climbing）**。

1. 編集してよいファイルを 1 つに限定する。
2. 評価関数を別ファイルに固定し、エージェントに触らせない。
3. 1 回の変更を小さくし、スコアが上がったら残し、下がったら git で戻す。
4. 結果を `results.tsv` に記録する。
5. 15〜20 回で止め、隠しテストで最終確認する。

これは**自動 A/B テスト / 進化的探索**に近い。モデルが自分を作り変えるわけではない。
「評価できるもの」には強いが、「評価できないもの」（ブランド、芸術性、大きな製品判断）には弱い。

### 有効なガードレール

- 評価関数を read-only にし、実行前にハッシュを確認する。
- 隠しテストを 5〜10 件用意し、最終候補だけ通す。
- 1 回の変更を小さくし、スコアが 2 点以上上がった場合だけ採用する。
- 15〜20 回、連続 5 回失敗で停止。
- 変更は git worktree / 専用ブランチで行い、失敗したら破棄する。
- エージェントに本番設定・秘密情報・破壊的コマンドを触らせない。
- テストが 60 秒を超えるとキャッシュが切れ、コストが増える（5 分キャッシュ）。

## リスク

| リスク | 内容 |
| --- | --- |
| 評価関数の改ざん | エージェントが `eval.py` を書き換えて 100 点にする |
| 過学習 | 可視テストに最適化し、隠しテストで落ちる |
| 報酬ハッキング | スコアは上がるが、人間の意図と違う方向に最適化する |
| コスト/クォータ | キャッシュ切れ、xhigh、長時間ループでクォータを消費 |
| 破壊的操作 | エージェントがファイル・設定・本番環境を変更する |
| 著作権/規約 | 生成物・スクレイピング・外部 API の利用条件 |
| 誤った一般化 | 特定ベンチマークの結果を「モデルの一般性能」と誤解する |

## この環境での適用

手元には `agy`（Antigravity CLI）と Gemini 4 Neon があり、`gemini-4-neon-high` などの
モデル ID を確認できる。適用するなら、次の順が安全。

1. **プロンプト / スキル**の改善（20 件の実入力、フォーマット・必須項目・長さ）。
2. **ドキュメント**の整合性（リンク切れ、用語、重複）。
3. **RAG のクエリ書き換え**（qrels に対する recall / nDCG）。
4. **userscript のセレクタ耐性**（保存済み DOM に対するテスト）。
5. **コードの性能改善**（既存テストが green のまま、ベンチが改善）。

最初から本番設定や認証・決済・データ削除を触らせない。
`eval.py` は read-only、隠しテスト、git worktree、15 回上限、連続 5 回失敗で停止。

## 結論

- 元ネタと主要な数値は**実在する**。ただし多くは**特定のベンチマーク**の結果で、一般則ではない。
- コースは「Karpathy の autoresearch を一般向けに拡張した教材」であり、公式 Google のコースではない。
- 手法自体は有用。**評価関数を設計できるか**が価値の大半で、プロンプトのコピペではない。
- 「コード背景不要・10 分」は誇張。評価関数・ガードレール・隠しテストの設計に技術的判断が要る。
- まずは **1 つのプロンプトかドキュメント**で、15 回・隠しテスト付きの小さなループを試すのがよい。

## 参照

- [karpathy/autoresearch](https://github.com/karpathy/autoresearch)
- [Gemini 4 Neon（Google
  公式）](https://blog.google/innovation-and-ai/models-and-research/gemini-models/introducing-gemini-4-neon/)
- [Gemini 4 Neon モデル（AI Studio）](https://aistudio.google.com/docs/models/gemini-4-neon)
- [Shopify Engineering: Autoresearch isn’t just for training models](https://shopify.engineering/autoresearch)
- [Simon Willison: Shopify Liquid 53% faster](https://simonwillison.net/2026/Mar/13/liquid/)
- [Harris: neon-autoresearch](https://github.com/harris-nyc/neon-autoresearch)
- [Karpathy の AI gap 投稿（Business Insider
  要約）](https://www.businessinsider.com/andrej-karpathy-ai-gap-widening-usage-2026-10)
