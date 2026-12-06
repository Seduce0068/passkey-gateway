# DSH にあって opencode に無い機能の代替可否（2026-11-11）

対象:

- DSH `0.2.2-rc.1`（`/home/<user>/.npm-global/lib/node_modules/@deepseek-ai/dsh`）
- opencode `v2.2.6`（インストール済み。最新は `v2.2.7` / 2026-11-10）
- opencode ソース clone `v2.2.5`（`/home/<user>/ドキュメント/作業用/opencode`、2026-10-31）
- v2.2.6 のリリースノート、インストール済みバイナリ内の文字列、npm/GitHub の公開情報

## 結論

**「プラグインで大体なんとかなる」が、置き換え不要なものが多い。**
opencode v2.2.6 は、DSH の主要機能のうち Goal・Schedule・Skills・Plan・MCP resources・
背景 subagent/shell・Artifacts・worktree・TUI/GUI プラグイン SDK を既に標準で持つ。
本当に差が残るのは次の4系統。

1. **Agent Teams**（名前付き teammate・共有タスクボード・inbox メッセージ）
2. **Workflow**（モデルが書いた JS スクリプトで `agent()/parallel()/pipeline()` を fan-out）
3. **OS レベルの sandbox**（per-call の read-only / workspace-write 強制）
4. **DSH 固有の配布・UI 基盤**（profile bundle/patch/HMR 階層、plugin market UI、`present`/Office プレビュー等）

このうち 1 と 2 は、**V2 対応の既存プラグイン**で実用レベルに代替できる。
3 はプラグインで「近似」はできるが、カーネル強制ではないので漏れが出る。
4 はプラグインでは埋まらず、ホスト側の設計差として残る。

---

## 1. opencode 標準で足りるもの（プラグイン不要）

| DSH 機能 | opencode の現状 | 根拠 |
|---|---|---|
| Goal（永続目標＋自動継続） | **標準搭載済み**。内部プラグイン `opencode.goal`、`/goal <objective> / pause / resume / clear`。judge モデルが done/continue/blocked を判定し、round 上限・stall・compaction・再起動時 pause まで実装 | `packages/core/src/plugin/goal.ts`（clone v2.2.5）、v2.2.6 バイナリ内に `opencode.goal` とコマンド説明を確認 |
| Schedule（定期実行） | **標準（実験的）**。`experimental.schedules: true` で `schedule_create / list / pause / resume / delete`、cron / every / in / at、`if`/`until` の shell・Code Mode チェック、SQLite lease で多重起動時も1回だけ発火 | `packages/core/src/schedule.ts`、`packages/core/src/tool/plugin/schedule.ts`、v2.2.6 バイナリ |
| Skills | 標準。`.opencode/skills/<name>/SKILL.md`、`~/.config/opencode/skills`、`.claude/skills`、`.agents/skills` を探索。`skill` ツールで on-demand ロード、permission で制御 | ソース clone `docs/skills.mdx` |
| Plan mode | 標準の Plan primary agent。編集禁止、`question` 許可、plan ファイル出力 | `docs/agents.mdx` |
| MCP（tools/resources） | 標準。local/remote、`list_mcp_resources` / `read_mcp_resource` も標準ツール | `packages/core/src/plugin/internal.ts`、`tool/plugin/mcp-resource.ts` |
| 背景ジョブ | 標準。bash の `background: true`、subagent の `background: true`、完了時の自動通知、`opencode run` は背景ジョブの完了まで待つ | `tool/plugin/shell.ts`、`tool/plugin/subagent.ts`、v2.2.6 release notes |
| Subagent | 標準。`subagent` ツール、foreground/background、既存 sessionID への追記、child session 間の移動、nesting depth（既定1） | `tool/plugin/subagent.ts`、`docs/agents.mdx` |
| Ask user / Todo / Web / MCP / ACP / SDK / compaction / token 表示 | 標準 | `tool/plugin/*`、`docs/tools.mdx` |
| Worktree | 標準ツール（`worktree_create/list/remove`）＋ `opencode run -w` | `tool/plugin/opencode.ts`、v2.2.6 release notes |
| 成果物（present 相当） | `experimental.artifacts: true` で `artifact_create/read/update/delete`、ローカル静的配信＋plugin 側 provider | v2.2.4/2.2.5 release notes、`tool/plugin/artifact.ts` |
| TUI/GUI プラグイン | 標準 SDK。TUI は `@opencode/plugin/tui`（slot, panel, dialog, toast, tabs, keymap, storage）。Desktop/Web は GUI plugin SDK（toast/dialog/tabs/composer/code block/theme/settings） | `packages/plugin/src/tui/context.ts`、`packages/plugin/src/gui/*`、v2.2.6 release notes |
| plugin 管理 | `opencode plugin list/add/check/update/remove`、ローカル `.opencode/plugins`、npm、ソース変更の hot reload | `opencode plugin --help`、`packages/core/src/plugin/module.ts` |

