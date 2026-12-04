---
type: Playbook
title: "組み合わせ・統合レビューの設計"
description: "プラグイン・ツール・サービスの単体ではなく、認証・データ・バージョン・障害時の組み合わせをレビューする。"
tags:
  - integration
  - combinations
  - review
  - contracts
  - failure-modes
generated: 2026-12-04T12:00:00+09:00
status: approved
---

## 目的

単体では動くプラグイン・ツール・サービスも、組み合わせると壊れる。
認証、データの流れ、バージョン、権限、障害時の挙動、コストを**組み合わせ単位**で確認する。

## 対象

- ハーネス: opencode / DSH / Antigravity / Gemini / Muse
- 相互呼び出し: opencode / DSH / Claude Code / Codex / Gemini API / Muse / Antigravity
  （ACP・CLI・MCP・プロンプトプロキシ）
- 実行環境: モデル、subagent、worker、plugin、skill
- 接続: MCP、OAuth、Bearer、Access、Webhook、CLI
- 外部: Cloudflare、GitHub、Google Cloud、HA、gcalcli
- 端末: PC / Android、ブラウザ、userscript
- 基盤: Tunnel、WAF/BIC、backup、systemd timer

## 方法

### 1. インベントリ

- コンポーネント、インターフェース、所有者、バージョンを列挙する。
- 認証方式（OAuth / Bearer / Access / パスキー / サービス トークン）を記録する。
- データの流れ（会話、コード、予定、記憶、秘密）を記録する。

### 2. 依存グラフとクリティカルパス

- 主要な利用経路を 5〜10 本に絞る。
- 各経路の入口・通過点・出口・認証・タイムアウトを書く。
- 経路ごとに「壊れたら何が止まるか」を 1 行で書く。

### 3. 契約

| 契約 | 確認すること |
| --- | --- |
| インターフェース | API/MCP のスキーマ、必須項目、エラー形式 |
| 認証 | トークンの発行元・audience・scope・期限・更新 |
| バージョン | 互換範囲、固定、破壊的変更の予定 |
| データ | 誰が所有し、どこに保存し、誰が読めるか |
| 障害 | タイムアウト、リトライ、冪等性、フォールバック |
| レート | 上限、429、待機、バースト |

### 4. 組み合わせの選び方

- 全組み合わせは試さない。**ペアワイズ**で主要な 2 要素を網羅する。
- 認証・データ・決済・破壊的操作は、2 要素ではなく**3 要素**まで試す。
- 新規プラグイン・新バージョン・認証変更があった組み合わせを優先する。
- 過去に壊れた組み合わせは回帰対象として残す。

### 5. 試験

- 正常系: クリティカルパスを 1 本ずつ end-to-end で通す。
- 契約: MCP/HTTP のスキーマとエラー形式を確認する。
- 認証: 許可・拒否・期限切れ・誤 audience を試す。
- 障害: MCP 停止、タイムアウト、429、トークン失効、バージョン不一致。
- 否定: 未認証、不正入力、過剰権限、別ホスト。
- 証拠: バージョン、環境、シナリオ、結果、ログを残す。秘密は載せない。

### 6. 失敗モード

- FMEA 形式で「失敗モード / 影響 / 検知 / 回避 / 復旧」を書く。
- 単一障害点、暗黙の依存、リトライ storm、部分成功を重点的に見る。
- 認証・データ・課金の失敗は重大度を上げる。

## クリティカルパス（例）

| 経路 | 通過点 | 壊れたとき |
| --- | --- | --- |
| 対話 → コード | opencode → model → tools → fs/shell | 作業不能 |
| 長い並列作業 | DSH → goal/subagent → MCP → worker | 反復が止まる |
| 相互呼び出し | opencode ↔ DSH ↔ Claude Code / Codex | 委譲が止まる |
| 相互呼び出し（UI のみ） | 任意 → プロンプトプロキシ → Muse / Antigravity / Gemini アプリ | 人間中継が詰まる |
| 知識検索 | corpus → embedding → Qdrant → MCP → agent | 文脈が引けない / 古い文書を引く |
| 形式検証 | Lean モデル → 証明 → Rust 実装の DRT | 証明と実装が乖離する |
| 判断補助 | Jev API → 閾値 → 人間レビュー | 誤判断・外部送信・較正ズレ |
| 記憶 | Gemini → memory-gw → memory-mcp → DO | 文脈が失われる |
| 家庭 | Gemini/Muse → MCP relay → HA | 家電操作が止まる |
| 予定 | gcalcli → Google OAuth → Calendar API | 予定の読み書きが止まる |
| 公開面 | 利用者 → パスキーゲート → app/code/ha | 入口が閉じる |
| ブラウザ | userscript → Firefox/Edge → Google/Gemini | UI 改変が効かない |
| バックアップ | timer → external disk → restore | 復旧不能 |

## 高リスクの組み合わせ

- OAuth + Bearer + Access + HA トークンの多層認証
- DSH alpha + プラグイン + MCP のバージョン差
- memory のトークン ローテーション + 各ハーネスの profile
- WAF/BIC + MCP クライアントの User-Agent
- Claude の独立枠 + Antigravity の Orchestrator
- Gemini Skill + アプリ全体のカスタム指示
- userscript + ブラウザ更新 + Violentmonkey
- backup + 秘密 + restore
- RAG private corpus + クラウド埋め込み
- Jev の外部送信 + 閾値 + 人間レビュー
- Lean の証明 + Rust 実装のドリフト

## 頻度

| 頻度 | 内容 |
| --- | --- |
| 月次 | 依存グラフの差分、新規組み合わせ、クリティカルパスの smoke |
| 四半期 | 契約レビュー、ペアワイズ行列、障害注入、アップグレード計画 |
| 随時 | 新プラグイン/サービス、認証変更、大型アップデート、インシデント後 |

## 成果物

- 組み合わせ行列: `docs/service-combination-matrix.md`
- 統合レビュー: `docs/integration-review-YYYY-QN.md`
- 失敗モード: 同レビュー内の FMEA 表
- 改善ログ: `docs/ai-env-improvement-log.md`

## アンチパターン

- 単体テストの成功を統合の成功とみなす
- 全組み合わせを試そうとして疲弊する
- バージョンを固定しない
- 認証の境界をまたぐテストをしない
- 障害時の挙動を確認しない
- 証拠にバージョン・環境を残さない
- 秘密をテスト記録に載せる
- UI しかないサービスをスクレイピングで自動化する

## 参照

- 相互呼び出し: `docs/cross-agent-invocation-design.md`
- 組み合わせ行列: `docs/service-combination-matrix.md`
- プラグイン・スキル: `docs/plugin-review-policy.md`
