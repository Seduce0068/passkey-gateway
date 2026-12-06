---
type: Report
title: "クラウドモデルを使った RAG の調査レポート"
description: "埋め込み・生成・再ランク API の仕様、コスト、プライバシー、レイテンシ、ポータビリティ、日本語性能を公式一次情報から調査"
tags:
  - rag
  - cloud
  - embeddings
  - privacy
  - cost
  - japanese
generated:
  by: "lead/swarm-unlimited"
  at: "2026-11-26T19:56:00+09:00"
verified:
  - by: "lead/r6-aggregation"
    at: "2026-11-26T19:56:41+09:00"
status: "stable"
---

## 結論

クラウドモデルの RAG
は十分に実用的ですが、**「どの層をクラウドに置くか」で判断が変わります**。埋め込み・生成・再ランクは独立に選べる一方、検索品質は埋め込みモデルに最も強く左右されます。このセッションのローカル実験では、`qwen2.5:3b`（汎用
2048 次元）の dense は `recall@1=0.1667` / `nDCG@10=0.5384` だったのに対し、日本語特化 `kun432/cl-nagoya-ruri-base`（768 次元）は `1.0` / `1.0`
でした。クラウド埋め込みを選ぶ場合も、日本語性能はベンチマークではなく自コーパスで測る必要があります。

生成側はクラウドのほうがはるかに強力ですが、コストの支配項は**出力トークン**です（gpt-4o は $10.00/1M 出力に対し、埋め込み text-embedding-3-small は
$0.02/1M）。プライバシー面では、有料版は一般に学習に使われませんが、無料版は改善に使われるため本番では課金プロジェクトを使います。

**実測済み（2026-11-26）**: クラウド埋め込みを `rag_poc` の自コーパスへ適用し、
ローカル Ruri との直接比較を実施しました。全量 87 ファイル / 214 チャンク
（`qrels.json` 9 クエリ、repeat=2）の `text-embedding-3-small` は
`nDCG@10=0.8597`（現行定義: 上位10件・ファイル1回、出典: `rag_poc/eval-results-cloud-full.json`）。旧 `0.9034` は全順位ベースの legacy 値。
同一サブセット（6 ファイル / 81 チャンク、`qrels-subset.json` 6 クエリ）では
同モデルが `nDCG@10=1.0`、`qwen3-embedding-8b` が `nDCG@10=0.8978`
（出典: `rag_poc/eval-results-cloud-small-subset.json` /
`rag_poc/eval-results-cloud-qwen3-subset.json`）。
rerank の `nDCG@5=0.8819`（全9クエリ、ideal 修正後）は、Qdrant 投入後の正式パイプラインでは
hybrid が `nDCG@10=0.8681` でした（出典: `rag_poc/eval-results-cloud-full.json` /
`rag_poc/eval-results-cloud-pipeline.json`）。定義差の注意を含め
`## この環境への示唆` に詳細を記載します。

## 調査範囲と方法

- 情報源: 各プロバイダ公式ドキュメント（OpenAI / Azure / Google / Anthropic / Cohere / Voyage / Pinecone / Qdrant）、原典論文（JMTEB LREC
  2026）、OSS ドキュメント（LangChain / LlamaIndex / vLLM / Ollama）。
- 検索ツール: context7 / exa / tavily / web_fetch / GitHub search。DeepSeek API バックエンドの web_search と rustxng は使用禁止。
- 並列度: 8観点を同時起動（上限80 / 深度1 / トータル制限なし、hy4-flash-free）。
- 取得日: 2026-11-26T13:16:59+09:00〜13:20:00+09:00。各主張の出典・原文引用・取得日はサブエージェントの JSON に記録済み。

## 埋め込み API の比較

| プロバイダ / モデル | 次元 | 最大入力 | 価格（1M 入力トークン） | 日本語 |
| --- | --- | --- | --- | --- |
| OpenAI text-embedding-3-small | 1536（dimensions で短縮可） | 8192 | $0.02 | 明示サポートなし |
| OpenAI text-embedding-3-large | 3072 | 8192 | $0.13 | 明示サポートなし |
| Gemini gemini-embedding-001 | 128〜3072（既定 3072） | 2048 | $0.15 | 未確認 |
| Gemini gemini-embedding-2 | 768/1536/3072 | 8192 | $0.20（テキスト） | 100 超言語に含むか未確認 |
| Azure OpenAI text-embedding-3-large | 3072 | 8192 | 別途 Azure 価格 | OpenAI 準拠 |
| Cohere embed-multilingual-v3.0 | 1024（light 384） | 512 | 公式未確認 | `ja` 明示 |
| Voyage voyage-4 / 4-large / 4-lite | 1024 既定（256/512/2048 可変） | 32000 | $0.06 / $0.12 / $0.02 | multilingual のみ |

