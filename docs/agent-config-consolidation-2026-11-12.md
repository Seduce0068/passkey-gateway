# エージェント設定のハーネス非依存化（Phase 1）— 2026-11-12

対象: DSH 0.2.2-rc.1（`~/.dsh` / `~/.dsh-agentrouter`）、opencode v2.2.6
作業: `~/.agents` をハーネス非依存の正本リポジトリとし、スキル・共通指示を集約。

## 目的

- スキル / AGENTS.md / サブエージェント指示 / 設定の二重管理をなくす。
- ハーネスを切り替えても同じ指示・スキルが使える状態にする。
- 完全統一できない設定（provider/model/permission）は各ハーネス側に残し、
  「意図」は共有指示に置く。

## 変更前の状態

| 種別 | DSH（agentrouter :3081） | DSH（dsh-web :3080） | opencode v2.2.6 |
|---|---|---|---|
| グローバル指示 | `~/.agents/AGENTS.md` のみ | `~/.dsh/AGENTS.md` → opencode の 43KB ＋ `~/.agents/AGENTS.md` | `~/.config/opencode/AGENTS.md` のみ |
| スキル | `~/.agents/skills`（48・うち5無効） | `~/.dsh/skills` → opencode 個人10本 ＋ `~/.agents/skills` | `~/.config/opencode/skills` 10本 ＋ `~/.agents/skills` |
| サブエージェント | Agent Preset（cordis YAML） | 同左 | `~/.config/opencode/agents` 5本 |

主な問題:

1. DSH の 2 ホームで読む指示・スキルが異なり、同じ DSH でも挙動が変わる。
2. `~/.config/opencode/AGENTS.md`（43KB）と `~/.agents/AGENTS.md`（4.7KB）で
   環境事実が矛盾（PC ブラウザ: Firefox vs Edge）し、ブリッジ節も重複。
3. スキルが 3 ツリーに分散し、`~/.agents/skills/okf` は `SKILL.md` 欠落で壊れていた。
4. 正本が git 管理外（opencode 設定のみ GitHub 管理）。

## 実施内容

1. **正本リポジトリ**: `~/.agents` を git リポジトリ化（branch `main`）。
   - 個人スキルだけを `.gitignore` whitelist で追跡（外部導入スキルは
     `.skill-lock.json` 管理のため除外）。
   - `README.md` に構成・接続方法・検証手順を記載。
2. **スキル一本化**: `~/.config/opencode/skills` の個人10本と `~/.config/opencode/skill/typst`
   を `~/.agents/skills` へ移管（計 58 ディレクトリ）。`okf` は SKILL.md と scripts を統合して修復。
   `~/.dsh/skills`（opencode への symlink）と `~/.config/opencode/skills`・`skill` を撤去。
3. **共通指示**: opencode の `opencode.jsonc` に
   `"instructions": ["~/.agents/AGENTS.md"]` を追加し、共有指示を読ませる。
   `~/.config/opencode/AGENTS.md` から環境事実（21行）とブリッジ節（30行）を削除し、
   正本参照に置換（Firefox 表記も削除）。
4. **DSH ホーム整理**: `~/.dsh/AGENTS.md` と `~/.dsh/skills` の旧 symlink を撤去し、
   `:3080` 側も `:3081` 側と同じ共有設定のみ読む状態に統一。`skills.bak-*` は退避。
   `agentrouter` プロファイルの「指示を無効化している」コメントを実態に合わせて修正
   （機能変更なし。トップレベル row のみ無効で、preset 内 row が指示を読む）。

## 検証結果

- `~/.agents/skills`: 58 ディレクトリ / frontmatter 不正 0 / `disable-model-invocation` 4。
- DSH: `dsh --profile agentrouter --dump-config` が成功（10 トップレベル entry をパース）。
  スキルカタログに移管分（ai-selection, cross-review, doc-create, okf, policy-law,
  review-flow, tech-selection, test-spec, typst, userscript-validator 等）が反映。
- opencode: `opencode debug config` で `instructions: ["~/.agents/AGENTS.md"]` を確認。
  JSONC の構文検証 OK、MCP 13 サーバを維持。`opencode debug agents` で
  カスタム 5 エージェント（arch/ops/security/test-author/test-reviewer）を確認。