注意点:

- opencode の Goal は **`/goal` コマンド駆動**。DSH のようにモデルが `create_goal` ツールで
  自分から目標を作ることはできない（v2.2.5 ソース時点）。
- opencode の Schedule は **作成したセッションに属する**。DSH のように「毎回新しい会話へ配信」
  「既存の別会話へ配信」は標準では選べない。
- opencode の背景ジョブは完了通知中心で、DSH の `job_output/job_list/job_kill` のような
  明示的な3ツールは無い。

---

## 2. 既存プラグインで代替できるもの

### Agent Teams → `@hueyexe/opencode-ensemble`

- 配布: `opencode plugin add @hueyexe/opencode-ensemble@0.20.0`（npm 最新 0.20.0）
- V2 対応: README に「OpenCode v2 は `plugins` 配列」と明記。依存に `@opencode/plugin 2.0.3`、
  Node >= 24 必須（この環境は Node v24.22.2 で条件を満たす）
- 提供機能（14 ツール）:
  - team_create / team_spawn / team_shutdown / team_merge / team_cleanup / team_status / team_view
  - team_message / team_broadcast / team_results
  - team_tasks_list / team_tasks_add / team_tasks_complete / team_claim
- DSH Agent Teams（9 ツール、shared task board、inbox）との違い:
  - DSH は**同一ワークスペース共有**。ensemble は**teammate ごとに git worktree を切って後で merge**
  - DSH は `wait_agent` で待つ。ensemble はメッセージ駆動＋watchdog/stall 検出
  - ensemble は dashboard（既定 `http://localhost:4747`）と TUI sidebar widget を持つ
- 導入時の必須設定: teammate の worktree へのアクセス許可
  - v2: `permissions` 配列で `external_directory` を allow
  - v1: `permission.external_directory` マップ
- **実機検証済み（2026-11-11、隔離環境）**: team_create → spawn → status → shutdown → cleanup の
  ライフサイクルは動作。V2のCode Mode問題も**ローカル互換プラグイン**で解決済み（§6.2）。

### Workflow（マルチエージェント編成）→ 既存プラグイン候補

DSH の `workflow` ツールは「モデルが JS スクリプトを書き、`agent()/parallel()/pipeline()/
phase()/log()` で子エージェントを fan-out し、JSON を返す」もの。完全同型の V2 プラグインは
確認できていないが、目的別の候補はある。

| プラグイン | 特徴 | V2 互換の見込み |
|---|---|---|
| `openchoreographer` | OpenCode V2 専用。14 agents、orchestrator / worker / reviewer、背景 subagent、review panel、`/choreographer` 設定 | README に「Requires OpenCode V2 (plugin API 2.2.x), Node 22.6+」と明記 |
| `open-artisan` | 8 フェーズの状態機械＋独立 reviewer＋品質ゲート。DSH の workflow より「規律強制」型 | 2026-06 更新で v1 時代の可能性が高く、v2 実機確認が必要 |
| `flow-opencode` | skills-first の計画・実行、durable state、検証/レビューゲート | 2026-11 更新。要 README 確認 |
| `opencode-easy-workflow` | Kanban 型オーケストレーション | 2026-04 更新。v1 の可能性 |
| `opencode-cortex-mode` | 単一ターンで TypeScript ワークフローを実行。「DeepSeek Harness architecture」を明示 | 2026-08 更新。要確認 |

