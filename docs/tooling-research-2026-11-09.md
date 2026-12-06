# DSH / Muse / opencode / VSCode / Zed 最新リファレンス調査（2026-11-09）

対象: DeepSeek Harness 0.2.2-rc.1（ローカル実装）、opencode（参照clone 2026-05/2026-10）、
Zed（公式docs 2026-11時点）、VSCode（docs DateApproved 2026-11-04）、Meta Muse（2026-09〜11の公開情報）。

---

## 1. 横断比較

| 項目 | DSH | opencode | Zed | VSCode (Copilot) | Muse |
|---|---|---|---|---|---|
| 指示ファイル | `AGENTS.md`/`CLAUDE.md`（階層ロード、予算65,536B/chain） | プロジェクト＋`~/.config/opencode/AGENTS.md`（Claude互換fallback） | `~/.config/zed/AGENTS.md`＋プロジェクト優先順位リスト | harness依存: `.github/copilot-instructions.md`/`AGENTS.md`/`CLAUDE.md` | 文書化されたAGENTS.md方式なし（Custom Connector/Skillで指示） |
| 追加の指示 | プロファイルpatchでagent-instructions設定可 | `instructions`配列でファイル指定可 | Skills（`SKILL.md`） | `.github/instructions/*.instructions.md`＋`applyTo` | Skills（保存された指示） |
| MCP | `dsh-mcp-client`（stdio/streamable-http） | `mcp`設定（local/remote、enabled） | `context_servers`（tools/prompts、OAuth対応） | `.vscode/mcp.json`（servers）または`.mcp.json`（mcpServers） | アプリにMCP設定なし→Custom ConnectorがVM上でMCPクライアントを生成。Muse Codeは`~/.config/muse/settings.json`の`mcpServers` |
| エージェント連携 | ACPサーバ（`dsh --profile acp`） | ACPサーバ（`opencode acp`） | ACPクライアント（External Agents） | 自前harness（Copilot/Claude/Codex/Local） | クラウドVM内で完結 |
| 権限 | プロファイルのpermissionポリシー＋承認 | `permission`: allow/ask/deny | `agent.tool_permissions.default`: confirm/allow/deny＋`mcp:<server>:<tool>` | エージェントの承認/サンドボックス設定 | コネクタ毎に read-only/承認/許可 |
| プラグイン | `dsh plugin`（pnpm）＋bundle/patch | ローカル/グローバルplugin（event hooks） | 拡張機能（MCPサーバー拡張等）＋Skills | 拡張機能/プラグイン/フック/スキル | なし（Custom Connectorが実質プラグイン） |

**共通解**: `AGENTS.md` を単一の正とし、MCPは「少数精鋭」、ACPでエディタとエージェントを疎結合にする。

---

## 2. DeepSeek Harness（DSH）

### リファレンス（ローカル実装）

- プロファイル: `package.json`の`dsh.profile.bundles`＋`cordis.patch.yml`（ユーザーpatch層）＋ホームpatch＋`--patch`。
  `cordis.yml`は**自動生成（空リスト）**なので直接編集しない。
- 指示: `dsh-agent-instructions`。`$DSH_HOME/AGENTS.md`→`~/.agents/AGENTS.md`→プロジェクト階層
  （`AGENTS.md`/`CLAUDE.md`、`.local.md`は追加overlay）。**chainごとに65,536B予算**。
- MCP: `dsh-mcp-client`（1エントリ1サーバー、`mcp__<server>__<tool>`）。stdioとstreamable-http。
- ACP: `dsh-acp`。`initialize`/`session/new·list·resume·close`/`session/prompt·cancel`/`session/update`/
  `session/request_permission`。MCPはStreamable HTTP対応、ツールのみ（resources/promptsはDSH側に消費者なし）。
- 権限: `dsh-base`のpermissionモード（read-only/workspace-write/danger-full-access等）と承認。
- プラグイン: `dsh-plugin-manager`（pnpm、失敗時は段階的ロールバック）、HMR（設定ホットリロード）。

