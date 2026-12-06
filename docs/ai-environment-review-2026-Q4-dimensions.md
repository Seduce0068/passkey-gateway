---
type: Report
title: "AI 環境レビュー 2026-Q4 観点ブリーフ"
description: "固定観点をやめ、公式・コミュニティ・内部計測・フレームワークから 2026-Q4 に必要な 11 観点を選定した。"
tags:
  - ai-environment
  - review
  - dimensions
  - 2026-q4
generated: 2026-12-04T10:30:00+09:00
status: approved
---

## 目的

AI 環境レビューの観点を固定せず、2026-Q4 に必要な観点を事前調査から選ぶ。
11 観点はスターターセットであり、今回は根拠に基づいて取捨選択・重み付けした。

## 方法

1. 公式ドキュメントを確認: opencode（skills / agents / MCP）、MCP セキュリティ、
   Agent Skills 仕様、モデル提供元の changelog。
2. コミュニティの合成知見を確認: AGENTS.md の肥大化、スキル/MCP の増殖、
   サブエージェントの検証、プラグインの供給網。
3. フレームワークに照合: ISO/IEC 25010、OWASP ASVS、Nielsen のヒューリスティック、
   SRE Golden Signals、WCAG。
4. 内部計測: `~/.local/share/ai-env-review/2026-12.md`、`~/.agents` の設定、
   `mcp-sync`、systemd timers、直近のインシデント。

## ベースライン（2026-12-04）

| 項目 | 値 |
| --- | --- |
| opencode / DSH | v2.4.2 / 0.2.3-alpha.3 |
| Node / Python | 26.13.1 / 3.14.4 |
| グローバル AGENTS.md | 197 行 / 14,728 B |
| opencode AGENTS.md | 124 行 / 9,989 B |
| スキル | 70（Antigravity symlink 91、破損 0） |
| 旧パスのスキル複製 | 12 |
| MCP 正本 / DSH web | 17 / 12 |
| `@latest` の未固定参照 | 3 ファイル |
| バックアップ/一時ファイル | 74 |
| コマンド / エージェント | 15 / 5 |

## 選定した観点

| # | 観点 | 重み | 選んだ理由 | 主な根拠 |
| --- | --- | --- | --- | --- |
| 1 | 指示予算とコンテキスト経済 | 1.5 | AGENTS.md・スキル・MCP の説明が毎回の推論コストと指示追従性を決める | 公式 skills/MCP、コミュニティの肥大化警告、内部サイズ |
| 2 | スキルのライフサイクルと発見性 | 1.3 | 70 スキル、12 の旧パス複製、source precedence の逆転 | opencode skills の precedence、内部計測 |
| 3 | MCP の構成と最小権限 | 1.3 | 17 サーバ、未固定 3 ファイル、MCP の context 消費と攻撃面 | opencode MCP、MCP Security Best Practices |
| 4 | エージェント委譲と検証品質 | 1.2 | 5 エージェント、subagent の権限・隔離・独立検証が品質を左右 | opencode agents、コミュニティの検証独立性 |
| 5 | 設定の整合性とドリフト | 1.2 | 正本・profile・harness の差分、秘密の履歴混入、バージョン固定 | `mcp-sync`、過去の secret 事案 |
| 6 | 観測性とフィードバックループ | 1.0 | 失敗の見えなさは最も高くつく。日次/週次/月次の監視を評価 | SRE Golden Signals、既存 timers |
| 7 | UX・快適さ・割り込み耐性 | 1.0 | タスク紛失、通知、キーバインド、エラー表示が集中を左右 | 本人の不満、Nielsen、AGENTS.md の TODO 規則 |
| 8 | 出力・文書品質 | 0.8 | 日本語、OKF、出典、不確実性、読みやすさ | 既存の文書規約、コミュニティの明確性原則 |
| 9 | プラグイン・スキル・拡張の提案/供給網/フォーク | 1.1 | 著名/新興のプラグイン・スキル・コマンド・エージェント・MCP の発見、不要なものの却下、OSS の上流追従、最小フォーク | plugin-review-policy、plugin-candidates、MCP の local server compromise |
| 10 | マルチハーネス parity | 0.8 | opencode / DSH / Antigravity / Gemini / Muse の差がドリフトを生む | 12 vs 17 サーバ、symlink、profile 分岐 |
| 11 | 公式・コミュニティ整合 | 0.9 | 非推奨・新パターン・アンチパターンの取り込み遅れを防ぐ | 公式 changelog、コミュニティ合成 |
| 12 | モデル編成とクオータ規律 | 1.1 | Neon / DeepSeek / Claude の配役、Claude の独立枠、規約・データの扱い | Antigravity のモデル表・Plans、Anthropic 公式、DeepSeek レジストリ |
| 13 | 組み合わせ・統合 | 1.1 | 単体で動いても、認証・データ・バージョン・障害時の組み合わせで壊れる | integration-review-design、service-combination-matrix、BIC/DSH/opencode の事例 |

