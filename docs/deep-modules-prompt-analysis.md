# 「deepen modules and simplify interfaces」プロンプト分析（2026-11-09）

## 出典

- **Chris（@_khrus）2026-11-07の投稿**（82.2K views）:
  「anti-slop AI coding promptとして最も成功しているのは "deepen modules and simplify interfaces"。
  重複排除と中核機能の集約がうまく、より良い抽象化を実装してくれる。一貫性・バグ修正・**LOC削減**に効く。
  **PRごとにdeepening pass**を回し、**夜間自動化**で滞留メンテを処理している」
  → 元ネタは John Ousterhout『A Philosophy of Software Design』（深いモジュール）。
  https://x.com/_khrus/status/2118971805885239777
- 返信（Asmir）: 「PRごとは良いが、**deepening passは独立コミット**にしてレビュアーが機能差分と混同しないように」
  https://x.com/asmirkn/status/2118981596066054512
- 周辺のコミュニティ実装:
  - Matt Pocockの `/improve-code-base-architecture` Skill: コードベースを走査→HTMLレポートで候補提示→
    ユーザーが選ぶ→grilling（設計質問）→必要なら `codebase-design` Skillで語彙共有。
    `disable-model-invocation: true`（手動起動専用）。「whole-codebase surveyには使うな」と明記。
  - `codebase-design` Skill（zeroes-ones/Skills）: deep module語彙・deletion test・seam・adapter・
    interface minimization・locality・complexity budget。R1〜R8の強制ルール。
  - ai-wiki「Deep Modules (Ousterhout, Applied to AI)」: AI特有の3つの根拠
    ①テスト境界（大きいモジュール＝1つの統合テスト境界）
    ②依存グラフのナビゲーション（AIは密グラフが苦手）
    ③フィードバックループ品質＝AIの能力上限
    放置するとAIは「小さな関数を量産・過剰export・長くなると即分割」で**浅いモジュールを量産**する。

## このプロンプトが引き起こす挙動（機構）

1. コードベースを走査し、**浅いモジュール**を探す
   - 公開APIが多いのに実装が薄い、pass-throughラッパー、getter/setter過多、
     同じ変更で一緒に変わるのに離れた場所にあるコード（locality違反）、テスト境界が細切れ。
2. **深いモジュール**へ再構成する
   - 小さなファイル/関数を統合、公開メソッド/exportを削減、内部実装を隠蔽、
     狭いインターフェースに集約、関連コードをco-locate、seam/adapterを導入。
3. テスト・呼び出し側を新インターフェースに合わせて更新する。

## 期待される結果（ポジティブ）

- 重複排除・中核ロジックの集約・一貫性向上
- 公開サーフェス縮小→理解・テスト・AIナビゲーションが容易
- 統合テスト境界が明確になり、バグがモジュール内で捕まる
- 結果としてLOC削減・変更コスト低下（投稿者の主张）
- 夜間/PRごとの定期パスで「浅いモジュールの増殖」を抑える

## 失敗モード（ネガティブ）

| リスク | 内容 |
|---|---|
| 神モジュール化 | 「深く」を誤解し、巨大で責務過多なモジュールに統合 |
| 公開API破壊 | 外部利用者・他パッケージの呼び出しを壊す（互換性制約なし） |
| 挙動変更 | テスト不足のままリファクタし、静かに挙動が変わる |
| 不完全なリファクタ | シグネチャ変更と呼び出し側修正の不一致、ビルド/テスト破損 |
| 巨大diff・レビュー困難 | 機能変更と混在、コンフリクト増（独立コミット推奨の理由） |
| 過剰適用 | 触っていないコードまで改変、churn・コスト増 |
| 抽象化の誤り | seam/abstractを誤り、後で剥がす大工事に |
| 指示の常時化 | AGENTS.md等に常時指示として入れると、全タスクが「リファクタ」に引っ張られ、確認や停止が増える |

## 安全に使う条件（コミュニティの実践）

1. **Skill/コマンドとして手動起動**（常時指示にしない）。Zedなら`disable-model-invocation: true`。
2. **レポート先行**：候補・根拠・before/after・推奨度を出させ、**承認後に編集**。
3. **スコープ限定**：直近の変更・ホットスポット（git log）に限定。repo全体調査はしない。
4. **挙動不変**：テストを先に実行→リファクタ→再度テスト。公開APIは原則維持（変更は別承認）。
5. **独立コミット**：「refactor(deepen): ...」として機能差分と分離。
6. **計測**：公開メソッド/export数、depth（振る舞い行数/公開面）、LOC、テストカバレッジで前後比較。
7. **除外**：生成コード・外部契約・ドメイン境界の再設計・グリーンフィールド初期。

## 本環境への示唆

- グローバルAGENTS.mdに**常時ルールとして書かない**。既存の自律性・承認ルールと衝突し、
  「毎回リファクタ提案→確認→中断」の原因になり得る。
- 使うなら**手動Skill**として `deepen`（または`improve-architecture`）を追加し、
  レポート→承認→独立コミット→テストの手順を固定する。
- まずは**テストのあるリポジトリ**（jarvis Rustなど）で**レポートのみ**試すのが安全。
