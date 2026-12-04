---
type: Playbook
title: "可搬性と脱出設計（ハーネス・サービス移行）"
description: "ハーネスやサービスの陳腐化・値上げ・新サービス登場に備え、正本・アダプタ・移行手順・脱出テストを設計する。"
tags:
  - portability
  - exit-strategy
  - migration
  - lock-in
  - ai-environment
generated: 2026-12-04T14:30:00+09:00
status: approved
---

## 目的

ハーネスやサービスは、いつか陳腐化する。値上げ、障害、規約変更、新サービスの登場、
提供終了は普通に起きる。そのとき**短期間で移行でき、最悪は元に戻せる**状態を保つ。

ただし、汎用化を目的化しない。抽象化しすぎると、どのハーネスでも動かない
「何もしない層」ができる。**正本を標準形式で持ち、アダプタを薄く保つ**のが原則。

## 原則

1. **正本はハーネス非依存**の形式で持つ（Markdown / JSON / SKILL.md / MCP）。
2. **アダプタは薄く**。ハーネス固有の設定は生成・変換で作る。
3. **能力名でルーティング**する（planner / worker / reviewer / retrieval / browser）。
   製品名をプロンプトやスキルに直書きしない。
4. **標準を優先**する（MCP、ACP、Agent Skills、OpenAPI、JSON Schema、Markdown）。
5. **データはエクスポート可能**な場所に置く。 proprietary なセッションだけに置かない。
6. **秘密は OS のキーリング / 環境変数**。設定ファイルやリポジトリに置かない。
7. **移行コストを測る**。移行できない状態を「ロックイン」として記録する。
8. **抽象化は 3 例から**。2 例で共通化すると、早すぎる抽象になる。

## 資産の分類

| 層 | 正本 | ハーネス固有 | 移行リスク |
| --- | --- | --- | --- |
| 指示 | `~/.agents/AGENTS.md` | opencode / DSH の追加指示 | 低（テキスト） |
| スキル | `~/.agents/skills/**/SKILL.md` | 各ハーネスの skill 配置 | 中（tool 依存） |
| MCP | `~/.agents/mcp.json` | opencode / DSH の設定形式 | 中（transport / auth） |
| プロファイル | `~/.agents/profile/*.md` | Gemini / Muse の適用 | 低（テキスト） |
| 知識 | `docs/` / `knowledge` / `Policy` | RAG のコレクション | 中（埋め込み・索引） |
| 設定 | テンプレート + 生成 | `opencode.jsonc` / `cordis.patch.yml` | 高（形式差） |
| セッション | エクスポート / バックアップ | 各ハーネスの保存形式 | 高（未検証） |
| 秘密 | キーリング / env | 各ハーネスの資格情報 | 高（再発行） |
| CI | `workflows` | GitHub Actions | 低（YAML） |

## 能力ベースのルーティング

製品名ではなく、能力で呼ぶ。

| 能力 | 現在の実装 | 代替候補 |
| --- | --- | --- |
| planner | Gemini 4 Neon | Claude Opus / 新モデル |
| worker | DSH + DeepSeek V4.1 Flash | opencode / 新ハーネス |
| reviewer | DeepSeek / Claude | 別プロバイダ |
| retrieval | `rag-poc` + Qdrant | 別 RAG / ベクトル DB |
| browser | Firefox MCP / Playwright | 別ブラウザ自動化 |
| notify | ntfy / Web Push | 別通知 |
| handoff | プロンプトプロキシ / `.agent-bridge` | 別キュー |

- プロンプトには `planner` / `worker` と書き、設定で実体を差し替える。
- モデル ID は 1 箇所の alias に寄せる。
- ハーネス固有の機能（plugin、goal、workflow）は**クリティカルパスに置かない**。
  使う場合も、代替の CLI / ファイル経路を用意する。

## 脱出トリガー

次のいずれかが起きたら、移行評価を開始する。

- 提供終了・deprecation・API の破壊的変更
- 値上げ、クォータ縮小、レート制限の悪化
- 障害・データ損失・セキュリティインシデント
- データ利用・保持・学習ポリシーの変更
- 新サービスが品質・速度・コストで明確に優位
- 特定ハーネスでしか動かない資産が増えた
- エクスポート不可、または復元テストに失敗した