### ベストプラクティス

1. **プロファイルはpatchで管理**（bundleを直接書き換えない）。設定変更はHMRで反映。
2. AGENTS.mdは**短く・具体的に**（ビルド/テスト手順、非自明な構造、禁止事項）。予算超過は切り捨てられる。
3. MCPサーバーは**必要なものだけ**（ツール数がコンテキストを圧迫）。
4. 承認モードはタスク種別で切替（調査はread-only、実装はworkspace-write）。
5. ACP連携は**ワークスペース1つ・MCPツールのみ**の制約を前提に設計。

### アンチパターン

- `cordis.patch.yml`に新規エントリを直接足す（→`entry not found`。正しくは`- insert:`構文）。
- 同じ`serverName`でMCPエントリを二重登録（起動失敗）。
- sandboxed filesystem providerと素のfilesystem providerの同時登録（プロファイルがロード拒否）。
- HMRに依存しすぎる（`package.json`変更は検知されない、symlinkで監視範囲が広がる）。
- MCPのstdio子プロセスが遅い/落ちる場合の起動遅延（SDKの60秒タイムアウト）を考慮しない。
- `failOnStartupError: true`を必須MCPに安易に付ける（起動不能リスク）。

### 設定例（MCP）

```yaml
- insert:
    - id: mcp-jarvis
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: jarvis
        transport: streamable-http
        url: http://127.0.0.1:8082/mcp
        toolCallTimeoutMs: 60000
        failOnStartupError: false
```

---

## 3. OpenCode

### リファレンス（ローカル docs: `packages/web/src/content/docs`）

- Config: `opencode.jsonc`（JSON/JSONC、`$schema`、優先順位あり）。
- Rules: プロジェクト`AGENTS.md`＋グローバル`~/.config/opencode/AGENTS.md`。
  Claude Code互換（`CLAUDE.md`等）もfallback。`/init`で生成/改善、**Gitにコミット推奨**。
- Agents: primary/subagent、plan agent（変更なしで分析）、model/tools/permissionsを個別設定。
- Permissions: `"allow"|"ask"|"deny"`。`*`で既定、個別上書き。`v1.1.1`で旧`tools`から統合。
- MCP: `mcp`にlocal/remote。`enabled`で一時無効化。**ツール追加はコンテキストを圧迫**（公式も注意喚起）。
- ACP: `opencode acp`。Zedの`agent_servers`に登録可能。
- Plugins: イベントフックで拡張。ローカル/グローバル読み込み。

### ベストプラクティス

1. `AGENTS.md`は`/init`→人間が調整→コミット。
2. `permission`は**既定ask**、信頼できるものだけallow。
3. MCPは少数に絞り、`enabled:false`で一時停止。
4. plan agentで設計→実装の順。
5. グローバルAGENTS.mdは個人ルール、プロジェクトは共有ルールに分離。

### アンチパターン

- 全ツール`allow`（事故時に止まらない）。
- MCPサーバーを大量登録（コンテキスト肥大・コスト増）。
- `AGENTS.md`に長文の一般論を書く（トークン浪費・遵守率低下）。
- プロジェクト固有の秘密情報を`opencode.jsonc`に直書き（`providers`のapiKey等）。