- 旧パス: `~/.config/opencode/skills`・`skill` は存在せず、`~/.dsh` に旧 symlink なし。

## ロールバック

バックアップ: `~/backup/2026-11-12-agent-consolidation/`

| ファイル | 内容 |
|---|---|
| `agents-home.tar.gz` | 変更前の `~/.agents` 全体 |
| `opencode-config.tar.gz` | 変更前の `~/.config/opencode`（node_modules 等を除く） |
| `dsh-home-config.tar.gz` | 変更前の `~/.dsh`（AGENTS.md/skills symlink・skills.bak・profiles） |
| `dsh-agentrouter-config.tar.gz` | `~/.dsh-agentrouter/profiles`（変更後スナップショット） |
| `dsh-skills.bak-20261109-020838/` | 退避した旧スキルツリー |
| `before-snapshot.txt` | 変更前の一覧・symlink・sha256 |

手順例:

```bash
B=~/backup/2026-11-12-agent-consolidation
rm -rf ~/.agents && tar xzf "$B/agents-home.tar.gz" -C ~
tar xzf "$B/opencode-config.tar.gz" -C ~/.config/opencode
```

注: `~/.dsh-agentrouter` の変更はプロファイル先頭のコメント 3 行のみ（機能差なし）。

## Phase 2（2026-11-13 実施）: 共通コアとハーネス固有への分割

- `~/.agents/AGENTS.md` を**共通コア 28.0KB**（17セクション: 言語・正確性・調査・検証ループ・
  Git・CI・スキル・委譲・文書形式・スクリプト・環境・ブリッジ・プロジェクト関係・
  GitHub issue・優先順位・Rust・MCP原則）へ再構成。
- `~/.config/opencode/AGENTS.md` を**opencode 固有 9.5KB**（設定配置・グローバルTODO・
  サブエージェント定義/権限/必須トリガー・MCPサーバ別運用/ツール選択・仕様リンク）へ縮小。
- 二重管理の解消: 旧 43KB の重複節（環境事実・ブリッジ）は Phase 1 で削除済み。Phase 2 で
  ハーネス固有語（`Code Mode`・`execute`・`find-skills`・`arch-reviewer`・`todo.md`・
  MCPサーバ名など）をすべて opencode 側へ移動し、共通コアへの混入は **0** を確認。
- 先行レビューの指摘を反映:
  - チャット応答への YAML フロントマター/markdownlint 全面適用をやめ、**成果物ファイル限定**に変更。
  - 「既存ソリューション調査」の必須範囲を限定（1回限りのスクリプト等は省略可）。
  - 「opencode が決定する/確認する」等のハーネス固有名を「エージェント」に一般化。
- 検証: markdownlint-cli2（プロジェクト規約・MD013=120）で **0 issues**。
  DSH は新 `~/.agents/AGENTS.md` をセッションに反映済み。合計は 44.5KB → 37.5KB。

## 残課題（Phase 3）

1. サブエージェント定義の共有（`~/.agents/agents/` → opencode symlink / DSH preset 生成）。
2. MCP の単一ソース化（`~/mcp-config/mcp.json` を `~/.agents/mcp.json` へ昇格し、
   両ハーネス向けに生成 or 同期チェック）。
3. `~/.agents/bin/` に検証・生成スクリプトを追加し、ドリフト検出を自動化。
4. DSH の 2 ホーム構成（`~/.dsh` と `~/.dsh-agentrouter`）を将来どちらかに寄せるか判断。
5. 共通コア 28KB の更なる圧縮（必要になった場合）。DSH の指示予算は 65,536B/chain で、
   現状 28KB + プロジェクト指示 2.4KB は予算内。

## Phase 3（2026-11-14 実施）: サブエージェント・MCP・検証基盤の共有

### 方針

「ハーネス非依存の中立ソース」＋「ハーネスごとの生成器」の二層にする。共通化できる
意味（役割・本文・アクセス水準）だけを正本へ置き、モデル名・権限の具体表現・
プロファイル構成といった**ハーネスでしか通用しない値**は各ハーネス側の上書きに残す。

### 追加したもの

