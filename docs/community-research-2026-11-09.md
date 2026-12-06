# コミュニティ情報 調査レポート（2026-11-09）

対象: DSH / opencode / Zed / VSCode / Meta Muse
情報源: Hacker News（Algolia API）、GitHub API（issue/repo/advisory）、Dev.to、公式docs・ブログ、
コミュニティブログ（cy.md, wren.wtf）、Reddit関連の二次情報（r/MuseAgent 等）。
**注意**: upvote/starは話題性の指標で品質保証ではない。伝聞・バージョン依存の情報を含む。

---

## 1. コミュニティの主戦場

| 場所 | 役割 | 今回の主な発見 |
|---|---|---|
| Hacker News | ローンチ・事件・辛口レビュー | opencode/Museのセキュリティ論争、AGENTS.md標準化 |
| GitHub Issues / Advisories | バグ・要望・CVE | opencodeのCVE/認証情報漏洩、ZedのACP要望 |
| awesome lists / registries | プラグイン・スキル・MCP発見 | awesome-opencode ★10.9k、awesome-mcp-servers ★97k、skills.sh、ACP Registry |
| Reddit | 実利用の声 | r/MuseAgent（Museの実運用・不具合報告）、r/MetaAI |
| Dev.to / 個人ブログ | 実践レビュー | opencodeスキル50選、Muse批判記事 |
| Discord | リアルタイム | opencode/Zed（招待制、本調査では未参照） |

---

## 2. ツール別コミュニティ動向

### opencode（GitHub ★約161k / HN 12,74ptローンチ）

**人気は圧倒的だが、セキュリティ評判に傷**。

- **CVE-2026-22812**: 旧版が無認証HTTPサーバを自動起動し、任意コード実行。
  `<1.1.10`で既定無効化、`<1.0.216`でCORS修正。現行v2.2.6は該当外。
- **GHSA-632h**（v1.14.30–1.18.22のcross-site upgrade）などv1系advisoryが継続。
- **OpenCode Console のBYOKキー漏洩（HN 977pt, 2026-10下旬）**:
  ホスト型Consoleに預けた他社APIキーが漏洩。**CLI本体は無関係**（コミュニティが訂正）。
  教訓: BYOKキーをベンダーに預けない（LiteLLM等の自前ゲートウェイ推奨）。
- **「Annoying and alarming things about OpenCode」**（HN 420pt）:
  bash権限フィルタはAST/正規表現で容易に迂回（`env git`、`bash -c`、base64等）、
  prompt cache miss、TUI品質、既定でリモート接続などの批判。
- **Anthropicの法的措置**（HN 483pt）: 第三者アクセス制限の文脈。
- コミュニティ定番スキル: `obra/superpowers`、`grill-me`、`handoff`、Firecrawl、
  Tavily/Exa MCP、`stop-slop`、`caveman`、`conventional-commits`、`understand-anything`。

### DSH（deepseek-ai/deepseek-harness ★276k）

- 上流は「Everything is a Plugin」を掲げる。コミュニティはまだ小さく、プラグイン文化が中心。
- 例: `cyclon-b/dsh-acp-commands`（ACPに `/goal /compact /plan /permission /feedback` を追加する
  **非公式fork**。Zed等のACPクライアントでスラッシュコマンドを使いたい場合の選択肢）。
- 示唆: 公式ACPにはコマンド面が無いため、必要ならこの種のアドオンを評価（サプライチェーン注意）。

### Zed

- **ACPエコシステムの中心**。ACP RegistryからClaude/Codex/OpenCode/Copilot/Cursor/Pi等を導入可能。
- External Agentsは「Zed設定が届かない」境界が明確（認証・指示はエージェント側）。
- コミュニティはACPでエージェントを合成（SymmACP等のShow HN）、skills.sh・awesome-zedは小規模。
- 注意: Node/npmの自動DLなどプライバシー懸念のIssue（370+反応）。

### VSCode（GitHub Copilot）

- Copilot Coding Agent / Agent Mode関連がHNで大規模（564pt等）。
- コミュニティの実践知は公式ベストプラクティスと一致:
  小さなタスク→計画→実装→レビュー、コンテキスト管理、`/compact`、サブエージェント、並列セッション、
  ツールを絞る、秘密はinput変数。
- 拡張: custom agents / skills / plugins / hooks / MCP（`.vscode/mcp.json`）。

### Meta Muse

- ローンチは大注目（HN 666pt）だが、**セキュリティ・プライバシー批判が強い**:
  - 「Meta's Muse is an adorable privacy and security dumpster fire」（392pt）
  - 「asked for its filesystem and it sent me 6.8GB」（359pt）
  - 「blatantly ignores users permissions」（164pt）
- 実利用の中心は **r/MuseAgent**。コネクタ58件（2026-11-02時点）、
  コミュニティ製カスタムコネクタ30+、Gadget SDK（ESP32）とHome Link。
