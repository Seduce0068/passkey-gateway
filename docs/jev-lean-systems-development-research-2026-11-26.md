---
type: Report
title: "JEV（Jev）と Lean をシステム開発に活用する方法の調査レポート"
description: "TypeSafe AI の Jev と Lean 形式検証の直接統合事例、実装パターン、リスク、この環境への適用案を一次情報から調査"
tags:
  - jev
  - lean
  - formal-verification
  - decision-model
  - systemone
generated:
  by: "lead/swarm-unlimited"
  at: "2026-11-26T19:54:57+09:00"
verified:
  - by: "lead/r6-aggregation"
    at: "2026-11-26T19:54:57+09:00"
status: "stable"
---

## 結論

「意思決定AIモデルの JEV」は、米 TypeSafe AI が 2026-09-15 に早期公開したモデル **Jev**（TypeSafe の呼称は System One
model）を指します。大文字の「JEV」は公式表記ではなく、名称は経済学者 William Stanley Jevons に由来する固有名詞です。Jev は文章を生成せず、状態と質問を受け取って型付きの確率判断を返します。

Jev と Lean を組み合わせる方法は、実際に存在します。中核となるのは Eventum 社が 2026-11 に公開した事例で、Jev が臨床メモから 14 個の判断を下し、通常コードがそのうち 9 個を証拠に変換し、Lean
が「その証拠が正しいと仮定したときに決定手続きが仕様を満たすこと」を証明します。ただしこの証明は証拠の真偽自体と、形式化した規則が意図した方針を表していることを保証しません。公開された Lean ファイルは独立レビュー前で、Jev
側の接続コードは公開されていません。

Jev 単独と Lean 単独の活用は、それぞれ既に実績があります。Jev 側は API の型付き判断と閾値による human-in-the-loop ルーティング、Lean 側は AWS Cedar や Microsoft Aeneas
による本番コードとの差分的ランダムテスト（DRT）です。両者を接続する一般パターンとして、AlphaProof 型の「検証器を報酬・ゲートにする」設計や、ポリシー文書から検証器を合成する事例も確認できました。

この環境で最初に試すなら、Lean のツールチェーンを導入し、passkey-gateway の Caddy ゲート判定を小さな純粋モデルとして証明し、`lake build --wfail` と `#print axioms`
をローカルの検証手順に加えるのが最小の作業です。Jev の API 利用は外部送信と課金を伴うため、この調査では実際の呼び出しは行っていません。

## 調査範囲と方法

- 情報源: TypeSafe 公式ブログ・ドキュメント・OpenAPI、arXiv 原典、Nature 論文、AWS Open Source Blog、Microsoft Research、GitHub の公式リポジトリと
  README、WHO Fact sheet、日本語の技術記事。
- 検索ツール: exa / tavily / GitHub search / web_fetch / context7。グローバル AGENTS.md §16 に従い、DeepSeek API バックエンドの `web_search` と
  `rustxng` は使用していません。
- オーケストレーション: `swarm-unlimited` 完全無制限プロファイルの `swarm-research`。R1 で 4 観点、R2 で 8 観点、R3 で 4 観点、R4 で 4 観点を並列起動し、R6
  で親が集約しました。同時起動は最大 8、深度 1、トータル起動数は制限なし、モデルは `hy4-flash-free` です。
- 取得日: 2026-11-26T19:33:42+09:00 を各エージェントの取得時刻として統一しました。実際の取得は同日 19:33〜19:54 の間です。
- 除外範囲: PDF 本文の全文検索、非公開リポジトリ、本番設定への Lean 証明の組み込み。Jev API の実呼び出しは「とりあえず GO で API キー無しでやって」という指示を受けて実施しました。Lean
  ツールチェーンは調査後に導入し、`lean4checker` は未導入です。

## JEV の特定と公式事実