DSH の script 型 workflow がどうしても必要なら、V2 plugin API で自作するのが確実。
`ctx.tool.transform` で `workflow` ツールを追加し、スクリプトを Worker/子プロセスで実行、
`agent()` は `ctx.session.create` → `ctx.session.prompt` → `ctx.session.wait` →
`ctx.session.context` で最終テキストを取り出す。`parallel()` は `Promise.all`、構造化出力は
Effect Schema / Zod で検証。DSH の `dsh-tool-workflow` の入出力（`meta/script/args`、
`{kind, runId, agentsStarted, result}`）をそのまま踏襲できる。

### その他の部分的代替

| DSH | opencode 側 |
|---|---|
| `present` / deliverables | `experimental.artifacts` ＋ GUI plugin。Office→PDF プレビューは無い |
| `jobs` の明示ツール | bash/subagent の背景実行＋自動通知。明示ツールは自作可能 |
| `session-query` | TUI/Desktop の検索。モデル向けツールは無い |
| `worktree` ツール | 標準 |
| auto-review / ralph | subagent / goal / hook で近似可能。専用機能は無い |

---

## 3. プラグインでは埋めにくいもの

1. **OS レベル sandbox**
   - DSH は `read-only` / `workspace-write` / `danger-full-access` を bash・fs・terminal に
     一括適用し、強制できなければ `SANDBOX_UNAVAILABLE` で失敗する。
   - opencode v2 は permission（allow/ask/deny）と shell コマンドのリスクスキャナはあるが、
     子プロセスのファイル書込みをカーネルで閉じる実装は見当たらない
     （ソースに bwrap/landlock/seccomp 等の実装なし。system prompt も「not in a sandbox」と明記）。
   - プラグインで `permission.evaluate` と `tool.execute.before` を使い、bash を `bwrap` で
     ラップし、read/write/edit のパスを検査する「近似」は可能。ただし MCP ツール・他プラグイン・
     直接 spawn など全経路を塞ぐ必要があり、DSH の保証と同等にはしにくい。
   - 機密性が重要な作業は DSH に残すか、コンテナ/VM に寄せるのが安全。

2. **DSH の profile/bundle/patch/HMR 階層と plugin market UI**
   - opencode は `opencode.json` の優先順位＋`plugins` 配列＋ローカル plugin hot reload で
     機能上は近いが、bundle の積層・patch 行の上書き・market UI・version exemption/rollback は無い。
   - これはホストの設計差であり、プラグインでは埋められない。

3. **DSH Web GUI の一部**
   - opencode にも Desktop/Web GUI と GUI plugin SDK があるため「GUI が無い」わけではない。
   - ただし DSH 固有のサイドバー（browser/document preview/terminal）、action cards、
     trajectory、plugin market、`present` の成果物カード、Office→PDF プレビューは無い。
     必要なら GUI plugin として個別移植。

4. **DSH の実験機能**
   - liveshare、voice input、speech-to-text、CoT translation、translator、forge、
     badge skills、session inspector、deepseek account 連携など。
   - 一部は goal/subagent/hook で近似できるが、専用実装は無い。必要性が低いものが多い。

---

## 4. 推奨シナリオ

### A. opencode を主環境にし、DSH は「重い並列・sandbox・成果物」用に残す