## 各観点の焦点

### 1. 指示予算とコンテキスト経済（1.5）

- 見るもの: AGENTS.md の行数/バイト、重複、パス列挙、スキル/MCP の説明量、圧縮。
- 今期: グローバル 197 行 / 14.7 KB を維持しつつ、重複と「パスの列挙」を削る。
- 合格: 200 行 / 15 KB 以内、重複 0、能力ベースの記述、段階的開示。

### 2. スキルのライフサイクルと発見性（1.3）

- 見るもの: 正本、source precedence、旧パス複製、説明の trigger、評価、廃止。
- 今期: `~/.config/opencode/skills` の 12 複製を整理する。ここは `~/.agents/skills` より
  precedence が高いため、実質的に正本を上書きしている。
- 合格: 複製 0、破損 symlink 0、説明が発火する、四半期に 1 回評価。

### 3. MCP の構成と最小権限（1.3）

- 見るもの: サーバ数、必要性、認証、秘密の置き方、timeout、protocol、pool、
  ツール権限、local server の sandbox。
- 今期: `@latest` 3 ファイルを固定し、未使用サーバを洗い出す。MCP は
  「CLI で足りるなら追加しない」を原則にする。
- 合格: 未固定 0、全サーバに用途、秘密は env 参照、危険ツールは deny。

### 4. エージェント委譲と検証品質（1.2）

- 見るもの: 役割、権限、モデル/variant、subagent の隔離、独立検証、レビューゲート。
- 今期: 読み取り専用レビュアーの deny を維持し、書き込み委譲は worktree を前提にする。
- 合格: 過剰権限 0、親の Runtime Proof 優先、委譲の失敗を無視しない。

### 5. 設定の整合性とドリフト（1.2）

- 見るもの: 正本 `mcp.json`、opencode/DSH profile、parse、秘密、git 追跡、固定。
- 今期: `mcp-sync --check` の 10 差分を説明済みにする。`service.json` の履歴を
  秘密として扱い、必要ならローテーションする。
- 合格: `--check-dsh` 合格、差分は理由付き、秘密の平文なし、`@latest` なし。

### 6. 観測性とフィードバックループ（1.0）

- 見るもの: 日次 health / config / backup、週次 security、月次 AI env、通知、失敗の可視化。
- 今期: 週次・月次のレポートが実際に読まれ、指摘が閉じられているかを確認する。
- 合格: 失敗が静かに握りつぶされない、通知が届く、レポートが資産になっている。

### 7. UX・快適さ・割り込み耐性（1.0）

- 見るもの: 起動/応答、キーバインド、通知、エラー、TODO 退避、質問カード、集中の途切れ。
- 今期: 割り込み時の TODO 退避と質問カードの運用が定着したかを見る。
- 合格: タスク紛失 0、不要な確認 0、重要な確認は質問カード。

### 8. 出力・文書品質（0.8）

- 見るもの: 日本語、常体/敬体の使い分け、OKF、markdownlint、出典、不確実性、読みやすさ。
- 今期: 文書のリンク切れ、古い日付、表の崩れを確認する。
- 合格: 警告 0（既存 baseline を除く）、出典が近い、未確認を明示。

### 9. プラグイン・スキル・拡張の提案/供給網/フォーク（1.1）

- 見るもの: 各サービスの著名/新興プラグイン・スキル・コマンド・エージェント・MCP、
  必要性、重複、出所、固定、権限、脆弱性、sandbox、上流追従、最小フォーク。
- 今期: `docs/plugin-candidates.md` を起点に、既存 70 スキルと旧パス複製 12 件、
  DSH の `dsh-mobile-maxxing`、opencode の fork、`jarvis` の重複を確認する。
  不要な候補は理由付きで却下する。
- 合格: 候補ごとに採用/却下/保留の理由がある。スキルは trigger と重複を確認済み。
  OSS は上流追従とパッチ記録がある。未固定・過剰権限・出所不明 0。
- 詳細: `docs/plugin-review-policy.md` / `docs/plugin-candidates.md`

### 10. マルチハーネス parity（0.8）

- 見るもの: opencode / DSH / Antigravity / Gemini / Muse の設定・スキル・MCP の差。
- 今期: DSH web 12 サーバと正本 17 の差、Antigravity 91 symlink、profile 分岐を説明する。
- 合格: 差が意図的で文書化されている。同じ ID の二重定義がない。

### 11. 公式・コミュニティ整合（0.9）

- 見るもの: opencode / DSH / MCP / Agent Skills / モデル提供元の changelog、非推奨、
  コミュニティの新パターンとアンチパターン。
- 今期: opencode v2.4.2 と DSH alpha の変更点を確認し、設定に反映する。
- 合格: 非推奨の放置 0、新パターンの検討記録がある。

### 12. モデル編成とクオータ規律（1.1）