| 項目 | 確認できた内容 | 出典 |
| --- | --- | --- |
| 製品名 | Jev（先頭のみ大文字） | [公式ブログ](https://typesafe.ai/blog/introducing-system-one-models-and-jev)、[公式 Docs](https://docs.typesafe.ai/introduction) |
| 名称の由来 | William Stanley Jevons。略語ではない | 公式ブログの FAQ |
| モデル種別 | System One model。型付き確率決定モデル | [公式 Docs](https://docs.typesafe.ai/concepts/system-one) |
| 最新バージョン | Jev 1.14（モデル ID `jev-1.14.0`、2026-10-14 から提供） | [公式 Models](https://docs.typesafe.ai/models) |
| 価格 | 入力 $0.042/1M トークン、出力無料 | 公式 Models / 公式ブログ |
| 公式 SDK | Python と JavaScript/TypeScript、および HTTP API | [公式 SDK](https://docs.typesafe.ai/sdk.md) |
| 公式資料内の大文字 JEV | 0 件（`llms-full.txt` 100,304 バイト、OpenAPI、Docs を走査） | 公式資料の取得文字列 |

日本語では Jev / JEV / jev の表記揺れがあります。大文字を使う記事がありますが、公式由来ではありません。大文字の JEV は医学分野では日本脳炎ウイルス（Japanese encephalitis
virus）の確立した略語であり、[WHO の Fact sheet](https://www.who.int/news-room/fact-sheets/detail/japanese-encephalitis)
で確認できます。初期調査で見つかった JavaFest の「Judgment–Evaluation–Value」という別フレームワーク説は、敵対的検証の再検索で該当する一次情報が見つからず、未確認としました。

「略語ではない」ことを明示する否定表現は公式資料になく、人名由来の記述からの間接推定です。日本語の総称「判定モデル」「意思決定モデル」も非公式で、TypeSafe は System One model、OpenAI は Decisions
API（`POST /v1/decisions`）と呼びます。

## Jev + Lean の直接統合

### Eventum の臨床ルール事例

[Eventum のブログ](https://www.eventum.ai/blog/jev-makes-the-judgments-lean-proves-the-logic) と公開リポジトリ
`EventumAI/lean-clinical-rule` が、ユーザーが探している活用方法の直接事例です。

データの流れは次のとおりです。

1. Jev が臨床メモに 14 個の狭い yes/no 質問を投げ、確率を返す。
2. 通常コードがそのうち 9 個を、年齢・リスク因子・透析・スタチンなどの証拠に変換する。片方の回答が 0.7 以上でもう片方が 0.3 以下の場合だけ「確定」とみなす。残りの 5 個はレビュー用に残す。
3. Lean は Cond から Evidence へのレポートを JSON で読み、決定手続きが仕様を満たすことを証明する。

証明の範囲は限定的です。`Report.SoundFor` は「レポートが確定と呼ぶものは患者について真である」という仮定で、患者に対する健全性（`start_sound`
など）はこの仮定の下でのみ成り立ちます。ただし、`start_iff` や `unresolved_blocks_start` はこの仮定なしで成り立つため、全定理が仮定に依存すると読むのは誇張です。Jev
が証拠を正しく読み取ったかと、形式化した規則が意図した臨床方針を表しているかの 2 点は、Lean では証明できません。透析条件を落とした規則を Lean が受け入れる例が、規則妥当性の限界として示されています。

リポジトリは 5 ファイル（`Part7.lean` / `README.md` / `TwoCheckers.lean` / `cases_example.json` / `lean-toolchain`）のみで、Core Lean
4.35.0、mathlib 依存なし、`#print axioms` は `propext` / `Classical.choice` / `Quot.sound` です。ライセンスは未設定で、単一コミット、独立 Lean
レビューは未実施です。Jev 側の接続コードはリポジトリに含まれず、公開されていません。

### Eventum 以外の事例

R2 と R3 の探索で、Eventum 以外にも Jev と Lean を結ぶリポジトリが見つかりました。

| リポジトリ | 内容 | 評価 |
| --- | --- | --- |
| `jesyspa/jev-lean` | Jev に証明ステップの順位付けをさせる実験的タクティク。著者は汎用自動証明器ではないと明記 | 実験の参考 |
| `adamtopaz/jevhammer` | Jev による証明状態ガイダンス付きフィニッシングタクティク | 再利用候補（要フォーク保守） |
| `adamtopaz/jevpilot` | Lean 4 製の Jev API クライアント。jevhammer の唯一の依存 | 依存として再利用可 |
| `adamtopaz/jevhammer_benchmark` | 1,024 目標の比較ベンチマーク | 設計の参考 |
| `ilumn/jev-proof-selector` | Jev の補題選択ベンチマーク | 評価ツールとして参考 |
| `RevanthM/lean-jev-bridge` | 確率的提案の後ろに決定論的カーネルを置く合成プロトタイプ | 実装の再利用は避ける |
| `endomorphosis/JevOps` | Jev をゲートとして使うカーネル。証明権限ではない。AGPL-3.0 | 要件不一致 |
| `samth/sf-lean-automation-bench` | jev-lean ハーネスを Software Foundations に適用したベンチ | R2/R3 の列挙から漏れていた追加事例 |

性能主張の扱いに注意が必要です。jevhammer の state-guidance ablation では、Fresh Jev は Fixed order に対して +1.56 percentage points、97.5% 区間
[−0.76, +3.80] で、本文自身が「固定順序への優位を確立しない」と述べています。一方で full LeanHammer との比較では +7.62 points、95% 区間 [+5.34, +9.91]
の差を報告しています。独立した `sf-lean-automation-bench` では、非 Jev の Waterfall が最も多くの課題を証明し、Jev ありとなしで jev-lean の証明数は同じ 247 でした。Jev
の証明支援効果は比較軸によって結論が変わります。

Jev と Coq/Rocq、Isabelle/HOL、Agda、Dafny、Verus を直接統合した事例は、今回の走査範囲では見つかりませんでした。GitHub code/repo search と arXiv API
のメタデータ検索に限定しており、PDF 本文の全文検索は未実施です。

## Lean をシステム開発に使う一般パターン

### 本番コードとの対応付け

AWS は認可ポリシー言語 Cedar で verification-guided development を実践しています。Lean で実行可能な形式モデルを作って性質を証明し、Rust の本番実装とは DRT で照合します。証明 LOC
とモデル LOC の比は約 3.4:1（5,714 / 1,673）で、最も複雑だった validator soundness の証明は 4,686 LOC と 18 人日でした。全証明のチェックとモデルのコンパイルに 185 秒、Rust
のコンパイルとテストに 45 秒かかります。これらは同じ操作の比較ではありません。

CI は最小化した fuzz コーパスをすべての PR でテストとして実行し、言語変更や大きな機能は Lean モデルと証明の更新、および 2 日以上の nightly DRT 無失敗が続くまで experimental
として扱います。証明構築中に Lean モデルの validator 定義の非停止バグが見つかりましたが、DRT はそのバグを取りこぼしています。証明由来で見つかったバグは 4 件、DRT/PBT 由来は 21 件です。

Microsoft の Aeneas は Rust の MIR を Charon 経由で LLBC に抜き出し、純粋な Lean モデルへ翻訳します。SymCrypt では 16.7 KLOC の Rust に対して 237 KLOC の
Lean で安全性、panic-freedom、機能正確性を確立しました。ただし対象は post-quantum cipher suites を支える部分で、SymCrypt 全体ではありません。「初期 6 ヶ月が agent 1
週間になった」という記述には、数日の人間レビューが含まれ、著者は生産性向上の定量化を明示的に避けています。unsafe、生ポインタ、interior mutability、并发は未対応で、サイドチャネルは検証範囲外です。

### 検証器を報酬や判定条件にする設計

Nature に掲載された AlphaProof は、Lean を検証可能な RL 環境として使い、autoformalize した約 8,000 万件の形式問題で学習しました。2024 年の IMO では非幾何 5 問のうち 3
問を解き、AlphaGeometry 2 と合わせて銀メダル相当の 28/42 点でした。複数日.compute を要し、問題文の形式化は手作業でした。

システム開発への転用例として、`interwhen` は自然言語のポリシー文書から verifier を合成します。Lean 版では、ポリシーの形式仕様、検証器、検証器が仕様ルールに対して sound かつ complete
であるという機械検査済み証明を順に生成します。τ²-bench telecom ドメインで Qwen3-30B の完了率が 32% から 87% に上がったと報告していますが、条件は solo mode と Avg@4 です。z3 版は
SMT による別経路で、Lean のカーネル証明とは保証の性質が異なります。

MIT の修論では、APPS 派生の Dafny データセットで verified reward が 2.2% から 58.1% に上がった一方、仕様の弱点を突く specification hacking
が見つかりました。著者はフィルタ後の指標で verified pass rate が 9.7% から 31.1% になったと報告しています。58.1% を単独で達成性能として引用するのは誤読です。

## Jev の実装上の制約とリスク

### API の形

1 回の呼び出しには `state` と `questions` を渡し、質問ごとに 1 回答が返ります。質問型は Choice、Score、Noul、Box で、回答は指定した選択肢上の確率分布です。選択肢外の値は返りません。`POST
https://api.typesafe.ai/v1/systemone` に `Authorization: Bearer` ヘッダで呼び出します。回答型は SDK が質問から推論します。

`confidence` は確率分布の集中度であり、選択した答えが正しい確率ではありません。Choice では `(3 × 最大確率 − 1) / 2` で計算されます。高確率なら自動実行、中確率ならレビュー、低確率なら人間へ回す、という
3 経路の設計が推奨されます。閾値はアクションごとに設定する必要があります。

### 性能主張の但し書き

独立ベンチマークでは、Jev は IMDB、SST-2、HellaSwag、ARC で 95〜99% でした。これは 37 データセットのうち 4 つだけです。Qwen に対して 37 中 27 で勝ちましたが、Qwen が勝った 9
件はいずれも bootstrap 区間内で統計的に有意ではありません。低資源言語、きめの細かいラベル、ルーブリック判定では性能が落ちます。二値確率には閾値調整が必要で、UNFAIR-ToS の micro-F1 は 0.50 から 0.75
に上がりました。結果は `jev-1.13.0` に限ります。

バイアス事例研究では、conjunction 課題 30 件・15,000 回答でルール違反が 53.96% でした。順序効果は課題によって異なり、edited zero-risk 課題では 34.0 percentage
points（95% CI [28.10, 40.09]）低下しましたが、conjunction の正解確率の差は −7.10 points でした。誤答した場合でも confidence は 94.28% と 95.42%
と高く、較正が群単位の性質であることを示しています。いずれも arXiv preprint で、journal-ref はありません。

TypeSafe 自身も `model-jaggedness` ページで、選択肢順、間接参照を要する課題、数値精度を既知の弱点として挙げています。算術や日付比較はコード側で行うよう明記しています。

## この環境への適用案

このワークスペースには Jev と Lean の既存資料はありません。Rust プロジェクト（`gpui-task-manager`、`cordis-rs`）と、fmt → check → test → clippy → audit →
vet → markdownlint の共通検証ループがあります。

最初の実験は既存の `rust-gates.yml` を変更せず、独立した小さな Lake パッケージで行います。手順は `lake new lean-gate-poc`、定理 1 本、`lake build
--wfail`、`#print axioms` です。信頼前提は `propext` / `Classical.choice` / `Quot.sound` の 3 つだけに固定します。この手順は 2026-11-26 に
`/tmp/lean-gate-poc` で実行済みで、`lake build --wfail` が成功し、`#print axioms` は「does not depend on any axioms」を返しました。未使用変数がある場合は
`_h` のように名付けると `--wfail` を通せます。

検証対象の候補は passkey-gateway の Caddy ゲート判定です。「Host が不正なら 400」「未認証ならサインインへ 302」「正しい Host かつ認証済みだけアップストリームへ」の 3 命題を Bool
モデルで証明します。Caddy 構文自体の形式的意味は未確認なので、実テキストとの対応は手動レビューで担保します。

Lean の導入は公式の elan（`curl https://elan.lean-lang.org/elan-init.sh -sSf | sh`）を使います。この操作は 2026-11-26 に実行済みで、`elan 4.4.0` /
`Lean 4.36.0` / `Lake 5.0.0` が `$HOME/.elan/bin` に導入され、`$HOME/.profile` に PATH が追記されました。mise の `lean` エイリアスは asdf
プラグインにマップされていますが、そのプラグインはメンテナ募集状態で Lean 4 対応は未確認です。CI 化には `leanprover/lean-action@v1` に `build-args: "--wfail"` を渡す 1
ジョブから始めます。この環境では GitHub Actions の課金制約が継続しているため、課金問題が解消するまでローカルの検証ループに組み込みます。

## 確認済み事実と未確認事項

確認済み

- Jev の公式表記、由来、バージョン、価格、API の形と質問型。
- Eventum の Jev + Lean 事例の構成、証明の範囲と限界、公開ファイルの状態。
- Eventum 以外の Jev + Lean リポジトリの存在と、その性能主張の条件。
- Cedar と Aeneas の開発フロー、工数、限界。
- この環境への Lean ツールチェーン導入（elan 4.4.0 / Lean 4.36.0 / Lake 5.0.0）と、PoC の `lake build --wfail` 成功・公理ゼロの確認。
- Jev の実呼び出し（TypeSafe キー無し・OpenCode Go キーのみ、HTTP 200）とレスポンススキーマ（`noul` / `choice` / `confidence` / `probabilities` /
  `usage.opencode`）。

未確認

- Jev の公式な「略語ではない」という否定表現。人名由来からの推定です。
- JavaFest の「Judgment–Evaluation–Value」フレームワークの実在。
- Eventum の Jev 側接続コードの内容と、Lean ファイルの独立レビュー結果。
- Jev と Coq/Rocq、Isabelle、Agda、Dafny、Verus の直接統合。走査範囲を限定しています。
- PDF 本文の全文検索と、非公開リポジトリ内の事例。
- `lean4checker` による外部再検証。この環境には未導入です。
- Caddy の実テキストと Bool モデルの対応。形式的意味は未確認で、手動レビューが必要です。
- mise の asdf-lean プラグインによる Lean 4 の対応状況。

## 推奨される次の一手

1. elan の導入と `lean-gate-poc` での `lake build --wfail` / `#print axioms` は完了済みです。
2. Caddy ゲート判定の 3 命題を小さな Bool モデルで証明し、実設定との対応をレビューする。
3. `lean4checker` を導入して外部再検証を CI ゲートに加える。
4. Jev を試す場合は、まず Playground で型付き質問の挙動を確認し、API 利用は用途と課金を確定してから行う。
5. Jev を本番経路に置くなら、選択肢順の再確認、無関係情報の除去、算術のコード側実行、アクション別の閾値設定をゲートにする。
6. 証明を自動生成するなら、生成結果を必ず Lean カーネルで再検証し、仕様自体の健全性を別途レビューする。specification hacking の報告を忘れない。

## 参照

- [TypeSafe: Introducing System One models and Jev](https://typesafe.ai/blog/introducing-system-one-models-and-jev)
- [TypeSafe Docs: Models / Confidence / Model jaggedness](https://docs.typesafe.ai/models)
- [Eventum: Jev makes the judgments, Lean proves the
  logic](https://www.eventum.ai/blog/jev-makes-the-judgments-lean-proves-the-logic)
- [arxiv 2609.37647: Jev benchmark](https://arxiv.org/abs/2609.37647)
- [arxiv 2609.32160: Early evidence map](https://arxiv.org/abs/2609.32160)
- [arxiv 2610.19619: Are AI Decision Models Biased?](https://arxiv.org/abs/2610.19619)
- [AWS: Lean into verified software
  development](https://aws.amazon.com/blogs/opensource/lean-into-verified-software-development/)
- [arxiv 2407.01688: Cedar verification-guided development](https://arxiv.org/abs/2407.01688)
- [Aeneas: Verifying Rust cryptography in
  SymCrypt](https://www.microsoft.com/en-us/research/blog/verifying-rust-cryptography-in-symcrypt-from-standards-to-code/)
- [Nature: AlphaProof](https://www.nature.com/articles/s41586-025-09833-y)
- [arxiv 2602.11202: interwhen](https://arxiv.org/abs/2602.11202)
- [arxiv 2605.30914: Verifiable AI 修論](https://arxiv.org/abs/2605.30914)