## 移行ランヘン

### 1. 評価

- データをエクスポートできるか。
- API / CLI / MCP / ACP があるか。
- スキル・プロンプト・MCP がそのまま動くか。
- 認証・課金・規約は許容できるか。
- 移行工数とロールバック工数。

### 2. パイロット

- 代表 2〜3 タスクを旧新で並行実行する。
- 品質、latency、コスト、失敗率を比較する。
- 1 週間、旧を主、新を副で走らせる。

### 3. アダプタ

- 設定を生成する薄い変換を書く。
- 能力名 → 実装の alias を追加する。
- ハーネス固有機能はフラグで隔離する。

### 4. カットオア

- クリティカルパスから順に切り替える。
- 旧経路を 2 週間残す。
- 失敗時の戻し方を先に決める。

### 5. 検証

- build / lint / test / 実機確認。
- セッション・履歴・記憶の復元。
- 認証・通知・RAG・バックアップの smoke。

### 6. 退役

- 旧設定・トークン・フックを削除またはアーカイブ。
- ドキュメントと台帳を更新。
- 学んだ移行コストを記録する。

## 可搬性テスト（四半期）

| テスト | 合格条件 |
| --- | --- |
| スキルを 2 ハーネスで実行 | 同じ入力で同等の出力、tool 依存が明記されている |
| 同じ MCP サーバを 2 ハーネスで使用 | 同じ tool 名・引数で動く |
| RAG を CLI / MCP で検索 | 同じコレクションから引用付きで返る |
| セッションをエクスポート / 復元 | 直近 1 セッションが読める |
| 設定をテンプレートから再生成 | 差分が説明できる |
| 秘密をキーリング / env から復元 | リポジトリに秘密がない |
| 旧ハーネスなしで 1 日過ごす | クリティカルタスクが完結する |
| 新環境を 1 コマンドで構築 | `docs/bootstrap-new-environment.md` の dry-run / apply が通る |

## スコアカード

各項目 0〜2 点。合計 14 点中 10 点以上を維持する。

| 項目 | 0 | 1 | 2 |
| --- | --- | --- | --- |
| データ輸出 | 不可 | 手作業 | コマンドで可能 |
| 設定の再生成 | 不可 | 手作業 | テンプレートから生成 |
| スキル可搬性 | 固有 | 一部 | 標準形式で動く |
| MCP 可搬性 | 固有 | 一部 | 標準 transport |
| 認証の復元 | 不可 | 手作業 | キーリング / env |
| セッション復元 | 不可 | 一部 | エクスポート済み |
| ロールバック | 不可 | 手作業 | 手順化済み |

## 現状のギャップ（2026-12-04）

- 正本スキル 70 件のうち **12 件がハーネス名を含む**（heuristic）。
  移行時にアダプタが必要。
- 旧パスのスキル複製が **12 件**。source precedence の逆転がある。
- `opencode` / DSH のセッションエクスポート・復元は未検証。
- Gemini アプリ / Muse / Antigravity は公開 API が未確認。プロンプトプロキシが脱出経路。
- RAG は Qdrant 依存。コレクションのエクスポート / 再構築手順を固定する必要がある。
- `workflows` は public 化済み。CI の移行は比較的容易。
- `dsh-config` / `grobalOpencodeSettings` は復元資料だが、同期方向が未固定。

## アンチパターン

- すべてのハーネスを包む「万能アダプタ」を先に作る。
- 2 例だけで抽象化する。
- ハーネス固有の plugin / goal / workflow をクリティカルパスにする。
- セッション・履歴を proprietary な場所だけに置く。
- モデル名・プロバイダ名をプロンプトに直書きする。
- 秘密を設定ファイルに置く。
- エクスポート・復元を一度も試さない。
- 移行を「そのとき考える」で先送りする。

## 関連

- `docs/ai-environment-assets.md`
- `docs/cross-agent-invocation-design.md`
- `docs/ai-info-collection-method.md`
- `docs/model-campaign-tracker.md`
- `docs/rust-conversion-assessment.md`
- `docs/enterprise-policy-edition.md`
- `docs/ai-env-self-improvement-loop.md`
