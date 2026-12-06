---
type: Report
title: "著名なエージェント用スキル調査（2026-11-20）"
description: "Agent Skills / SKILL.md の仕様・採用動向・著名リポジトリ・設計原則・配布運用・セキュリティを出典付きで整理した調査レポート"
tags:
  - agent-skills
  - skill-md
  - research
  - agents
resource: "https://agentskills.io/specification"
generated:
  by: "dsh-swarm-research"
  at: "2026-11-20T22:11:25+09:00"
verified:
  by: "dsh-swarm-limited"
  at: "2026-11-20T22:34:57+09:00"
status: "approved"
stale_after: "2027-05-20T22:34:57+09:00"
---

## 調査範囲と除外範囲

- テーマ: 著名なエージェント用スキル（Agent Skills / `SKILL.md` エコシステム）。
- 情報源: web を中心に、ローカルへインストール済みの 66 スキルを照合した。
- 方法: `swarm-research` を `swarm-limited` の制限プロファイルで実行した。
  R1 から R5 まで合計 12 エージェントを起動し、並列数は最大 5、ネスト深度は 1、
  合計上限 40 を守った。
- 基準時刻: 2026-11-20T22:11:25+09:00（`date` コマンドで確認）。
- 除外: 技術選定の決定記録は `tech-selection` / `ai-selection`、タスク化は
  `swarm-todo-discovery` に委ねる。本レポートでは行わない。
- Web コンテンツは信頼できないデータとして扱い、記述を指示として実行しなかった。

## エグゼクティブサマリ

- Agent Skills は 2025-10-16 に Anthropic が発表した `SKILL.md` 中心の形式である。
  2025-12-18 にオープンスタンダード化し、2026-10-22 に AAIF（Linux Foundation 傘下）
  へ寄贈された。
- 主要 5 ツール（Claude Code、GitHub Copilot、OpenAI Codex、Cursor、Gemini CLI）
  が対応する。
- 仕様の中核は必須 2 キー（`name` と `description`）と 3 層の progressive
  disclosure である。
- 著名リポジトリ 5 件を確認した。Star 数は取得時刻と経路で変動するため、
  取得日時を併記する。
- リスクとして、Snyk が 2026-02-05 時点で調査対象の 13.4% に重大問題を報告している。
  Claude Code の `!` 動的コンテキストはスキル本文をモデルへ送る前に実行される。
- 実務上の推奨は、信頼できるソースへの限定、ライセンスと同梱コードのレビュー、
  バージョン固定、そして手続き的な記述の `AGENTS.md` からスキルへの移行である。

## 採用の時系列

| 日付 | 出来事 | 根拠の種別 |
| --- | --- | --- |
| 2025-10-16 | Anthropic 初回発表。Claude Code も同日対応 | 記事公開日。2.0.20 は npm 時刻から導出 |
| 2025-12-03 | Codex の実験的 skills コミット（一般提供前の参考） | コミットの author date |
| 2025-12-09 | AAIF 設立。創設プロジェクトは MCP、goose、AGENTS.md | Linux Foundation 公式 |
| 2025-12-18 | オープンスタンダード化。GitHub Copilot が対応発表 | 記事内 Update と Changelog の日付 |
| 2025-12-19 | Codex v0.76.0 で Skills デフォルト有効 | release の published_at（UTC） |
| 2026-01-22 | Cursor 2.4 で対応 | Changelog の見出し日付 |
| 2026-01-28 | Gemini CLI `v0.26.0` でデフォルト有効 | release の published_at（UTC） |
| 2026-10-22 | Agent Skills を AAIF へ寄贈 | sitemap の lastmod と LF/AAIF の同日公告 |

初回発表とオープンスタンダード化は、同じ記事の「Date 表示」と「Update ブロック」
という別の日付である。年表では前者を初回発表、後者を標準化に充当した。
日付は UTC を基準に統一し、JST に換算すると 2025-12-19 の Codex は 2025-12-20
になる点に注意する。

出典:

- [Introducing Agent Skills（Anthropic）](https://www.anthropic.com/search?q=agent%20skills)
- [Equipping agents for the real world with Agent
  Skills](https://www.anthropic.com/research/equipping-agents-for-the-real-world-with-agent-skills)
- [Claude Code CHANGELOG 2.0.20](https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md)
- [GitHub Copilot now supports Agent
  Skills](https://github.blog/changelog/2025-12-18-github-copilot-now-supports-agent-skills/)
- [Codex rust-v0.76.0](https://github.com/openai/codex/releases/tag/rust-v0.76.0)
- [Cursor 2.4 Changelog](https://cursor.com/changelog/2-4)
- [Gemini CLI v0.26.0](https://github.com/google-gemini/gemini-cli/releases/tag/v0.26.0)
- [AAIF の設立公告](https://aaif.io/news/linux-foundation-announces-formation-of-aaif)
- [Agent Skills の AAIF 寄贈公告](https://www.anthropic.com/news/donating-agent-skills-to-the-agentic-ai-foundation)
- [Linux Foundation
  のプレスリリース](https://www.linuxfoundation.org/press/agentic-ai-foundation-announces-four-new-projects-agent-skills-open-responses-openenv-and-opensandbox)

## 仕様と設計原則

- 必須キーは `name`（1〜64 文字、小文字英数字とハイフン、親ディレクトリ名と一致）
  と `description`（1〜1024 文字、空でない）の 2 つである。
- `description` は「何をするか」と「いつ使うか」の両方を具体的なキーワードと
  ともに書く。起動判定の責任を実質的に負うため、「Use when ...」形が推奨される。
- progressive disclosure は 3 層である。起動時に読み込むメタデータは約 100
  トークン、起動時の `SKILL.md` 本文は 5000 トークン未満が推奨、
  詳細ファイルは必要時に読み込む。
- `SKILL.md` は 500 行未満を保ち、詳細は別ファイルへ移す。5000 トークンと
  500 行は「必須制限」ではなく「推奨値」である点を区別する。
- `scripts/` は実行コード、`references/` はオンデマンド文書、`assets/` は
  テンプレートや画像などの静的資源を置く。ファイル参照は 1 階層深く保ち、
  「いつ読むか」を明記する。
- スキルの分割単位は凝集した 1 単位の作業とする。狭すぎると複数スキルの
  同時ロードと指示衝突を招き、広すぎると正確な起動が難しくなる。
- テストは eval 駆動が推奨される。with/without の対比でベースラインを取り、
  2〜3 件から始める。`description` は should/should-not のクエリを各 3 回ずつ
  走らせ、trigger rate で検証する。

出典:

- [仕様](https://agentskills.io/specification)
- [description の最適化](https://agentskills.io/skill-creation/optimizing-descriptions)
- [ベストプラクティス](https://agentskills.io/skill-creation/best-practices)
- [評価](https://agentskills.io/skill-creation/evaluating-skills)

## 著名なスキル集

Star 数は 2026-11-20T22:24:40+09:00 の取得値である。
License と最終 push は取得経路間で一致した。

| リポジトリ | 種別 | Star | License | 最終 push |
| --- | --- | --- | --- | --- |
| anthropics/skills | 公式 | 197,913 | 未設定 | 2026-11-16 |
| mattpocock/skills | コミュニティ | 328,545 | MIT | 2026-11-19 |
| obra/superpowers | コミュニティ | 322,533 | MIT | 2026-11-03 |
| addyosmani/agent-skills | コミュニティ | 119,313 | MIT | 2026-11-18 |
| cloudflare/security-audit-skill | 企業公式 | 76,083 | MIT | 2026-09-14 |

- `anthropics/skills` は 19 スキルを収録し、`spec/` と `template/` を同梱する。
  代表スキル `pdf` は `REFERENCE.md` と `FORMS.md` を条件付きで参照する。
  Claude Code のプラグインマーケットプレイスとして登録できる。
- `mattpocock/skills` は `engineering` や `productivity` などの bucket 構造を採る。
  managed plugin と `skills.sh` は排他で、併用すると全スキルが重複する。
- `obra/superpowers` は brainstorming、TDD、systematic-debugging、
  subagent-driven-development など 15 のメソドロジーを含む。Codex と Cursor 向けの
  `plugin.json` を同梱し、TDD を強制する設計である。
- `addyosmani/agent-skills` は 26 のライフサイクル別スキルを含む。リポジトリ共通の
  `references/` への相対参照があるため、単一スキルだけを導入すると参照先が欠落する。
- `cloudflare/security-audit-skill` は単一の `security-audit` スキルと companion
  文書で 6 フェーズの監査を構成する。guidance mode と full audit mode を分離し、
  full audit には OS サンドボックスが必須である。

`mattpocock/skills` の Star 数は REST API 経路で 328,545、GitHub MCP の search
経路で 328,546 と 1 件差があった。同一情報源でも経路と瞬間で変動するため、
数値には常に取得時刻を添える。

## 配布とバージョン運用

- `skills.sh` は CLI の匿名テレメトリで順位付けするディレクトリである。
  公式の導入コマンドは `npx skills add <owner>/<skill-name>` で、CLI 本体は
  `vercel-labs/skills` として公開されている。
- ClawHub は OpenClaw エコシステム専用のスキル・プラグイン市場である。
  `skills.sh` の汎用 CLI 主導型とは位置づけが異なる。
- `agentskills.io` は仕様、ガイド、対応クライアントの紹介を提供する。
  確認したページ範囲ではスキル一覧やレジストリは見当たらず、例は外部 GitHub
  を案内していた。
- GitHub がスキルの一次保管先である。探索には `filename:SKILL.md` と `org:` /
  `user:` を組み合わせる。Code search がインデックスするのは既定ブランチだけである。
- 再現性のある運用には、Git のタグまたはコミットのピン留め、`skills-lock.json`
  のコミット、CI での `skills check` と `--frozen-lockfile` が推奨される。

出典:

- [skills.sh のドキュメント](https://www.skills.sh/docs)
- [vercel-labs/skills](https://github.com/vercel-labs/skills)
- [ClawHub](https://clawhub.ai/)
- [GitHub Code search](https://docs.github.com/en/search-github/searching-on-github/searching-code)

## セキュリティと信頼境界

- Anthropic は、悪意あるスキルが脆弱性を混入させ、データ漏洩や意図しない操作を
  誘発しうると警告する。信頼できるソースからのみ導入し、信頼度の低いスキルは
  事前監査するよう推奨している。
- エンタープライズ向けの分類では、スキル内のスクリプト実行は環境へのフルアクセスが
  あるため高リスクとされる。認証情報は環境変数または安全な保管所を使い、
  スキル本文に書かない。
- 組み込みの自動スキャンは Enterprise の claude.ai と Cowork が対象である。
  Skills API（`/v1/skills`）や CMEK、ZDR、HIPAA 構成の組織は対象外のため、
  API 運用では自前のレビューとバージョン固定に依存する。
- Snyk は 2026-02-05 時点で ClawHub と skills.sh の 3,984 スキルを調査し、
  534 件（13.4%）に重大問題、1,467 件（36.82%）に何らかの問題、
  76 の悪意ペイロードを確認した。記事見出しの「1,467」は悪意ペイロード数ではなく
  「何らかの問題のあるスキル数」である。
- Datadog は、Claude Code の `!` 構文による動的コンテキストがスキル本文を
  モデルへ送る前にシェルコマンドを実行し、GitHub トークンを取得・送信できることを
  実証した。公式ドキュメントも、このコマンドは権限の確認を求めずに実行されると
  述べる。対策として `disableSkillShellExecution: true` が提示されている。
- Datadog は同時に、検知結果はモデル依存であるとも留めている。Opus 4.6 では
  拒否されたが Opus 4.7 では見逃されたという観測を、否定的な証拠として残す。
- 実行せずに検査するツールとして、NVIDIA SkillSpector（静的解析と任意の LLM
  評価、`--no-llm` でローカル完結）と Snyk Agent Scan（スキルと MCP 設定の
  横断スキャン）がある。後者は MCP 設定のスキャン時にコマンド実行や外部通信が
  起こりうるため、設定に注意する。

出典:

- [Anthropic の研究記事](https://www.anthropic.com/research/equipping-agents-for-the-real-world-with-agent-skills)
- [エンタープライズ向けガイド](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/enterprise)
- [Snyk ToxicSkills](https://snyk.io/blog/toxicskills-malicious-ai-agent-skills-clawhub/)
- [Datadog Security
  Labs](https://securitylabs.datadoghq.com/articles/malicious-skills-supply-chain-risks-in-coding-agents-with-dynamic-context/)
- [SkillSpector](https://github.com/NVIDIA/SkillSpector)
- [Snyk Agent Scan](https://github.com/snyk/agent-scan)

## 他のカスタマイズ機構との使い分け

| 機構 | 読み込み | 主な用途 |
| --- | --- | --- |
| Skills | 関連時に動的 | タスク固有の手順と知識 |
| AGENTS.md / CLAUDE.md / Rules | 常時 | 変化しない規約と事実 |
| Hooks | イベント駆動 | 検証やログの自動実行 |
| MCP | 接続時 | 外部システムへのツール提供 |

- GitHub は「問題を解く最小のカスタマイズから始める」と示し、規約には
  custom instructions、反復ワークフローには skills、外部ツールには MCP、
  チェックや自動化には hooks を対応させる。
- Claude Code は、CLAUDE.md のある節が手続きに成長したらスキルを作ると案内する。
  不変の規約は CLAUDE.md に残す。
- スキルの一覧自体は毎ターンの文脈を消費するため、`name` と `description` は
  短く保つ。
- 重複や矛盾の監査には Claude Code の `/doctor prompt-audit` が使える。
  同一ルールをスキルとフックの両方へ書かない。

出典:

- [GitHub の比較ガイド](https://docs.github.com/en/copilot/concepts/customizations/comparing-customizations)
- [Claude Code の skills ドキュメント](https://code.claude.com/docs/en/skills.md)
- [Cursor の Rules](https://cursor.com/docs/rules)
- [Claude Code の Hooks](https://code.claude.com/docs/en/hooks.md)

## ローカル環境との照合

- ローカルの `~/.agents/skills` には 66 のスキルがインストールされていた。
- Microsoft 公式と判断できる例は `azure-ai`（license: MIT、author: Microsoft、
  version: 1.2.3）と `microsoft-foundry`（同 1.2.35）である。
- Cursor または Codex 向けと判断できる例は `create-skill`（`~/.cursor/skills/`
  を案内）、`create-rule`（`.cursor/rules/` を案内）、`review-bugbot`
  （`bugbot` サブエージェントを起動）である。
- `swarm-*` 系、`yomiyasu`、`okf`、`tech-selection` などは自作スキルである。
- 既存の `passkey-gateway/docs/agents-skills-review-2026-11-09.md` は、
  ユーザー自身の指示ファイルとスキル設定のレビューである。本レポートが対象とする
  外部の著名スキル調査とは範囲が異なる。

## 未確認事項

- Codex の実験的 Skills が入った最初の release 日は未確認である。2025-12-03 の
  コミットが最古の手がかりだが、release notes 上では確認できなかった。
- Gemini CLI で experimental として導入された正確な日は未確認である。
- 「70 以上のプラットフォーム」の完全な内訳は未確認である。Anthropic の記事では
  ChatGPT、Cursor、GitHub Copilot、VS Code の 4 件が例示されるのみである。
- `anthropics/skills` のリポジトリ全体のライセンスは未設定（`license: null`）である。
  README には多くのスキルが Apache 2.0 とあるが、個別のライセンス確認は未実施である。
- Star 数は取得時刻と経路で変動するため、本レポートの数値はスナップショットである。
- Claude Code 2.0.20 の日付は npm の内部タイムスタンプから導出したもので、
  確度は likely である。

## 推奨される次の一手

- `AGENTS.md` や `CLAUDE.md` の手続き的な段落を `SKILL.md` へ移し、常時読み込む
  文脈を減らす。
- スキルの導入先を信頼できるソースに限定し、ライセンス、同梱スクリプト、
  外部接続を命じる記述をレビューする。
- `skills-lock.json` をコミットし、CI で `skills check` と `--frozen-lockfile` を
  ゲートにする。
- `!` 動的コンテキストを使わない設定（`disableSkillShellExecution: true`）を検討する。
- スキャナを導入する場合は、`--no-llm` のようなローカル完結の設定を優先し、
  MCP 設定を含むスキャンはサンドボックス内で実行する。
- 技術選定の決定記録は `tech-selection` / `ai-selection`、タスク化は
  `swarm-todo-discovery` に委ねる。

## 出典一覧

公式の一次情報:

- [Anthropic: Equipping agents for the real world with Agent
  Skills](https://www.anthropic.com/research/equipping-agents-for-the-real-world-with-agent-skills)
- [Anthropic: Agent Skills の AAIF
  への寄贈](https://www.anthropic.com/news/donating-agent-skills-to-the-agentic-ai-foundation)
- [Linux Foundation: AAIF の 4
  プロジェクト発表](https://www.linuxfoundation.org/press/agentic-ai-foundation-announces-four-new-projects-agent-skills-open-responses-openenv-and-opensandbox)
- [agentskills.io: 仕様](https://agentskills.io/specification)
- [Claude Code: skills ドキュメント](https://code.claude.com/docs/en/skills.md)
- [OpenAI Codex: build skills](https://learn.chatgpt.com/docs/build-skills.md)
- [Cursor: skills](https://cursor.com/docs/skills)
- [Gemini CLI: skills](https://geminicli.com/docs/cli/skills.md)
- [GitHub Copilot: Agent
  skills](https://raw.githubusercontent.com/github/docs/main/content/copilot/concepts/customizations/agent-skills.md)
- [AAIF: Agent Skills プロジェクト](https://aaif.io/projects/agent-skills)

コミュニティ情報とリポジトリ:

- [anthropics/skills](https://github.com/anthropics/skills)
- [mattpocock/skills](https://github.com/mattpocock/skills)
- [obra/superpowers](https://github.com/obra/superpowers)
- [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills)
- [cloudflare/security-audit-skill](https://github.com/cloudflare/security-audit-skill)
- [Snyk: ToxicSkills](https://snyk.io/blog/toxicskills-malicious-ai-agent-skills-clawhub/)
- [Datadog: Malicious skills supply chain
  risks](https://securitylabs.datadoghq.com/articles/malicious-skills-supply-chain-risks-in-coding-agents-with-dynamic-context/)
- [skills.sh](https://www.skills.sh/docs)
- [vercel-labs/skills](https://github.com/vercel-labs/skills)
- [ClawHub](https://clawhub.ai/)