1. opencode 標準の `/goal`、`experimental.schedules`、artifacts、背景 subagent をまず使う
2. Agent Teams が必要なら `@hueyexe/opencode-ensemble` + ローカル互換プラグインを試験導入（worktree permission 必須）
3. Workflow は自作プラグイン（`work/opencode-lab` に試作あり）を使う。`openchoreographer` は403解消後に再検討
4. sandbox と DSH 固有 UI は DSH に残す

### B. opencode へ完全移行する

1. ensemble を導入し、実機で spawn/message/task board/merge を検証
2. DSH workflow を使っているタスクだけ、V2 plugin の `workflow` ツール（ラボ試作を実プロジェクト向けに調整）
3. sandbox は bwrap ラッパー plugin を自作するか、危険作業のみ DSH/コンテナへ
4. profile/market/`present` は「無くなる」前提で運用を組み直す

### C. DSH の Agent Teams を opencode から使う（非推奨）

- DSH の team/workflow ツールは内部モデルツールであり、MCP サーバとして公開されていない。
- opencode から使うには DSH SDK/headless を叩く MCP ブリッジを自作することになり、
  状態が二重化する。プラグインで opencode 側に実装する方が素直。

---

## 5. 未確認・要検証

- `@hueyexe/opencode-ensemble@0.20.0` の実タスクでの動作（team lifecycle は確認済み。teammate message/結果収集、worktree merge、TUI widget
  は未検証）
- `openchoreographer` の実機動作（この環境ではnpm依存の403で導入失敗。下記参照）
- DSH の Agent Teams と ensemble の意味差（共有 workspace vs worktree+merge）が運用に与える影響
- 実プロジェクトでの権限設定（`permissions` の `external_directory`）とモデル呼び出しを伴うE2E

## 6. 隔離ラボでの実機検証（2026-11-11）

グローバル設定（`~/.config/opencode`）と既存セッションを変更しない方針で、ワークスペース内に
`work/opencode-lab/` を作り、`HOME` / `XDG_*` / npm cache をすべてその中へ固定して検証した。
`opencode serve` は `127.0.0.1` の別ポート（4789/4790/4791/4792）で起動し、モデル呼び出しは行っていない。
ensemble の dashboard は `.opencode/ensemble.json` の `dashboardPort: 0` で無効化した。

| 検証 | 結果 | 根拠 |
|---|---|---|
| `@hueyexe/opencode-ensemble@0.20.0` のロード | **成功（active）**。`source.type=package`、`features={server,tui,rpc}` | `GET /api/plugin` の `ensemble` エントリ。ログに `loading plugin id=@hueyexe/opencode-ensemble@0.20.0` |
| opencode 標準 Goal | **active**。`/api/command` に `goal`（"keep working until an objective is met [pause?resume?clear]"）が出現 | `opencode.goal` が plugin inventory に active、`/api/command` |
| 自作のDSH互換workflowプラグイン | **成功（active）**。`workflow` ツールと `workflow-lab` コマンドを登録。`bun test` **36 pass**（engine 16 + plugin 12 + sandbox 8） | `state:{status:"active"}`、`/api/command` に `workflow-lab`、`work/opencode-lab/evidence/plugin-inventory-sandbox-workflow.json`、`commands-sandbox-workflow.json` |
| `openchoreographer@1.5.0` のロード | **失敗（failed）**。npm依存の取得で `403 Forbidden - GET https://registry.npmjs.org/wrap-ansi/-/wrap-ansi-7.0.0.tgz` | plugin inventory の `state:{status:"failed"}`、サーバログ |

### 6.1 workflowプラグインの実装内容（サンドボックス強化版）

`work/opencode-lab/project3/.opencode/plugins/dsh-workflow/` に、DSHのworkflowツール互換の
プロトタイプを実装した。V2 Promise plugin APIで、`ctx.tool.transform` により `workflow` ツール、
`ctx.command.transform` により `workflow-lab` コマンドを登録する。

実行モデルは**別プロセスのNode＋Node permission model＋子プロセス内vm**の二層。

