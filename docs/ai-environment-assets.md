---
type: Reference
title: "AI 環境を構成する個人リポジトリと外部手法の棚卸し"
description: "workflows / knowledge / Policy / rag-poc / 設定リポジトリ / Jev / Lean を、AI 環境のどの層で使うか、何に留意するかで整理する。"
tags:
  - ai-environment
  - assets
  - rag
  - workflows
  - formal-verification
  - personal-repos
generated: 2026-12-04T14:00:00+09:00
status: approved
---

## 結論

挙げられたリポジトリは、AI 環境の**別々の層**を担う資産である。
プラグイン候補として一括で扱うのではなく、層ごとに採否・鮮度・権限を決める。

| 層 | 資産 | 役割 |
| --- | --- | --- |
| 品質ゲート | `workflows` | CI / 検証の共通化 |
| 知識 | `knowledge` / `Policy_discussion_casualconversation` | RAG コーパス、文書資産 |
| 検索 | `rag-poc` | ローカル RAG エンジン |
| 設定 | `grobalOpencodeSettings` / `dsh-config` | 設定の正本・復元資料 |
| 保守 | `system_all_update` | ホスト更新 |
| 判断 | Jev | 型付き確率判断（外部 API） |
| 形式検証 | Lean | 重要ロジックの証明 |
| クラウド | Google Cloud | プロジェクト / IAM / API / 課金 / 資産 |

移行・脱出の設計は `docs/portability-and-exit-design.md` を正とする。
正本は標準形式で持ち、ハーネス固有の設定は薄いアダプタに閉じ込める。

Google Cloud の状態は `docs/gcp-readonly-audit.md` と
`scripts/gcp-readonly-audit.py` で読み取り専用に棚卸しする。

組織へ持ち込む場合の分離・統制は `docs/enterprise-policy-edition.md` を正とする。

## 資産ごとの評価

### `workflows`

- 役割: 個人 Rust リポジトリの共通 CI（fmt / check / test / clippy / audit / extra gates）。
- 使い方: 各リポジトリから `rust-gates.yml` を呼ぶ。AI 環境の品質ゲートとして有効。
- 留意:
  - 2026-12-04 に **public** 化した。private な再利用ワークフローの解決失敗は解消。
  - 公開前に `betterleaks git` / `dir` と個人情報 grep で検出 0 を確認。
  - `gpui-task-manager` / `bitwarden-gpui-poc` の vendoring を外し、共有参照に戻した。
  - 公開リポジトリなので、秘密・個人情報・内部 URL を置かない。
  - `workflows` 自体の変更は全リポジトリに波及する。タグ/SHA 固定とロールバックを維持する。
- 状態: **use（public）**

### `knowledge`

- 役割: OKF 文書と RAG コーパス（4 ファイル / 56 チャンク）、Rust スキル。
- 使い方: `rag-poc` の最小コーパスとして検証する。`qrels.json` で recall / nDCG を測る。
- 留意:
  - コーパスが小さい。一般知識の検索には不足する。
  - `~/references`（21,036 ファイル）は混ぜず、別コレクションにする。
  - 文書の `stale_after` と commit を manifest に残す。
- 状態: **use（RAG の基準コーパス）**

### `Policy_discussion_casualconversation`

- 役割: 政策・技術・社会課題のメモ、雑談、ADR、レポート（58 文書）。
- 使い方: 政策・法務・設計の文脈を引く RAG コーパス。OKF メタデータで絞れる。
- 留意:
  - 意見・雑談・未確定の議論を含む。事実として扱わない。
  - 機密・個人情報・外部に出せない記述が混ざる可能性がある。
  - ローカル埋め込み + ローカル Qdrant を既定にし、クラウド埋め込みは公開可能な文書だけ。
  - 引用時は文書の `status` と日付を確認する。
- 状態: **candidate corpus（ローカル限定）**

### `rag-poc`

- 役割: Rust 製のローカル RAG。llama-server / クラウド埋め込み + Qdrant。
- 使い方: `ingest` → `query` → `evaluate`。`hybrid` を既定候補にする。
- 留意:
  - PoC。本番運用には health check、再 ingest、コレクション分離、アクセス制御が足りない。
  - 埋め込みモデルと次元を固定する。変更時は再 ingest と評価が必要。
  - Qdrant と llama-server の起動順・停止時の挙動を確認する。
  - `hybrid-rerank` はこのコーパスでは遅く精度も落ちた。評価なしで有効化しない。
  - 秘密・個人情報を含むコーパスはクラウド埋め込みに送らない。