| パス | 役割 |
|---|---|
| `~/.agents/agents/<name>.md` | サブエージェント正本（frontmatter: `name` / `description` / `access`、本文=システムプロンプト）5体 |
| `~/.agents/harness/opencode/agents.json` | opencode 固有の上書き（モデル・フォールバック候補・access別の権限表） |
| `~/.agents/mcp.json` | MCP サーバ単一ソース（15サーバ、ハーネス別ネイティブ表現と未対応理由） |
| `~/.agents/bin/agents-sync.rs` | サブエージェント同期・検証（`--check` / `--apply` / `--emit-opencode` / `--emit-dsh`） |
| `~/.agents/bin/mcp-sync.rs` | MCP 同期・検証（`--check` / `--check-dsh` / `--emit-*`） |
| `~/.agents/bin/check.sh` | 統合検査（正本・スキル形式・エージェント・MCP・markdownlint） |
| `~/.agents/generated/` | 生成物（opencode 用 agents と MCP 断片、DSH 用パッチ） |

### 検証結果

- **opencode サブエージェント**: 生成結果が旧ファイルと意味的に完全一致（ヘッダコメント除く）。
  `opencode debug agents` で 5 体すべてが読み込まれ、モデル（`openrouter/freecoder` 等）と
  権限（edit/shell/subagent=deny、webfetch/websearch=ask）が維持されることを確認。
  生成ファイルは markdownlint 0 issues。
- **DSH agent-preset**: 生成パッチを `--patch` で適用した `--dump-config` が成功（9 preset 行）。
  5 体すべてで persona prefix が正本本文と**完全一致**することを YAML パースで確認。
  `--emit-dsh` の出力はホーム直下 `$DSH_HOME/cordis.patch.yml` としても読み込まれることを実測。
- **MCP**: `mcp-sync.rs --check` が opencode.jsonc の 15 サーバと完全一致、
  `--check-dsh` が web/agentrouter 両プロファイルの MCP 行と一致すると報告。
- **統合**: `bin/check.sh` が全項目で「すべて一致（ドリフトなし）」を返す（exit 0）。

### 制約と未対応

- DSH のサブエージェント選択に `allowedAgentPresets` は未設定のため、現状は
  **親 preset の継承**（`agent_preset` パラメータ未公開）。プリセット定義自体は
  ダンプ上に存在し、`allowedAgentPresets` を足せば選択可能になる。
- DSH の MCP 設定は 2 サーバ（github / jarvis）のみで、他 13 は opencode 専用。
  `mcp.json` が「未対応」と理由付きで記録している。
- 生成物は検証と参照用。実ファイルへの自動反映は `--apply`（opencode）のみで、
  DSH のパッチ適用は内容確認後に手動で行う。

### ロールバック

バックアップ: `~/backup/2026-11-14-agent-phase3/`
（`opencode-agents/`、`opencode.jsonc`、両プロファイルの `cordis.patch.yml`、sha256）。

## Phase 4（2026-11-14 実施）: DSH への実適用と検証の自動化

### 検出した不具合の修正

生成した DSH プリセットに `persona.complete: true` を付けていたが、これは
**システムプロンプト全体を置換する**設定（`dsh-system-prompt` の completeSections 処理を
ソースで確認）。ツール案内・実行時コンテキストが消え、レビュアーとして機能しない。
`complete` と `includeRuntimeContext: false` を削除し、役割を `prefix` として前置する形へ修正。
標準のツール案内と実行時コンテキストを維持したまま、役割と評価観点だけを上書きする。

### DSH への適用

ホーム直下 `$DSH_HOME/cordis.patch.yml` が**全プロファイルへ適用される**ユーザー層であることを
`--dump-config` の実測で確認し、両ホームへ配置した。

| ホーム | 配置先 | 検証結果 |
|---|---|---|
| `~/.dsh`（:3080） | `~/.dsh/cordis.patch.yml` | web=9 preset / headless=5 preset、エラー 0 |
| `~/.dsh-agentrouter`（:3081） | `~/.dsh-agentrouter/cordis.patch.yml` | web=9 preset / headless=5 preset、エラー 0 |

`:3080` は `systemctl --user restart dsh-web.service` で再起動し、新プロセス
（DSH_HOME=/home/<user>/.dsh、PID 2838446）で HTTP 401（パスキーゲート）まで正常を確認。
`:3081` は本セッションが稼働中のため未再起動（次回起動時に反映）。

### プリセット本文の一致検証

`--dump-config` を YAML パースし、5 体すべてで `persona.prefix` が正本本文と
**完全一致**（文字数まで同一）することを確認した。