- `sandbox.ts`: `runner.mjs` を別プロセスで起動。Node permission model
  （`--permission --allow-fs-read=runner.mjs`）でfs書込み・child_process・worker・addonを拒否。
  `--max-old-space-size`、cwd `/`、envは `PATH`/`LANG` 等のみにsanitize。
  親子はstdioのJSON行プロトコル（`agent`/`phase`/`log`/`done` ↔ `run`/`agentResult`）で通信し、
  親側でagentのmock/live実行とJSON Schema検証、回数制限を行う。timeoutで子をSIGKILL。
  bwrapは `bwrap:"auto"` のときだけ追加（`--unshare-net` / `--unshare-pid`）。
  子を起動できない場合は**fail closed**（弱いin-process vmへはフォールバックしない）。
- `runner.mjs`: 子プロセス側。`node:vm` サンドボックスでスクリプトを実行し、
  process/require/fetch/timersを渡さない。`agent()` は親へのIPC要求として実装。
- `engine.ts`: 親側のJSON Schema検証と、テスト・デバッグ用のin-process実行（`executor:"vm"`）。
- `index.ts`: ツール入出力はDSHと同じ `{meta, script, args}` → `{kind:"foreground", runId,
  agentsStarted, result}`。`mode:"live"` は `ctx.session.create → prompt → wait → context` で
  子セッションを駆動し、`mode:"mock"` はモデル呼び出しなしで実行する。
- テスト: `bun test tests/`（**36 pass** = engine 16 + plugin 12 + sandbox 8）。
  プラグイン結合テストは `@opencode/plugin` をモックし、登録toolをmockモードで実行（vm/subprocess両方）。
  sandboxテストは、Node permission modelによるfs読取・child_process拒否、agent往復、schema検証、
  timeout後のkillと再実行、env sanitize、bwrap planを確認。

既知の限界:

- 完全なコンテナではない。bwrapが使えない環境（現在のDSHサンドボックス内など）ではネットワークは
  カーネルレベルで遮断されず、子vmのエスケープ耐性に依存する。信頼できないコードはコンテナ/VMで実行する。
- `mode:"live"` の配線（単一/複数agent・schema検証・失敗時abort）は `work/workflow-live-trial` で
  ローカル7Bと認証不要のopencode無料モデルを使って検証済み。実プロジェクトでの権限・品質は未検証。
- `runner.mjs` はimport graph外なので変更はサーバ再起動で反映される。

### 6.2 ensemble のプロジェクト単位トライアル（隔離環境・ローカルモデルのみ）

`work/ensemble-trial/` に使い捨てgitリポジトリを作り、隔離HOME/cache・`--standalone`・
ローカルOllama（qwen2.5:3b/7b）だけで ensemble 0.20.0 を動かした。クラウドAPI・認証情報・
グローバル設定は不使用。

結果:

- **ツールのライフサイクルは完走**: team_create → team_spawn（子セッション生成、status=busy）→
  team_status → team_shutdown → team_cleanup（team=archived）。DBの状態遷移も確認。
- **teammateのメッセージ/結果収集は未達**: 小型ローカルモデルが報告前にshutdownしたため。
- **重要な実装上の発見**: opencode v2はプラグインtoolを既定でCode Modeに登録する
  （`Tool.Options.codemode` 既定true）。ensemble 0.20.0 は `options` を指定していないため、
  未パッチだとネイティブtool一覧には `execute` しか出ず、小型モデルは `read` 等に誤誘導される。
  隔離キャッシュ内の `v2-tools.ts` に `options: { codemode: false }` を追加したところ、
  `team_*` 14ツールがネイティブで露出し、上記ライフサイクルが動作した
  （証跡: `work/ensemble-trial/evidence/proxy-tool-list.jsonl`）。
