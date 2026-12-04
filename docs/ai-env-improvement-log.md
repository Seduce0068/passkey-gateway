---
type: Reference
title: "AI 環境 改善ログ"
description: "AI 環境のベストプラクティス/アンチパターンのシグナルを、watch/test/adopt/reject/retire で追跡する台帳。"
tags:
  - ai-environment
  - improvement
  - log
  - best-practices
generated: 2026-12-04T11:00:00+09:00
status: approved
---

## 運用

- 1 行 = 1 シグナル。週次の Observe で 0〜3 件に絞る。
- 決定は `watch` / `test` / `adopt` / `reject` / `retire`。
- `test` は仮説・指標・期限・ロールバックを必ず書く。
- `adopt` は設定・文書・チェックリストへの反映コミットを添える。
- `reject` は理由を残す。同じ提案を繰り返さないため。
- 秘密情報・個人情報は書かない。出典は URL かローカルパスで示す。

## 2026-W49

| 日付 | シグナル | 種別 | 出典 | 決定 | 仮説 / 理由 | 指標 | 結果 | ロールバック |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-04 | DeepSeek V4.1 Flash は High が安定、Max はコスト増 | 公式 + コミュニティ | DeepSeek Thinking Mode / effort ベンチ | adopt | ワーカーは high 既定、max は難所/失敗後だけ | コスト / 軌跡長 | `model-orchestration-review-design.md` に反映 | 不要 |
| 2026-12-04 | Neon は Orchestrator 既定、Claude は独立枠 | 公式 | Antigravity Models / Plans | adopt | Neon planner + DeepSeek worker + Claude 高リスク | 品質 / クオータ | 同上 | 不要 |
| 2026-12-04 | ワーカーは DSH が向く | 実装 + コミュニティ | DSH workflow / dsh-swarm | adopt | goal / fresh context / reasoningEffort を活かす | 成功率 / 反復速度 | 同上 | 不要 |
| 2026-12-04 | 旧パスのスキル複製が正本を上書き | 内部計測 + 公式 | inventory / opencode skills precedence | watch | 12 件を整理するか、意図的 override か確認 | 重複数 / 発見性 | 未着手 | 不要 |
| 2026-12-04 | opencode v2.4.4 が公開（local 2.4.2） | 公式 | GitHub release | watch | 2.4.3 / 2.4.4 の変更点を確認し、アップデート可否を test | 互換性 / 不具合 | 未着手 | 不要 |
| 2026-12-04 | 既存スキル 70 件、旧パス複製 12 件、trigger 未検証 | 内部計測 + 公式 | inventory / opencode skills precedence | watch | 棚卸し・重複整理・新規セッションで trigger 評価 | 重複数 / 発火率 | 未着手 | 不要 |
| 2026-12-04 | opencode の hy4 flash free（無制限）キャンペーン | ユーザー報告 | 未確認 | watch | 期間・枠・データ利用を公式で確認し、低リスク作業で試す | 期間 / 品質 / 失敗率 | 未確認 | 既定モデルへ戻す |
| 2026-12-04 | 無料・高速・枠緩和キャンペーンを追跡する | 設計 | `docs/model-campaign-tracker.md` | adopt | 発見→検証→低リスク活用→終了時撤退を定型化 | 検出漏れ / コスト削減 | スクリプト追加 | 不要 |
| 2026-12-04 | 個人リポジトリは AI 環境の層別資産 | 設計 + 実測 | `docs/ai-environment-assets.md` | adopt | 品質・知識・検索・設定・保守・判断を分けて評価 | 層ごとの鮮度 / 権限 | 文書化 | 不要 |
| 2026-12-04 | `knowledge_concepts` の RAG 検索が動作 | 実測 | Qdrant + ragcore + ruri | adopt | `knowledge` を基準コーパスとして維持 | recall / nDCG | 56 points / 768 dims | 不要 |
| 2026-12-04 | `workflows` を public 化し共有 CI を復旧 | 実測 | GitHub 可視性 / betterleaks | adopt | private 再利用ワークフローの解決失敗を解消 | CI 解決 / 検出 0 | 2 リポジトリで参照復旧 | 可視性を private に戻す |
| 2026-12-04 | ハーネス移行に備え可搬性を測る | 設計 + 計測 | `docs/portability-and-exit-design.md` / inventory | adopt | 正本を標準形式にし、アダプタを薄くする | スコアカード / 移行工数 | 12 スキルがハーネス名を含む | 不要 |
| 2026-12-04 | Google Cloud を読み取り専用で全量監査 | 実測 | `scripts/gcp-readonly-audit.py` | adopt | 変更なしで IAM / API / 資産 / 課金を把握する | high / medium / 未監査 | 7 projects / 154 assets / medium 1 | 不要 |
| 2026-12-04 | 新環境をワンシェルで復元する | 設計 + dry-run | `~/.agents/bin/bootstrap.sh` | adopt | 既存 installer を再利用し、秘密は名前だけ確認 | セットアップ時間 / 失敗数 | dry-run 成功 | 不要 |
| 2026-12-04 | 所有スクリプトの Rust 化を段階化 | 設計 | `docs/rust-conversion-assessment.md` | watch | 定型作業を決定的に実行し、LLM に渡す出力を絞ってトークンを減らす。Shell と外部 skill は残す | 会話トークン / 実行時間 / 保守時間 | パイロット未着手 | Python を残す |
| 2026-12-04 | Gemini API の無料枠は課金・デポジットで拡大しない | 公式 | Pricing / Billing / Free Trial | adopt | Free → Paid は $5 プリペイド。$300 は Gemini API 対象外 | 誤解の訂正 / コスト | 文書化 | 不要 |
| 2026-12-04 | `gemini` / `agy` / `gemini-api` を分離して把握 | 実測 | `docs/gemini-api-cli.md` | adopt | 無料/Pro は `agy`、API は `gemini-api`、`gemini` は Enterprise | 誤用の防止 | `gemini-api` 0.5.1 導入、キー無効を検出 | 不要 |
| 2026-12-04 | AI 環境のエンタープライズ版を新設する | 設計 | `docs/enterprise-policy-edition.md` | watch | core と adapter を分離し、個人要素を持ち込まない | 準備チェック / パイロット | 文書化 | 不要 |
| 2026-12-04 | Muse のポイ活は管理自動化に限定 | 調査 | `docs/muse-point-activities-research.md` | adopt | 申請代行は追跡・IP・本人確認・規約のリスクが高い | リスク / ポイント付与 | 文書化 | 不要 |
| 2026-12-04 | AI エージェントの wallet / 決済基盤を調査 | 調査 | `docs/ai-agent-wallet-and-jpyc-research.md` | watch | JPYC / マイナウォレット / HashPort / MetaMask / Trust Wallet を比較 | 安全性 / 規制 / 実装コスト | 文書化 | 不要 |
| 2026-12-04 | LINE Unifi はリワード／決済の正規導線 | 調査 | `docs/line-unifi-research.md` | watch | Mission & Reward と Unifi Pay を事業者向けに検討。個人は少額 | リワード / 金利 / 規制 | 文書化 | 不要 |

## 次の記入例

| 日付 | シグナル | 種別 | 出典 | 決定 | 仮説 / 理由 | 指標 | 結果 | ロールバック |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| YYYY-MM-DD | 例: 新しい skill の trigger 形式 | 公式 | URL | test | 説明を pushy にすると発火率が上がる | 発火率 / 誤発火 | 2 週間後に記入 | 説明を戻す |