- 重要な制約:
  - アプリにMCP設定なし（Custom ConnectorがVM上でMCPクライアントを生成）
  - **Custom OAuthコネクタはoffline accessを要求しない→約1時間で失効**（refresh tokenなし）
  - localhost不可（クラウドVMから自宅PCへ直行不可）
  - Custom ConnectorはMeta未審査
- コミュニティFAQでは「Tailscaleコネクタ」が自宅経由ブラウジングに推奨（皮肉なことに本件と逆）。

---

## 3. 横断トレンド

1. **AGENTS.md標準の勝ち**
   - HN「AGENTS.md – Open format for guiding coding agents」837pt
   - 「Claude Code now reads AGENTS.md if there is no Claude.md」741pt
   - **Vercelの評価記事「AGENTS.md outperforms skills」524pt**
   → 本環境でAGENTS.mdを単一ソースにした判断はコミュニティの流れと一致。

2. **ACPによるエディタ/エージェント分離**が定着（Zed中心、外部エージェントは認証も自前）。

3. **セキュリティの現実主義**
   - エージェントの権限フィルタは「助言」であり、OSレベルのサンドボックスが必要。
   - MCPサーバー・カスタムコネクタは**未審査のサプライチェーン**。
   - ホスト型BYOK（Console等）は漏洩リスク。自前ゲートウェイ/ローカルkeysが安全。

4. **コンテキスト経済**
   - HN「Claude Codeは33kトークン、OpenCodeは7k」（706pt）など、ツール/スキル/MCPの数がコストに直結。
   - 「MCPサーバーは少数精鋭」が公式・コミュニティ共通の助言。

5. **レジストリの乱立**
   - skills.sh（Zed/エージェントスキル）、awesome-mcp-servers ★97k、ACP Registry、GitHub MCP Registry。
   - 導入時は**作者・メンテ状況・コードレビュー**が必須。

---

## 4. 本環境への具体的アクション

### P0（即時）

- `opencode.jsonc` を **0600化**（実施済み）。※元は644でapiKeyを平文保持。
- **OpenCode Console/Zenは使用しない**（本環境は未使用を確認。CLIのみ）。
- opencodeサーバは**loopback限定**を維持（49374/49375）。tailnet遮断ルールに**49375も追加**
  （`root-helper.sh`のソース更新済み。適用は要root）。
- **バックアップからopencode.jsoncを除外**（apiKey同梱を防ぐ。実施済み）。

### P1（推奨）

- apiKeyを `{env:VAR}` へ移行し、600のenvファイル/Bitwardenから供給（バックアップからも外れる）。
- 既存バックアップには旧設定（キー含む）が残る → **該当APIキーのローテーションを推奨**。
- Zed連携時、スラッシュコマンドが必要なら `dsh-acp-commands` を評価（非公式fork）。
- Muse連携は**Bearer認証＋read-only**から。OAuthカスタムは1時間で切れるため避ける。
  Metaクラウドに渡すデータを最小化。

### P2（継続）

- opencode v2系のセキュリティリリース追跡（v1系advisoryと番号体系が異なる点に注意）。
- コミュニティ製MCP/スキル/プラグインは導入前にコードレビュー。
- HN/GitHubの事件（Console型BYOK漏洩等）を定期的に確認。

---

## 5. 参考リンク

- HN: [OpenCode Hacked](https://news.ycombinator.com/item?id=50133401)、
  [Unauthenticated RCE](https://news.ycombinator.com/item?id=46581095)、
  [Annoying/alarming things](https://news.ycombinator.com/item?id=48978112)、
  [AGENTS.md format](https://news.ycombinator.com/item?id=46809708)、
  [AGENTS.md > skills (Vercel)](https://news.ycombinator.com/item?id=46809708)、
  [Muse privacy dumpster fire](https://news.ycombinator.com/item?id=49977588)
- 記事: [CVE-2026-22812解説](https://cy.md/opencode-rce/)、[Stop Using
  OpenCode](https://wren.wtf/shower-thoughts/stop-using-opencode/)、
  [OpenCode 50
  skills](https://dev.to/techlatestnet/50-opencode-skills-worth-installing-in-2026-the-definitive-curated-list-45a4)
- レジストリ: [awesome-opencode](https://github.com/awesome-opencode/awesome-opencode)、
  [awesome-mcp-servers](https://github.com/punkpeye/awesome-mcp-servers)、
  [ACP](https://agentclientprotocol.com/)、[skills.sh](https://skills.sh)
- Muse: [Muse connectors一覧](https://postfa.st/blog/meta-muse-connectors-list)、
  [Muse custom integrations](https://parallel.ai/articles/meta-muse-custom-integrations)
- DSHコミュニティ: [deepseek-harness](https://github.com/deepseek-ai/deepseek-harness)、
  [dsh-acp-commands](https://github.com/cyclon-b/dsh-acp-commands)