- 状態: **test / use（ローカル限定）**

### `grobalOpencodeSettings`

- 役割: opencode のグローバル設定、agents、commands、skills、plugins、MCP のミラー。
- 使い方: 設定の差分確認、復元、他端末への配布。
- 留意:
  - 正本は `~/.config/opencode` と `~/.agents`。リポジトリはミラーであり、双方向同期しない。
  - 秘密情報（API キー、トークン）を含めない。`mcp.json` はローカル限定。
  - スキルの旧パス複製・ precedence の逆転に注意する。
  - 同期方向（ローカル → リポジトリか、リポジトリ → ローカルか）を決める。
- 状態: **use（参照・バックアップ）**

### `dsh-config`

- 役割: DSH の設定・環境情報のサニタイズ済みバックアップ。
- 使い方: 新環境の復元、profile / MCP / patch の差分確認。
- 留意:
  - 実行時設定ではない。値をそのまま適用しない。
  - サニタイズ済みのため、実値は環境変数や秘密ストアから復元する。
  - 現行の `~/.dsh` と drift する。復元前に差分を確認する。
- 状態: **use（復元資料）**

### `system_all_update`

- 役割: Kubuntu / Termux の一括更新（apt / snap / flatpak / rustup / npm など）。
- 使い方: バックアップ後の定常保守。dry-run とログを確認してから実行する。
- 留意:
  - カーネル・Node・Rust・Docker の更新は AI スタックを壊しうる。
  - 実行前にバックアップ、実行後に `dsh` / `opencode` / MCP の smoke を行う。
  - 稼働中の長時間タスクと重ねない。ロールバック手順を用意する。
- 状態: **use（保守）**

### Gemini CLI / Antigravity CLI / Gemini API CLI

- `gemini`（旧 CLI）0.49.0 はインストール済みだが PATH 外。
  Enterprise Code Assist / 旧 API・Vertex キー向け。最新は 0.72.0。
- `agy`（Antigravity CLI）1.5.23 は PATH 上で認証済み。
  Free / Google AI Pro / Ultra の対話利用はこちら。
- `gemini-api` 0.5.1 はステートレスな API CLI。今回導入した。
  `GEMINI_API_KEY` が現在無効（`API_KEY_INVALID`）なので、キーの再発行が必要。
- 詳細: `docs/gemini-api-cli.md`

### Jev（TypeSafe の System One model）

- 役割: 状態と質問から型付きの確率判断を返す。文章生成はしない。
- 使い方の候補:
  - タスクのリスク分類（低 / 中 / 高）
  - 承認が必要かの判定
  - レビュー観点の取捨
- 留意:
  - 外部 API。入力データの送信・課金・保持条件を確認する。
  - `confidence` は「正解確率」ではない。閾値はアクションごとに設定する。
  - 高確率=自動、中=レビュー、低=人間、の 3 経路にする。
  - バイアス・順序効果・低資源言語の弱さがある。最終判断に使わない。
  - 公式表記は `Jev`。`JEV` は公式略称ではない。
- 状態: **watch / test（低リスクの判断補助のみ）**

### Lean

- 役割: 重要ロジックの形式仕様と証明。
- 使い方の候補:
  - passkey-gateway のゲート判定を小さな純粋モデルとして証明する。
  - ポリシー判定の音性・完全性を確認する。
- 留意:
  - 対象を絞らないと工数が爆発する。一般の AI 出力の正しさは証明できない。
  - `lake build --wfail` と `#print axioms` を CI / ローカル検証に加える。
  - 形式化した規則が意図した方針を表しているかは別途レビューする。
  - Rust 実装とは差分ランダムテスト（DRT）で対応付ける。
- 状態: **watch / test（重要ロジック限定）**

## RAG の運用モデル

```text
knowledge / Policy / references
        │  build_corpus（frontmatter 除去、manifest）
        ▼
   corpus + manifest（repo, path, commit, date, license, sensitivity）
        │  chunk（300 / overlap 50） + embedding
        ▼
   Qdrant collection（public / private / sensitive を分離）
        │  hybrid query（keyword + dense）
        ▼
   MCP / CLI（read-only）→ opencode / DSH
```

### コレクション分離