出典: [OpenAI embeddings](https://platform.openai.com/docs/guides/embeddings)、[OpenAI
pricing](https://developers.openai.com/api/docs/pricing)、[Gemini
embeddings](https://ai.google.dev/gemini-api/docs/embeddings)、[Azure
embeddings](https://learn.microsoft.com/en-us/azure/foundry/openai/how-to/embeddings)、[Cohere
embed](https://docs.cohere.com/docs/cohere-embed)、[Voyage embeddings](https://docs.voyageai.com/docs/embeddings)。

重要な注意点:

- 次元が同じでも異なるモデルの埋め込みは混在させない（Qdrant 公式が警告）。モデル名とパイプライン版をメタデータに記録し、変更時に再埋め込みをトリガーする。
- Cohere の $0.10/1M はサードパーティ記録で、公式価格は未確認。
- Voyage の日本語対応は `multilingual` としか記載がなく、明示言語リストは未確認。

## 生成側の RAG パターン

Anthropic の Contextual Retrieval は、各チャンクの前に文脈説明を付けてから埋め込みと BM25 索引を作る手法で、失敗検索を 49% 削減、reranker 併用で 67% 削減と報告しています（2024
年、[出典](https://www.anthropic.com/research/contextual-retrieval)）。prompt caching を使うと参照文書を 1 回だけキャッシュでき、文脈生成のコストは 1M
ドキュメントトークンあたり $1.02 と試算されています。

同じガイドで「20 万トークン（約 500 ページ）未満なら RAG せず全文をプロンプトに入れるのが最も単純」とも述べられています。まずナレッジ規模を測り、閾値以下なら long context + prompt caching
を比較候補にします。

OpenAI の file search は Responses API のホスト型ツールで、semantic と keyword の両検索を自動実行し、`file_citation`
アノテーションで出典を返します（[出典](https://platform.openai.com/docs/guides/tools-file-search)）。取得件数を絞るとトークンとレイテンシを削減できますが、回答品質が下がる可能性があります。

Google の RAG Engine は取り込み→チャンク化→埋め込み→corpus 索引→検索→生成をマネージド化し、`grounding_supports` で回答セグメントと根拠チャンクを対応付けます。信頼度 0.6
未満のチャンクは出力に含まれず、check grounding API の citation threshold でハルシネーションを含む回答を除外できます。

## コスト

- 埋め込みは初回・再埋め込み・クエリのすべてでトークン単価がかかる（[OpenAI pricing](https://developers.openai.com/api/docs/pricing)）。
- 生成出力が支配的: gpt-4o は入力 $2.50 / 出力 $10.00 / キャッシュ済み入力 $1.25（1M トークン）。
- prompt caching は入力のみ割引。Anthropic は 5 分書き込み 1.25 倍、1 時間 2 倍、キャッシュヒット 0.1
  倍（[出典](https://docs.claude.com/en/docs/about-claude/pricing)）。
- Cohere Rerank 5 は Pro $0.05 / Fast $0.02（1M トークン）。従来型は「1 クエリ＋最大 100 ドキュメント」を 1
  検索単位として課金（[出典](https://cohere.com/blog/rerank-5)）。
- ベクトル DB は storage / reads / writes / egress の 4 メーター。Pinecone Standard は $0.33/GB/月、読み取り $16〜18/100 万 RU、書き込み
  $4〜4.50/100 万 WU（[出典](https://www.pinecone.io/pricing/)）。小規模 PoC では RU 下限が支配しやすい。
- Batch API は OpenAI / Google / Voyage いずれも割引（50% / 50% / 33%）だが完了まで時間を要する。

## プライバシーとコンプライアンス

| プロバイダ | 学習利用 | 既定保持 | ZDR / オプトアウト | リージョン |
| --- | --- | --- | --- | --- |
| OpenAI 有料 | しない | 悪用監視ログ最大 30 日 | ZDR / MAM は承認制、`/v1/embeddings` は ZDR 対象 | プロジェクト単位で選択可、system data は対象外 |
| Anthropic | 明示許可なしはしない | 会話内容は既定保持しない（Covered Models は 30 日） | Legacy ZDR は Covered Models 不可 | `inference_geo` で推論地域指定、保存は米国 |
| Google 有料 | しない | ログ既定最大 55 日 | 課金プロジェクトのみ | `global` エンドポイントは居住地保証なし |
| Cohere SaaS | ダッシュボードでオプトアウト可 | 30 日後に自動削除 | ZDR はエンタープライズ申請制 | GCP US-Central のみ |
| Voyage | **既定で学習ライセンスを取得** | オプトアウトで処理後即削除 | 支払い方法登録＋Admin がダッシュボードで実施 | 米国で処理され得る |

RAG では文書側とクエリ側の**両方**が埋め込み API へ送信されます（Voyage は `input_type=query/document` を推奨）。データ分類と ZDR 設定は両方に適用します。

SOC 2 / ISO 27001 / GDPR は各社 DPA に記載がありますが、OpenAI の SOC 2 レポートは取得した公式テキスト中に明示がなく、Trust Portal での確認が必要です。

## レイテンシとレート制限

- 各社とも RPM / TPM（＋RPD）で制限し、超過時は 429 +
  `Retry-After`（[OpenAI](https://developers.openai.com/api/docs/guides/rate-limits)、[Anthropic](https://platform.claude.com/docs/en/api/rate-limits)、[Google](https://aistudio.google.com/docs/rate-limits)）。
- OpenAI embeddings は 1 リクエスト最大 2048 入力・合計 300,000 トークン、各入力 8192 トークン。
- Anthropic はトークンバケット方式で、短いバーストでも 429 になり得る。キャッシュ済み入力トークンは ITPM に算入されない。
- Cohere Rerank は trial 10 req/min、prod 1,000 req/min。eval で全クエリに掛けると trial は詰まる。
- Voyage は 2,000 RPM、モデル別 TPM。Python クライアントは既定でリトライ 0・タイムアウトなしなので明示設定が必要。
- RAG eval は 15 クエリ × 4 モード ×（warmup + N 回）で LLM 呼び出しが多数回になる。再ランクを含む場合は特にレート設計が必須。

## ポータビリティ

埋め込みモデル変更には全ベクトルの再埋め込みが必要で、元テキスト
（payload またはプライマリ DB）へのアクセスが不可欠です
（[Qdrant 公式](https://qdrant.tech/documentation/tutorials-operations/embedding-model-migration/)）。
Pinecone はインデックス作成後に dimension を変更できません。

回避策:

- コレクションメタデータに `embedding_model` と `pipeline_version` を記録し、変更時に再埋め込みをトリガーする。
- Qdrant の named vectors ＋ dual write ＋ alias 原子的切替で無停止移行する。
- プロバイダ固有クライアントを避け、OpenAI 互換 API ＋ `base_url` /
  `api_key` の設定層をアプリ外に集約する。Azure OpenAI / Amazon Bedrock /
  vLLM / Ollama が OpenAI 互換を提供。
- LangChain / LlamaIndex は共通インターフェースを提供するが、埋め込み空間の互換性は隠蔽されない（LlamaIndex 公式が「変更後は再インデックス必須」と明記）。

## 日本語性能

JMTEB 原典論文（LREC 2026、28 データセット・40 モデル、2025-09-30 評価）では、
sarashina-embedding-v2-1b 平均 76.38、ruri-v3-310m 75.85 に対し
OpenAI text-embedding-3-large は 73.86 でした
（[出典](https://aclanthology.org/2026.lrec-1.588.pdf)）。

ただし注意点が3つあります。

1. 古い 16 データセット版と新しい 28 本版で数値が異なり、平均の取り方も 2 通りある。同じ集計法で比較する。
2. JMTEB の主指標は Retrieval / Reranking が nDCG@10 で、RAG の Recall@k や
   rank1 正解率ではない。原論文でもトップモデルが JAQKET で正解を top-10 に
   入れられなかった例を報告している。
3. 自社コーパス 287 問の実測では JMTEB 順位と MRR@10
   順位がほぼ逆転した例がある（[出典](https://hackde-ai.gameagelayer.com/articles/japanese-embedding-models)）。埋め込み単体ベンチは候補絞り込みにだけ使う。

日本語 RAG の end-to-end 評価では、Gemini が P@1 0.588 / MRR 0.724、
ruri dense only 0.555 / 0.694、OpenAI 0.554 / 0.696 という報告もありますが、
コミュニティ計測であり一次情報ではありません。

## tool use / agentic RAG

Azure の agentic RAG ガイドは、retrieval
をツール化しエージェントが動的に呼ぶ利点を説明する一方、以下を推奨しています（[出典](https://learn.microsoft.com/en-us/azure/architecture/ai-ml/guide/rag/rag-agentic)）。

- ツール数は 20 未満、1 呼び出し 3〜5 チャンク。
- イテレーション上限は 5〜10 回。
- standard RAG 2〜3 秒に対し agentic RAG は 3〜5 回のツール呼び出しで 8〜15 秒。
- 各ツールは攻撃面。入力検証・サニタイズ・最小権限・認証情報の出力禁止。

OpenAI は tool use で汚染テキストによる間接プロンプトインジェクションを
警告し、構造化出力と分離を推奨します。Foundry IQ は knowledge base を
`knowledge_base_retrieve` MCP ツールとして公開しますが、MCP のリスク
（攻撃・カスケード失敗・人間監督の喪失）への警告も兼ねて記載されています。

## この環境への示唆

1. **埋め込みは自コーパス実測で選ぶ**。ローカル Ruri は同一条件下で
   dense recall@1 / nDCG@10 ともに 1.0 を達成済み。クラウド埋め込みも実測済みで、
   `text-embedding-3-small` は全量（87 ファイル / 214 チャンク、`qrels.json` 9 クエリ、
   repeat=1）で `nDCG@10=0.8597`（出典: `rag_poc/eval-results-cloud-full.json`）、
   同一サブセット（6 ファイル / 81 チャンク、`qrels-subset.json` 6 クエリ）では
   `nDCG@10=1.0`（出典: `rag_poc/eval-results-cloud-small-subset.json`）。
   `qwen3-embedding-8b` は同サブセットで `nDCG@10=0.8978`
   （出典: `rag_poc/eval-results-cloud-qwen3-subset.json`）で、単価は安いが
   精度・レイテンシでは `text-embedding-3-small` が上回った。
   旧 `0.9034` は全順位ベースで、`evaluate.py` の上位 10 件・ファイル単位 1 回の
   定義とは直接比較できない（`rag_poc/README.md`）。
2. **生成はローカル継続が無難**。機微な passkey-gateway ドキュメントを外部送信せずに済む。クラウド生成に替えるなら有料版・ZDR・リージョンを明示設定する。
3. **rerank の 5〜6 秒が最大のボトルネック**。クラウド rerank はレイテンシと
   コストのトレードオフを再評価してから導入する。`nDCG@5=1.0` は ideal の
   ファイル重複カウントバグ修正後の値で、旧 0.3608 は過小評価だった
   （出典: `rag_poc/eval-results-cloud-full.json` / `rag_poc/README.md`）。
4. **eval は Batch API へ**。多数回の LLM 呼び出しを同期枠で回すとレート制限に当たる。
5. **tool use は段階的に**。単一索引で解ける質問は standard RAG のままにし、複数情報源が必要な場合だけ agentic 化する。
6. **正式パイプラインでは hybrid が最良**。Qdrant 投入後は hybrid が
   `nDCG@10=0.8681`（出典: `rag_poc/eval-results-cloud-pipeline.json`）。
   旧ベンチ値と定義が異なるため、比較は同定義へ揃えてから行う。

## 未確認事項

- Cohere の公式埋め込み価格（サードパーティ記録 $0.10/1M のみ）。
- OpenAI の SOC 2 レポートの公開場所。
- Gemini 埋め込みの JMTEB 公式スコア（日本語圏で未公表というコミュニティ情報のみ）。
- Cohere / Voyage の JMTEB 公式スコア。

## 参照

- [Anthropic Contextual Retrieval](https://www.anthropic.com/research/contextual-retrieval)
- [OpenAI File Search](https://platform.openai.com/docs/guides/tools-file-search)
- [OpenAI Rate Limits](https://developers.openai.com/api/docs/guides/rate-limits)
- [OpenAI Data / ZDR](https://developers.openai.com/api/docs/guides/your-data)
- [Anthropic API Data Retention](https://platform.claude.com/docs/en/manage-claude/api-and-data-retention)
- [Google AI Studio Terms](https://aistudio.google.com/docs/terms)
- [Google Cloud Data Residency](https://docs.cloud.google.com/gemini-enterprise-agent-platform/resources/data-residency)
- [Cohere Enterprise Data Commitments](https://cohere.com/enterprise-data-commitments)
- [Voyage AI Pricing](https://docs.voyageai.com/docs/pricing)
- [Qdrant Embedding Model Migration](https://qdrant.tech/documentation/tutorials-operations/embedding-model-migration/)
- [Azure Agentic RAG](https://learn.microsoft.com/en-us/azure/architecture/ai-ml/guide/rag/rag-agentic)
- [JMTEB 原典論文](https://aclanthology.org/2026.lrec-1.588.pdf)