### 選択有効化の制約（未適用・意図的）

- `spawn_teammate`（Agent Teams）はプリセット選択のパラメータを持たない。
- `subagent` ツールで選択するには `allowedAgentPresets` が必要だが、`tool-subagent` 行は
  プロファイル層で `disabled: true` であり、かつ patch はネストした preset 内の同名行には
  適用されない（実測: `allowedAgentPresets` が付いたのはトップレベル 1 行のみ）。
- 有効化には agent-team 系の無効化を伴うため、現在の運用（Agent Teams 使用）を
  置き換える判断が必要。**手順は生成物末尾にコメントとして同梱**し、適用は保留した。

### 検証の自動化

- `agents-sync.rs --check-dsh`: 両ホームの `cordis.patch.yml` が生成物と一致するか検査。
- `check.sh` に統合し、全 7 項目（正本・スキル形式・エージェント同期・DSH適用・
  MCP/opencode・MCP/DSH・markdownlint）で「すべて一致」を確認。

### ロールバック

`~/backup/2026-11-14-agent-phase3/before-phase4.txt`（適用前の状態）と
`dsh-homes-config-pre-phase4.tar.gz`。適用前は両ホームともパッチ未配置だったため、
`rm ~/.dsh/cordis.patch.yml ~/.dsh-agentrouter/cordis.patch.yml` とサービス再起動で復帰できる。

## Phase 5（2026-11-14 実施）: MCP 生成物の実設定流し込み

### 実装

`mcp-sync.rs` に `--apply` を追加した。`opencode.jsonc` の `mcp` ブロック**だけ**を
生成物で置換し、他の記述は保持する。

安全策:

1. 置換範囲は `"mcp": {` から対応する閉じ括弧までを機械的に特定する（他セクションに触れない）。
2. 既存の日本語・英語コメントは正本 `mcp.json` の `$comment` へ事前に取り込み、
   生成時に復元する（コメント消失を防ぐ）。
3. 書き込み前に生成結果を**素の JSON として構文検証**し、不正なら中止する（fail closed）。
4. `enabled` フィールドから `disabled` を導出し、二重管理を排除する。

### 適用結果

| 検証 | 結果 |
|---|---|
| 適用前との意味比較 | **完全一致**（`disabled` の正規化後。差分は無指定→`false` 明示のみ） |
| `mcp` 以外の設定差分 | **なし** |
| JSONC 構文 | OK（13 サーバ、`disabled` 4件） |
| `opencode debug config` | 13 サーバ・`instructions: ["~/.agents/AGENTS.md"]` を確認 |
| `opencode debug agents` | 19 体（カスタム 5 体 +組み込み） |
| `check.sh` 全 7 項目 | すべて一致 |

バックアップ: `~/backup/2026-11-14-agent-phase3/opencode.jsonc.pre-mcp-apply`。

## opencode の Agent Teams（ensemble）

### 結論

`@hueyexe/opencode-ensemble@0.20.0` で DSH 相当の Agent Teams が使える。
2026-11-11 の隔離ラボでライフサイクルは実機完走済み（team_create → spawn → status →
shutdown → cleanup）。

### 必須の追加作業

opencode v2 はプラグイン tool を既定で Code Mode に登録するため、ensemble の `team_*`
14 ツールがネイティブ一覧に出ない。正本化した互換プラグイン
`~/.agents/harness/opencode/plugins/ensemble-native.ts` を **ensemble の後に**読み込ませて
`options.codemode` を `false` に更新する。本体改造・上流 PR は不要。

### 導入手順（3 ステップ）

1. `ensemble-native.ts` を `~/.config/opencode/plugins/` へ配置。
2. `opencode.jsonc` の `plugins` 配列へ **ensemble → 互換プラグイン**の順で追記。
3. worktree を使う場合は `permissions` で `external_directory` を許可。

詳細は `docs/opencode-agent-teams-2026-11-14.md` を参照。

### 未導入の理由（現状）

1. 現在の主力は DSH の Agent Teams（本セッションで稼働中）。並行導入はタスクボードと
   セッションを二重化する。
2. teammate メッセージ収集と worktree merge が未検証で、実運用の信頼性が未確定。
3. 導入は 2 行追記とファイル 1 つで完結するため、必要時に即座に有効化できる。