- **Code Mode問題は本体無改造で解決**: `work/ensemble-trial/compat/ensemble-native/` を
  ensembleの後に読み込むと、`team_*` 14ツールがネイティブで露出することを実機確認した。
  ローカルOllama（qwen2.5:3b）の実リクエストで tools 26個中 team系14個を確認
  （証跡: `work/ensemble-trial/evidence/tools-audit.log`、`compat-summary.txt`）。
  上流PR・本体パッチ・グローバル設定変更は不要。
- 本番採用には引き続き、実プロジェクトでの worktree/merge・message収集の検証が必要。
  詳細と再現手順は `work/ensemble-trial/README.md`。

### 6.3 workflow liveモードのE2E（隔離環境・ローカルモデルのみ）

`work/workflow-live-trial/` に使い捨てリポジトリを作り、workflowプラグインの `mode:"live"` を
ローカルOllama（qwen2.5:7b）で実行した。クラウドAPI・認証情報・グローバル設定は不使用。

結果:

- `workflow` ツールが **completed**。`isolation: node-permission`（subprocess + permission model）。
- 親セッションとは別に**子セッション "workflow agent" が生成**され、prompt → wait → context の
  経路で assistant text を抽出し、`{ answer: ... }` を返却した。
- **複数agent＋schema検証も成功**: `agent` 2回（read-onlyの `explore` 指定）を実行し、
  `agent(..., {schema})` の戻り値をJSON Schemaで検証。
- **参考記録（再利用禁止）**: `opencode/deepseek-v4.1-flash-free`（opencode Zen無料枠）でも
  複数agent＋schemaは成功した。ただし**Zen無料モデルはopencode以外のHarness/CLI自動化での利用が
  規約上グレー**のため、この構成は再現手順から除外し、今後は opencode-go / NVIDIA無料 / ローカルOllama
  のみを使う（`work/workflow-live-trial/evidence/MODEL-POLICY.md`）。
- **失敗時abortも成功**: script内の `throw` で `workflow` ツールが **error** になり、
  部分結果を返さないことを確認。
- リポジトリはcleanのまま（編集・worktreeなし）。回答品質はモデル依存だが、
  無料モデルでも実用可能な水準。
- 証跡: `work/workflow-live-trial/evidence/` の `multi-agent-live.jsonl`、
  `free-model-multi-agent.jsonl`、`free-model-abort.jsonl`、各summary。
- 再現手順: `work/workflow-live-trial/README.md`

判断:

- **Agent Teams は ensemble でライフサイクル動作を確認**。V2ローダーが `id`+`setup` を読み、
  team_create/spawn/status/shutdown/cleanup が動作した。Code Mode問題はローカル互換プラグインで
  解決済み（本体無改造）。teammate message/結果収集・worktree mergeは実タスクで追加検証が必要。
- **DSH互換workflowは自作可能で、ロード・登録・モック実行まで確認済み**。ローカルの
  `.opencode/plugins/<dir>/index.ts` から `Plugin.define({id, setup})` を export し、
  `ctx.tool.transform` / `ctx.command.transform` で登録できる。実エンジンでは
  `ctx.session.create/prompt/wait/context` を使う。
- **openchoreographer はこの環境では導入不可**（少なくとも 1.5.0）。403 はレジストリ側/依存解決の問題で、
  プラグイン自体のV2非互換ではない。再試行するか、DSH型 workflow を自作するのが確実。

安全性:

- グローバル設定・既存セッション・既存プラグインには書き込みなし。
- 検証用サーバは終了済み。隔離HOME・npm cache・tarball展開物は検証後に削除し、設定例と
  workflowプラグイン、テスト、ログ抜粋のみ残した。
- モデルAPI呼び出し・実ファイル編集・git操作は行っていない。
- サブプロセス＋Node permission model はコンテナではない。bwrap不可時はネットワーク遮断がなく、
  子vmのエスケープ耐性に依存する。信頼できないコードはコンテナ/VMで実行すること。

再現手順と残した成果物: `work/opencode-lab/README.md`（workflow/sandbox）と
`work/ensemble-trial/README.md`（ensembleトライアル）を参照。