### 設定例

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "permission": { "*": "ask", "bash": "allow", "edit": "deny" },
  "mcp": {
    "jarvis": { "type": "remote", "url": "http://127.0.0.1:8082/mcp", "enabled": true }
  }
}
```

```json
// ~/.config/zed/settings.json
{ "agent_servers": { "OpenCode": { "command": "opencode", "args": ["acp"] } } }
```

---

## 4. Zed

### リファレンス

- Agent pathは3種: **Zed Agent**（Zed設定のLLM/ツール）、**External Agents**（ACP: Claude/Codex/OpenCode/Copilot/Cursor/Pi等）、
  **Terminal Threads**（CLI/TUI）。
- Instructions: 個人`~/.config/zed/AGENTS.md`。プロジェクトは優先順で
  `.rules`→`.cursorrules`→`.windsurfrules`→`.clinerules`→`.github/copilot-instructions.md`→`AGENT.md`→`AGENTS.md`→`CLAUDE.md`→`GEMINI.md`。
  プロジェクトが個人より優先。**External AgentはZedの指示ローダーを使わない**（各エージェントのnative設定）。
- Skills: `SKILL.md`フォルダ。`~/.agents/skills/`（global）と`<worktree>/.agents/skills/`（project）。
  カタログは**50KB上限**、progressive disclosure、`disable-model-invocation: true`で自律実行を禁止。
- MCP: settingsの`context_servers`。stdio/remote、OAuth対応（Authorizationヘッダー無しならOAuthフロー）。
  Tools/Prompts対応、`notifications/tools/list_changed`で自動リロード。
- 権限: `agent.tool_permissions.default`（confirm/allow/deny）。MCPは`mcp:<server>:<tool>`で個別制御。
  MCP専用プロファイルで組み込みツールを落として強制使用も可能。

### ベストプラクティス

1. **指示はInstructions、反復手順はSkills**に分離（Zed公式の指針）。
2. External Agent利用時は**そのエージェント側の指示ファイル/認証**を整える（Zed設定は届かない）。
3. MCPはプロファイルで分離し、ツール衝突を防ぐ。
4. 危険操作（deploy等）は`disable-model-invocation: true`。
5. 個人`AGENTS.md`に好み、プロジェクト`AGENTS.md`に共有ルール。

### アンチパターン

- External AgentにZed Skills/Profilesが効くと誤解する。
- 1プロファイルで全MCPツールを有効化（モデルが誤選択・衝突）。
- 50KB超のスキルカタログ（超過分は落ちる）。
- MCPのOAuth未設定で毎回失敗させる。
- プロジェクトの指示を個人`AGENTS.md`に混在させる。

### 設定例

```json
{
  "agent_servers": {
    "DSH": { "type": "custom", "command": "dsh", "args": ["--profile", "acp"] },
    "OpenCode": { "command": "opencode", "args": ["acp"] }
  },
  "context_servers": {
    "jarvis": { "url": "http://127.0.0.1:8082/mcp", "headers": { "Authorization": "Bearer <token>" } }
  },
  "agent": { "tool_permissions": { "default": "confirm" } }
}
```

---

## 5. VSCode（GitHub Copilot）

### リファレンス（docs 2026-11-04）

- 指示は**harnessが決める**（モデルではない）。Copilot/Claude/Codex/Localでファイルが異なる。
  - Copilot: `.github/copilot-instructions.md` または `AGENTS.md`＋`.github/instructions/**/*.instructions.md`
  - Claude: `CLAUDE.md`/`.claude/CLAUDE.md`＋`.claude/rules/*.md`（`paths`）
  - Codex: `AGENTS.md`（ディレクトリ階層）
  - Local: `.github/copilot-instructions.md`/`AGENTS.md`/`CLAUDE.md`
- `.instructions.md`は`name`/`description`/`applyTo`（glob）。`applyTo`はリポジトリroot基準。
- 個人指示: `~/.copilot/copilot-instructions.md`（Copilot）等。Localはプロファイル＋Settings Sync。
- MCP: `.vscode/mcp.json`（`servers`, IntelliSense, inputs, sandbox）または
  ポータブル`.mcp.json`/`mcp-config.json`（`mcpServers`）。stdio/http/sse、`oauth`、`${env:NAME}`。
  `code --add-mcp`でCLI追加。ワークスペースMCPはWorkspace Trust継承。
- ベストプラクティス（公式）: 小さく境界のあるタスク→計画→実装→レビュー、コンテキストを絞る、
  モデルを使い分け、`/compact`、サブエージェント、並列セッション、`search.exclude`でノイズ排除、
  ツールを絞る、クレジット消費を意識。
- アンチパターン: 巨大な指示ファイル（毎回ロード）、全ツール有効、無関係タスクを同一セッションに混在、
  秘密をプロンプト/設定に貼る、AI出力をレビューせずコミット、`applyTo`の誤用（root基準を忘れる）。

### 設定例

```json
// .vscode/mcp.json
{ "servers": { "jarvis": { "type": "http", "url": "http://127.0.0.1:8082/mcp" } } }
```

```markdown
<!-- .github/copilot-instructions.md -->
- 変更後は `cargo fmt` → `cargo test -p <crate>` を実行
- 新規依存の追加は事前確認
```

---

## 6. Meta Muse

### 現状（2026-09〜11の公開情報）

- MetaのパーソナルAIエージェント。専用クラウドVM上で動作し、**iOS/Android/Web/WhatsApp**、US限定・成人限定。
- 外部接続は3経路:
  1. **Built-in Connectors**（Meta提供。Gmail/Calendar/Notion/GitHub/Slack等）
  2. **Custom Connector**（Muse自身がVM上でコードを書き、API/MCPに接続。Meta審査なし）
  3. **Browser**（APIなしサイトをブラウザ操作）
- MCPの扱い: **アプリに「MCPサーバー追加」設定はない**。
  ユーザーが依頼するとMuseが**VM上にMCPクライアントを生成**し、Streamable HTTPで接続、
  ツールをE2Eテストして**Skillとして保存**。stdioサーバーはVM（Debian）にインストール可能なものに限る。
  **ユーザーのローカルPC上のMCPは到達不可**（クラウドVMのため）。
- **Muse Code**（ターミナル型コーディングエージェント）は直接MCP対応:
  `~/.config/muse/settings.json`の`mcpServers`（`schema_version: 1`）、stdio/HTTP、OAuth 2.1（`muse mcp login <server>`）。
  MCPツールはMuse Codeのサンドボックス外で実行されるため信頼できるサーバーのみ接続。
- 資格情報: Secure Credentials Store。**ネットワーク境界でSentinelが実トークンに差し替え**（エージェントはsurrogateのみ）。
  チャットに秘密を貼るとこの保護が無効化される。
- 承認: コネクタ毎に read-only / 毎回承認 / 許可 を設定可能。
- 公開API: エージェント自体には無し。Meta Model API（Muse Sparkモデル、OpenAI/Anthropic互換）は開発者向け。

### ベストプラクティス

1. **Remote Streamable HTTP MCP** を公開URLで用意する（Museから到達可能）。
2. 認証は**Bearer/APIキー**（Secure Credential Flow）またはOAuth。秘密はチャットに貼らない。
3. 最初は**read-only**で接続し、必要なら承認付きで書き込みを開放。
4. 頻用はBrowserよりAPI/MCP（トークン効率）。
5. カスタムコネクタは**未審査**なので、提供元を信頼できる場合のみ。

### アンチパターン

- ローカルPCのMCP（localhost）をMuseに接続させようとする（到達不可）。
- 秘密をチャットに貼る（Secure Credentials Storeを迂回）。
- 最初から書き込み/送信を許可（承認なし）。
- Browserで済む作業を大量に繰り返す（コスト大）。

---

## 7. 横断アンチパターン集

1. **指示の二重管理**（AGENTS.md/CLAUDE.md/.cursorrulesが矛盾）→ 単一ソース＋薄い互換ファイル。
2. **MCPサーバーの乱立**（DSH/opencodeは特に公式が警告）→ 必要最小限、使わない時は無効化。
3. **秘密の直書き**（config/プロンプト/QR）→ env/secure store/input variables。
4. **権限の全許可**（allow/confirm回避）→ 既定はask/confirm。
5. **誤ったオーケストレーション境界**（Zed設定がExternal Agentに届く前提、DSH profile patchの誤用）。
6. **コンテキスト汚染**（無関係タスクを同一セッション）→ 新規セッション/compact/サブエージェント。
7. **AI出力の無レビュー適用**→ テスト・差分レビュー必須。
8. **未固定Action/未審査コネクタ**→ サプライチェーンリスク。

---

## 8. この環境への適用設計

### 8.1 指示ファイルの統一

- **正**: リポジトリrootの`AGENTS.md`（全ツールが読める）。
- 個人: `~/.agents/AGENTS.md`（DSH/Zedのglobalチェーン）＋`~/.config/opencode/AGENTS.md`（opencode）。
- VSCode: `.github/copilot-instructions.md`は**AGENTS.mdへの参照＋最小差分**に留める（二重管理回避）。
- Zed: プロジェクト`AGENTS.md`があればそれを優先（`.rules`等は使わない）。

### 8.2 MCPの配線

| ツール | 接続先 | 備考 |
|---|---|---|
| DSH | `http://127.0.0.1:8082/mcp`（jarvis）＋GitHub MCP | 読み取り→承認付き書き込み |
| opencode | `mcp.jarvis`（remote） | `enabled`で切替 |
| Zed | `context_servers.jarvis` | OAuth不要（ローカル） |
| VSCode | `.vscode/mcp.json` | Workspace Trustに注意 |
| Muse | 公開HTTPSのjarvis `/mcp` | まずread-only＋Bearer認証 |

### 8.3 ACP

- Zedの`agent_servers`に **DSH**（`dsh --profile acp`）と**OpenCode**（`opencode acp`）を登録。
- これで「UI=Zed / 実行=DSH or opencode」を切替可能（ADR-0002の交換可能性）。

### 8.4 Muse

- jarvis `/mcp`をFunnel/ngrokで公開（ドメインなし方針と整合）。
- 認証: Bearerトークン（MuseのSecure Credential Flowに投入）。
- 権限: 初期read-only（filesystem.read/list, git.status/diff, HA get）。
- タスク実行を許す場合は**承認付き**＋レート制限＋監査。

### 8.5 実装順

1. `AGENTS.md`テンプレをdsh-configリポジトリに追加（個人/プロジェクト共通）
2. DSHのMCPにjarvis追加（デプロイ後）
3. Zed設定（`agent_servers`＋`context_servers`＋tool_permissions）
4. VSCodeの`.github/copilot-instructions.md`をAGENTS.md参照に
5. Muse接続（Funnel＋Bearer＋read-only）

---

## 9. 参考文献

- DSH: ローカル実装ドキュメント（`@deepseek-ai/dsh-*` README、0.2.2-rc.1）
- opencode: [opencode.ai/docs](https://opencode.ai/docs/)（ローカルclone `packages/web/src/content/docs`）
- Zed:
  [Agents](https://zed.dev/docs/ai/agents)、[Instructions](https://zed.dev/docs/ai/instructions)、[MCP](https://zed.dev/docs/ai/mcp)、[Skills](https://zed.dev/docs/ai/skills)、[External
  Agents](https://zed.dev/docs/ai/external-agents)
- VSCode: [Custom
  instructions](https://code.visualstudio.com/docs/agent-customization/custom-instructions)、[Instructions
  reference](https://code.visualstudio.com/docs/agents/reference/custom-instructions-reference)、[MCP
  reference](https://code.visualstudio.com/docs/agents/reference/mcp-configuration)、[Best
  practices](https://code.visualstudio.com/docs/agents/best-practices)
- Muse: [Muse custom integrations (Parallel,
  2026-11-05)](https://parallel.ai/articles/meta-muse-custom-integrations)、[Muse Connector
  Platform](https://platform.muse.ai/)、[Meta safety
  write-up](https://research.meta.ai/blog/security-and-safety-for-ai-agents-our-approach-with-muse)、[Muse Code extending
  docs](https://dev.meta.ai/docs/muse-code/extending)