| コレクション | 内容 | 埋め込み | 公開範囲 |
| --- | --- | --- | --- |
| `knowledge_concepts` | `knowledge` の公開文書 | ローカル可 | ローカル |
| `policy_private` | `Policy` のメモ・雑談 | **ローカルのみ** | ローカル |
| `references` | `~/references` の技術文書 | ローカル可 | ローカル |
| `public_docs` | 公開 docs / 公式 | クラウド可 | 必要なら公開 |

- 秘密・個人情報・未公開の議論は `policy_private` に隔離する。
- クラウド埋め込みは `public_docs` だけ。送信前に秘密パターンを検査する。
- コレクション名に埋め込みモデルと次元を含める（例: `knowledge_ruri768_v1`）。

### 更新と評価

- 文書の commit / date を manifest に残す。`stale_after` を過ぎたら再確認。
- 再 ingest はコレクションを別名で作り、評価後に alias を切り替える。
- `qrels.json` で recall@1 / nDCG@10 を測る。モデル・チャンク・検索モード変更時に再評価。
- 評価なしで rerank やモデル変更を入れない。

### アクセス

- Qdrant と RAG API は `127.0.0.1` のみ。外部公開しない。
- リモート端末から使う場合は、既存のパスキーゲート / Cloudflare Access の内側に置く。
- RAG は read-only。書き込み・削除の API を持たせない。

### 実測（2026-12-04）

| コレクション | points | 次元 | 評価 |
| --- | --- | --- | --- |
| `knowledge_concepts` | 56 | 768 | `knowledge` の基準コーパス。qrels あり |
| `knowledge_full` | 88 | 8 | 検証用。次元が小さく本番検索には使わない |
| `refs_full` | 432,139 | 8 | 検証用。`~/references` の全量だが 8 次元で実用検索には使わない |

- Qdrant は `127.0.0.1:6333` で稼働。
- llama-server は `127.0.0.1:8090` では未稼働（2026-12-04 14:00 時点）。
  ローカル埋め込みの再 ingest / query には起動が必要。
- 8 次元のコレクションはテスト用。**本番の検索経路に接続しない**。
- 2026-12-04 の実測: `ruri-F16` を 8090 で起動し、`knowledge_concepts` に
  `Pin<&mut Self>` を hybrid 検索すると、`rust-async-book.md` の Pinning 節が
  上位に返った。検索経路は動作する。確認後、llama-server は停止した。

## Jev / Lean の位置づけ

- Jev は **判断の補助**、Lean は **重要ロジックの証明**。どちらも AI 環境全体の代替ではない。
- Jev の出力は確率であり、閾値と人間レビューが前提。認証・決済・法務の最終判断に使わない。
- Lean は対象を小さく切る。ゲート判定・ポリシー判定のような純粋関数から始める。
- Jev + Lean の接続は研究段階。形式化の妥当性と証拠の真偽は別問題として残る。

## 横断の留意点

| 観点 | 確認すること |
| --- | --- |
| 正本 | `~/.agents` / `~/.config/opencode` / `~/.dsh` とリポジトリの同期方向 |
| 鮮度 | commit / date / `stale_after` / 再 ingest |
| プライバシー | ローカル埋め込み、コレクション分離、秘密検査 |
| ライセンス | AGPL / MIT / 上流の条件。RAG コーパスの再配布条件 |
| 評価 | qrels、acceptance test、Jev の閾値、Lean の証明 |
| CI | `workflows` の access、vendoring、タグ固定 |
| 復元 | `dsh-config` / バックアップ / RAG コレクションの再構築 |
| ロールバック | 設定、モデル、インデックス、システム更新 |

## 優先アクション

1. `workflows` の access を直すか public 化するか決める。
2. `knowledge` + `Policy` を別コレクションで RAG に投入し、qrels を拡張する。
3. `rag-poc` を MCP ツール化し、opencode / DSH から read-only で引けるようにする。
4. `grobalOpencodeSettings` / `dsh-config` の同期方向と復元手順を固定する。
5. `system_all_update` の前後に AI スタックの smoke を追加する。
6. Jev はリスク分類 1 タスクで試験し、閾値と人間レビューを決める。
7. Lean はゲート判定の小さなモデル 1 つから始める。

## 関連

- `docs/personal-repos-review.md`
- `docs/service-combination-matrix.md`
- `docs/integration-review-design.md`
- `docs/jev-lean-systems-development-research-2026-11-26.md`
- `docs/model-campaign-tracker.md`