- 見るもの: オーケストレーター、ワーカー、レビュアーの配役、**effort / thinking level**、
  Claude の独立枠、AI credits、規約・データ利用、モデル名/バージョンの記録、
  一時的な無料・高速・枠緩和キャンペーン。
- 今期: Neon を planner（high 既定）、DSH + DeepSeek を worker（high 既定）、
  Claude を高リスク用途に限定する（medium/high 中心、1 タスク 1〜2 回）。
  max は難所か失敗後だけ。残量が少ないときは認証・決済・公開 API・大規模移行だけに使う。
  キャンペーン枠は低リスクのバルク作業だけに限定し、終了日とフォールバックを決める。
- 合格: Claude の high-value 比率が説明できる、AI credits が意図せず自動消費されない、
  モデル名と thinking level がレビュー記録に残る、キャンペーンの終了日が管理されている。
- 詳細: `docs/model-orchestration-review-design.md` / `docs/model-campaign-tracker.md`

### 13. 組み合わせ・統合（1.1）

- 見るもの: クリティカルパス、契約、認証境界、バージョン整合、障害時の挙動、
  ペアワイズ/3 要素の組み合わせ、ナレッジ/RAG、Jev/Lean の接続。
- 今期: `docs/service-combination-matrix.md` を起点に、WAF/BIC + MCP、
  DSH + plugin、Gemini + memory、gcalcli + Calendar、backup + restore、
  Muse の Secure VM / connectors / Tailscale / SSH、
  `knowledge` / `Policy` / `rag-poc` の RAG 経路、Jev / Lean の試験を確認する。
- 合格: 主要経路の end-to-end 結果、契約、失敗モード、次アクションがある。
  RAG はコレクション分離・秘密検査・qrels がある。Jev/Lean は適用範囲と限界が明記されている。
  単体の成功を統合の成功とみなさない。
- 詳細: `docs/integration-review-design.md` / `docs/ai-environment-assets.md` /
  `docs/muse-capabilities-and-review.md`

## 横断チェック: 可搬性・脱出性

- 製品名ではなく能力（planner / worker / reviewer / retrieval / browser）でルーティングしている。
- 正本（AGENTS / skills / MCP / profile / docs）がハーネス非依存の形式にある。
- 同じスキル・MCP・RAG を 2 ハーネスで使える。
- セッション・設定・秘密をエクスポート / 復元できる。
- ハーネス固有機能がクリティカルパスにない。
- 移行ランヘン（評価 → パイロット → カットオア → 検証 → 退役）がある。
- スコアカードが 10/14 以上。
- 詳細: `docs/portability-and-exit-design.md`

## 落とした・統合した観点

- **セキュリティ全体**: セキュリティレビューに任せる。ここでは供給網とプラグイン信頼だけ残す。
- **純粋な美しさ**: UX と文書品質に統合。独立した観点にすると主観で薄くなる。
- **アクセシビリティ**: UX の下位チェック（WCAG）に置く。今期は独立させない。
- **コスト**: 指示予算とコンテキスト経済に統合。トークン単価より総消費を見る。
- **モデル性能の単純比較**: ベンチの順位は入れ替わりが速い。個別の性能比較は `ai-selection` に任せ、
  ここでは配役・クオータ・規約（#12）を見る。

## 今期の進め方

- 月次: `python3 scripts/ai-env-inventory.py` の差分と警告だけ見る。
- 月次: Neon / DeepSeek / Claude のクオータ消費と、Claude の high-value 比率を確認する。
- 四半期: この 13 観点を 1〜5 で採点し、改善を 3〜5 件に絞る。
- 最初の改善候補: 旧スキル複製 12、`@latest` 3 ファイル、バックアップ 74、
  組み合わせ行列の未検証経路。
- 次回の観点見直し: 2027-Q1。今回のスコアと指摘を見て、観点を足す/削る。

## 未確認・要調査

- DSH 固有のベストプラクティスは公式 docs が分散しており、一次情報の整理が必要。
- Antigravity / Gemini / Muse の設定差分は、各 UI の変更が速く、継続確認が必要。
- モデル提供元の deprecation は個別トラッキングが必要。
- プラグインの脆弱性は、依存スキャン（npm / cargo / pip）と GitHub Advisory の確認が必要。

## 参照

- [opencode Skills](https://opencode.ai/v2/docs/skills)
- [opencode Agents](https://opencode.ai/v2/docs/agents)
- [opencode MCP servers](https://opencode.ai/v2/docs/mcp-servers)
- [MCP Security Best Practices](https://modelcontextprotocol.io/specification/2025-11-25/basic/security_best_practices)
- [Harness engineering
  synthesis（コミュニティ）](https://github.com/grAItools/harness-copier-template/blob/main/docs/harness-engineering-2026-05.md)
- [Codex best practices（公式）](https://learn.chatgpt.com/guides/best-practices)
