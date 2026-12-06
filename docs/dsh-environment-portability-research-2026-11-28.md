---
type: Research
title: "DSH 環境・設定の構築／配布／他ハーネス移行の容易化調査"
description: "swarm-research（完全無制限プロファイル）R1〜R6 の出典付き調査レポート"
tags:
  - dsh
  - portability
  - environment
  - distribution
generated:
  by: dsh-agent
  at: "2026-11-28T19:27:56+09:00"
verified:
  at: "2026-11-28T19:27:56+09:00"
status: stable
---

## 調査の目的と範囲

目的は次の 3 点である。

1. 新環境で DSH を再構築する手順の容易化。
2. 設定を他人へ配布する仕組みの容易化。
3. 他ハーネス（opencode / Claude Code / Codex / Cursor）への移行・併用の容易化。

情報源は `hybrid`（ローカル設定・実装チェックアウト＋公式／コミュニティ Web）。
親が CLI と実ファイルで Runtime Proof を取り、子の報告は仮説として扱った。
実装・設定変更・コミットは行っていない。macOS 実機検証と秘密情報の出品は範囲外。

## 結論（先出し）

- **車輪を再発明しない**。設定の export/import はコミュニティに実装済み
  （`dsh-config-manager`、MIT、397 stars、最終コミット 2026-11-27）がある。
  まずこれを試用し、自前の移行スクリプトを作る前に採用可否を判断すべき。
- **公式が用意しているのは「部品」だけ**。設定共有の専用ガイド／コマンドは
  見当たらず、`cordis.patch.yml` のファイル管理と `--dump-config` 検証が
  公式の安全な手段である。配布物は patch 断片とマージ手順で設計する。
- **ローカルの配布リポジトリ（`dsh-config-export/`）には再現性のギャップが
  8 件ある**（バージョン表記、bundle 差分、パスプレースホルダ、
  除外物の再投入手順など）。ここを直す費用対効果が最も高い。
- **移行のバックボーンは `~/.agents` のハーネス非依存正本**だが、
  配布リポジトリの同期対象は `AGENTS.md` と Skills のみで、
  `agents/` / `mcp.json` / `bin/` / `generated/` は対象外。
- **他ハーネスは `AGENTS.md` 一本化で吸収できる**が、読み込み規則は
  ハーネスごとに異なる（特に Claude Code の `CLAUDE.md` 優先、
  Codex の 32 KiB 上限、OpenCode の URL 取得失敗時挙動に注意）。

## 1. 確認済み事実

### 1.1 設定はレイヤーで合成され、config は行全体置換

公式設定ガイドは「bundle layer → profile layer → user patch layer」の順で
後者が前者を上書きし、実質的な設定ツリーは patch レイヤーから 100% 合成される
と述べる。ルートの `cordis.yml` は空の基底にすぎない
（[Configuration](https://deepseekdocs.com/en/docs/user-guide/configuration)）。

適用順は `profile.bundles → win32 shell → profile cordis.patch.yml →
$DSH_HOME/cordis.patch.yml → --patch override` で、ホーム層が全プロファイル
共通の最優先になる
（[config-publish](https://deepseekdocs.com/en/docs/learn/dev/config-publish)）。

patch は entry id で位置づけられ、`config` は deep merge ではなく行全体置換、
`name` 不一致は黙ってスキップされる（同上 Configuration）。
このため旧 patch を丸ごとコピーする移行は危険で、id / name と欠落キーを
個別に確認する必要がある。

親の Runtime Proof: 実装チェックアウトの `dsh --profile web
--dump-config-schema` が JSON Schema を出力し、コメントに
「Bundle, profile, home, and CLI layers apply in that order. A patch config
replaces the whole config.」と明記していた。実 `dsh --help` にも
`--dump-config` / `--dump-default-config` / `--dump-config-schema` が見える。

### 1.2 ユーザーが変更できる値は settings.yaml、秘密は credentials

deployer 固定値は patch、ユーザーが UI で変える値は
`~/.dsh/settings.yaml`（`dsh-settings-file` が hot-publish）に分離される
（[Configuration](https://deepseekdocs.com/en/docs/user-guide/configuration)、
[Settings System](https://deepseekdocs.com/en/docs/user-guide/settings)）。
認証情報は `.credentials.yaml`（0600 で原子書き込み）または環境変数レイヤーに
置く。環境レイヤーの優先順は process env > 作業ディレクトリの `.env` >
`~/.dsh/.env`。配布テンプレートはこの 3 分離（patch / settings / secrets）
で設計すべきである。

### 1.3 新環境構築の公式ルート

README は Node.js インストール後に `npx @deepseek-ai/dsh web` を案内する
（[公式 README](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/README.md)）。
初期設定は Web UI の Settings → Models で API key を保存し、
Choose workspace で作業ディレクトリを選ぶ
（[user guide](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/docs/user/guide/index.md)）。

プロファイルをテンプレートから作り直す `--from-default-profile` は、
既存 target を依存・`node_modules`・patch ごと削除して置換する。
公式 upgrade guide は、実行前に `cordis.patch.yml` を退避し、
`dsh plugin --profile <name> add <package>` で再インストールしてから
patch を戻す手順を案内する
（[upgrade
guide](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/docs/upgrade-guide/v0.2.1-alpha.2/from-default-profile-replaces-target/guide.md)）。

公式のアップグレード基本方針は「旧環境を残し、新しい DSH_HOME と
テスト用 workspace で source build を検証してから、日常のエントリポイントを
切り替える」である
（[Upgrade and migration](https://deepseekdocs.com/en/docs/guides/upgrade-migration)）。
旧.profile ディレクトリを丸ごと上書きしない、新旧 runtime を同じ writable
home で同時実行しない、バックアップが唯一の rollback 手段、といった注意が
明記されている。Session storage v2→v3 は移行コマンドがなく、Session を
open したときに自動移行される。

### 1.4 公式が提供する「配布の部品」

- **plugin index**: UTF-8 JSON（既定最大 128 MiB）を 2xx・リダイレクトなしで
  静的ホストに置き、実験的バンドル Custom plugin indexes を有効化すると
  Plugins ページの Discover タブから導入できる。公式は index ソースを
  同梱しない（[plugin market](https://deepseek-harness.github.io/deepseek-harness/en/guide/plugin-market)）。
  必須フィールドは `format=1` / `title` / `plugins`、
  plugin 側は `version` / `publishTimestamp` / `source` / `engines.dsh`
  （[index format
  note](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/.agents/notes/implemented/feature/2026-10-02-plugin-market-index-format.md)）。
  generator は `pnpm --filter @deepseek-ai/dsh-plugin-market-generator start`
  で、download/read のみ行い package を install も code 実行もしない。
- **agent preset**: bundle の `package.json` に
  `"dsh": { "bundle": { "patch": "./cordis.patch.yml" } }` を宣言し、
  patch で `@deepseek-ai/dsh-agent-preset` の row を insert して配布する
  （同梱 dsh-doc スキル `references/compositions.md`）。
- **MCP**: overlay の単一 `insert` パッチを
  `$DSH_HOME/profiles/<name>/cordis.patch.yml`（profile 単位）または
  `$DSH_HOME/cordis.patch.yml`（全 profile）へマージする。
  既存ファイルの上書きは禁止
  （[mcp-memory](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/docs/user/guide/mcp-memory.md)）。
- **検証**: `--dump-config` は各行の供給元ファイルと変更した overlay を
  `# ==` コメントで出力し、`!!js` 式は評価せず保持する
  （[CLI reference](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/apps/cli/reference/README.md)）。

### 1.5 既存ソリューション（再調査の結果）

Agent Skills / AGENTS.md の標準化と同様、自作前に既存ソリューションを
評価した。車輪の再発明を避けるため、まず次の 2 つを試用すべきである。

| 候補 | 機能 | ライセンス | 活動性 | 評価 |
| --- | --- | --- | --- | --- |
| [dsh-config-manager](https://github.com/xiajiajun516/dsh-config-manager) | settings / providers / plugins / MCP / skills / presets / workspaces / AGENTS.md の backup・restore・export・import・migrate・sync | MIT | 397 stars、open issues 11、最終コミット 2026-11-27 | **再利用推奨** |
| [wjf1/dsh-portable](https://github.com/wjf1/dsh-portable) | DSH_HOME 全体を単一 `.dshpkg` に梱包し、オフライン復元（node_modules 込み） | MIT | 3 stars、issues 0、最終コミット 2026-11-15 | エアギャップ用途のみ参考 |

- `dsh-config-manager` はデフォルトで API Key / Token / Password を
  export せず、SecretScanner を経由し、暗号化バックアップは
  scrypt + AES-256-GCM（パスワードはメモリのみ）。
  peerDependencies は `@deepseek-ai/dsh-*` >=0.1.0-rc.6 <0.3.0-0、
  Node `^22.19.0 || >=24.0.0`。インストールは
  `dsh plugin --profile web add dsh-config-manager@latest`。
- `dsh-portable` は `.credentials.yaml` が opt-in（既定 off）で、
  任意 passphrase の AES-256-GCM コンテナを提供。
  `engines` は dsh >=0.1.7-rc.2、Node `^22.15.0 || >=24.0.0`。
  同名の別プロジェクト（デスクトップ配布版）と混同しないこと。
- 両者とも現在のローカル DSH 0.2.2-rc.5 / Node v24 系で互換範囲内。
  ローカルの既存調査
  `passkey-gateway/docs/dsh-plugin-markets-research-2026-11-26.md` は
  Discover インデックスの市場調査で、これらには触れていない（重複なし）。

### 1.6 クロスハーネス共通基盤

`~/.agents` がハーネス非依存の正本で、`AGENTS.md` / `skills/` / `agents/` /
`mcp.json` / `bin/` / `references/` / `generated/` を保持する。
DSH は共有ルートを明示設定 > `DSH_AGENTS_HOME` > `~/.agents` の順で解決し、
`~/.agents/AGENTS.md` と `~/.agents/skills` を追加設定なしで読む。
opencode は `opencode.jsonc` の `instructions` 配列で同じ AGENTS.md を読み、
`~/.agents/skills` をグローバル互換ソースとして自動検索する
（`~/.agents/README.md`、DSH 同梱 `dsh-home-paths` / `dsh-skill-filesystem`）。

- `agents-sync.rs` は `~/.agents/agents/<name>.md` を正本として、
  opencode 用 Markdown と DSH agent-preset パッチを `generated/` へ生成し、
  `--check` でドリフト検出、`--apply` で書き込む。
  DSH 側へは手動 `cp` とサービス再起動が必要（自動反映ではない）。
- `mcp-sync.rs` は `~/.agents/mcp.json` を単一ソースとして、
  `--check` / `--check-dsh` / `--emit-*` / `--apply` を提供する。
  ハーネスごとに `supported: false` の非対称があり、
  DSH 専用（github / jarvis）と opencode 専用（context7 / exa / tavily 等）が
  分かれる。
- `agent-bridge` は共有フォルダの `tasks/` / `results/` / `status/` に
  frontmatter 付きで受け渡す契約で、専用サーバを持たず人間が
  meat prompt proxy になる。相互再帰は depth 1、
  自動ポーリング禁止、他エージェント出力の無条件実行禁止。
- Agent Skills はディレクトリ単位の `SKILL.md` 形式で portable で、
  `scripts/` / `references/` / `assets/` は skill root からの相対パスで同梱する
  （[Agent Skills specification](https://agentskills.io/specification)）。

### 1.7 ハーネスごとの AGENTS.md 読み込み規則

| ハーネス | 読み込み規則 | 併用時の注意 |
| --- | --- | --- |
| DSH | `~/.agents/AGENTS.md` と `~/.agents/skills` を既定で自動読込 | `DSH_AGENTS_HOME` で配布先を切替可 |
| OpenCode | `AGENTS.md` を公式読込。無いディレクトリでは `CLAUDE.md` を代替。`AGENTS.md` が常に勝つ | `instructions` の URL は設定ロード時に 5 秒タイムアウト、失敗時はスキップまたは前回内容を保持 |
| Claude Code | `CLAUDE.md` / `CLAUDE.local.md` が上位に有ると既定では `AGENTS.md` を読まない | `claude-md-and-agents-md` を明示設定、または `CLAUDE.md` に `@AGENTS.md` import。symlink は Edit/Write が拒否し、Windows は `core.symlinks` 注意 |
| Codex | global → project の階層チェーン。`AGENTS.override.md` が同階層の `AGENTS.md` より優先 | 合計サイズが `project_doc_max_bytes`（既定 32 KiB）に達すると追加されない |
| Cursor | プロジェクト root とサブディレクトリの `AGENTS.md` を `.cursor/rules` の代替としてサポート | 条件付きルールは `.mdc` に分離 |

出典: [agents.md](https://agents.md/)（AAF / Linux Foundation 配下、
rename + symlink 移行、closest-wins）、
[OpenCode instructions](https://opencode.ai/docs/instructions/)、
[Claude Code memory](https://code.claude.com/docs/en/memory)、
[Codex AGENTS.md](https://learn.chatgpt.com/docs/agent-configuration/agents-md)、
[Cursor rules](https://cursor.com/docs/rules)。

実務上の含意: 共通本文を `AGENTS.md` に一本化し、ハーネス固有の差分は
各側の最小ファイルに留める。Windows clone を含めるなら symlink より
`@AGENTS.md` import を選ぶ。

## 2. ローカルの現状とギャップ

`dsh-config-export/` は設定と環境情報のバックアップ兼リストア資料で、
`.env.example` は変数名のみ、SAFETY.md は除外物を列挙している。
ただし「clone 後に何をすれば動くか」の順序付き手順はない。
確認されたギャップは次のとおり（いずれも親＋R4 の二重確認済み）。

1. `dsh/versions.md` が `dsh: 0.2.2-rc.1` で、実測 `0.2.2-rc.5`
   と鮮度切れ（`dsh --version` で確認）。
2. export 側 `profiles/web/package.json` が live より bundle / dependencies
   が古く、`dshmarket` / `@klarkxy/*` / `dsh-mnemon` / `dsh-remote` 等が欠落。
3. export 側 package.json に `link:<home>/...` プレースホルダが残り、
   clone 後にそのまま npm install できない。
4. `tools/check-config.sh` は JSON/JSONC・YAML・Markdown リンクの静的検証のみで、
   バンドル解決・パス・秘密・バージョン整合は検証しない。
5. `README.md` が `gen-staging-env.sh` / `verify-staging.sh` の委譲先
   Python を未収録と明記しており、そのままだとラッパーが失敗する。
6. `tools/export-instructions.sh` は `AGENTS.md` 4 種と Skills だけを同期し、
   DSH の `cordis.patch.yml` / `package.json` / systemd / パスキー設定は対象外。
7. 同スクリプトの秘密スキャンは 5 パターン
   （`github_pat_` / `ghp_` / `sk-` / `AKIA` / `-----BEGIN ... PRIVATE KEY-----`）
   のみで、包括スキャン（Betterleaks 等）と未接続。
8. DSH_HOME 統合時に必須の `storages/workspace.json` 和集合マージが
   自動化されていない（AGENTS.md に手順はあるがスクリプト不在）。

加えて、共通基盤側にも 2 つの古い記述がある。

- `~/.agents/README.md:91` の DSH バージョンが `0.2.2-rc.1`。
- `~/.agents/skills/opencode-environment-report/README.md:21` と
  `SKILL.md` が廃止済みの `~/.config/opencode/skills/...` パスを参照
  （正本は `~/.agents/skills`、2026-11-12 廃止）。現スキルの探索自体は
  セッション提示で動いているが、README の手順は stale。

## 3. 未確認・却下した主張

- **却下**: R3 が「`~/.agents/mcp.json` に秘密らしき値が存在し得る」と
  報告した点は、R4 の全文字列走査でリテラル秘密 0 件と確認され却下した。
  認証値はすべて `{env:NAME}` または `${process.env.NAME}` 参照である。
  github エントリの `${process.env...}` 形式を `{env:NAME}` に統一するか、
  意図的なら文書化する余地は残る。
- **却下（URL）**: `deepseek-harness.github.io/.../en/guide/configuration`
  と `.../upgrade-migration` は親の `web_fetch` と R4 の双方で HTTP 404。
  実体は `deepseekdocs.com`（設定は
  `/en/docs/user-guide/configuration`、移行は `/en/docs/guides/upgrade-migration`）。
- **解消**: R1 の「公式 docs に設定共有ガイドなし」と R3 の
  「configuration / upgrade-migration ガイド発見」は矛盾しない。
  専用の共有ガイドはなく、一般設定・移行ガイドとコミュニティ
  プラグインで代替されている、という意味で R1 の主張は維持される。
- **仕組みの説明**: `get_latest_release` API は 404 だが、
  `list_releases` では `dsh-v0.2.3-alpha.2`
  （2026-11-22T11:00:39Z、prerelease）が最新。prerelease のみのため
  latest API が 404 になるのであり、タグ不存在ではない。
- **未確認**: 公式 CLI に専用の `config import` / `config export` が無い
  ことは help と repo 検索で確認したが、将来の追加はあり得る。
  現時点の結論として扱う。
- **未確認**: ローカル DSH は 0.2.2-rc.5 だが最新リリースは
  0.2.3-alpha.2（prerelease）。アップグレード判断はユーザーに委ねる。

## 4. 推奨される次の一手

実装は行っていない。以下は調査結果に基づく提案で、優先順位は編集者判断。

1. **P0 — 既存プラグインの試用**: `dsh-config-manager` を別プロファイルに
   install し、export/import を Dry-run で確認する。自前の移行スクリプトは
   これで代替できるかを先に判定する。秘密の export 挙動も実証する。
2. **P1 — 配布リポジトリの修復**: §2 の 8 件を順に直す。特に
   `versions.md`、profile `package.json` の同期、`<home>` プレースホルダの
   展開手順、`check-config.sh` への restore readiness（npm ls / env 名 /
   バージョン整合）、Betterleaks のゲート化を優先する。
   公開リポジトリなので author 匿名化とサニタイズ基準を維持する。
3. **P2 — `~/.agents` 配布フローの確立**: 正本
   （`AGENTS.md` / `skills/` / `agents/` / `harness/` / `mcp.json` / `bin/` /
   `references/` / `.gitignore`）を配布対象に含め、`generated/` は再生成、
   秘密は環境変数・OAuth で再投入する流れを runbook にする。
   検証ゲートは `bin/check.sh`、`skills-ref validate`、
   `agents-sync.rs --check`、`mcp-sync.rs --check`、`--dump-config`。
4. **P3 — 移行 runbook の整備**: 公式 upgrade guide の 3 分離
   （旧環境保持 / 別 `TRIAL_HOME` / テスト workspace）をベースに、
   `--dump-config` の証跡、`settings.yaml` と patch の分離、
   `workspace.json` 和集合マージ、エントリポイント切替後の再確認を
   チェックリスト化する。
5. **P3 — ハーネス別の取り込み規則を 1 枚に集約**: §1.7 の表を
   `~/.agents/references/` に置き、DSH / OpenCode / Claude Code / Codex /
   Cursor の設定変更時に参照する。Windows clone 対応は import 方式を推奨。
6. **P4 — stale パスと版数の修正**: `~/.agents/README.md` の版数、
   `opencode-environment-report` の廃止パス参照を更新する。
   スキルの追加・変更はユーザー承認が必要なため、ここでは提案のみ。

## 5. 追加確認が必要な事項

- `dsh-config-manager` / `dsh-portable` の実機試用（export される項目一覧、
  DSH 0.2.2-rc.5 との互換、plugin install 時の allowBuilds 要否）。
- 公式 CLI に config import/export が追加されていないかの継続監視。
- Node バージョンの基準（`dsh-config-export/dsh/versions.md` は v24.22.2、
  プラグイン評価時に v24.22.3 の記述も見た。実環境で再確認）。
- Windows 評価版での symlink / `core.symlinks` 挙動と chezmoi の適用範囲。
- DSH 0.2.3-alpha.2 へのアップグレード可否（互換性破壊変更の有無）。

## 6. swarm 実行情報

- 対象スキル: `swarm-research` を `swarm-unlimited`（完全無制限プロファイル）で実行。
- モデル: 子は `opencode-go/beam-free`（構造化出力・エージェント向け、
  JSON スキーマ出力に適する）を主軸、一部の広域探索とローカル横断に
  `opencode-go/hy4-flash-free` を併用。双方とも公式価格 0 / 0 USD、
  月間上限なし（2026-11-28 の認証済みスナップショット）。
  `deepseek-v4.1-flash` はレジストリ active だが実行時の
  `list_subagent_models` 一覧にないため不使用。
- 上限: 同時起動 80 / 深度 80（スキル記載の環境能力値）。
  実際の `maxTotalAgents` / `maxDepth` 設定値は未確認。
  トータル起動数に制限なし。実起動は R1=4、R2=4、R3=3、R4=2、R5=2 の
  計 15 体、深度 1（子のネストなし）。上限を最大化する必要はなく、
  観点の独立性と集約コストでこの数を選んだ。
- 停止理由: R1〜R6 完了、成果物確定。子セッションの失敗・途中終了はなし。
- 安全境界: 子は読み取りのみ、子間通信なし、秘密情報をクエリへ含めず、
  変更・外部送信・課金・破壊的操作は行っていない。

## 主要出典

- DSH 公式: [README](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/README.md)、
  [Configuration](https://deepseekdocs.com/en/docs/user-guide/configuration)、
  [Settings](https://deepseekdocs.com/en/docs/user-guide/settings)、
  [Upgrade and migration](https://deepseekdocs.com/en/docs/guides/upgrade-migration)、
  [CLI reference](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/master/apps/cli/reference/README.md)、
  [plugin market](https://deepseek-harness.github.io/deepseek-harness/en/guide/plugin-market)
- コミュニティ: [dsh-config-manager](https://github.com/xiajiajun516/dsh-config-manager)、
  [dsh-portable](https://github.com/wjf1/dsh-portable)
- クロスハーネス: [agents.md](https://agents.md/)、
  [OpenCode instructions](https://opencode.ai/docs/instructions/)、
  [Claude Code memory](https://code.claude.com/docs/en/memory)、
  [Codex AGENTS.md](https://learn.chatgpt.com/docs/agent-configuration/agents-md)、
  [Cursor rules](https://cursor.com/docs/rules)、
  [Agent Skills](https://agentskills.io/specification)
- ローカル: `dsh-config-export/README.md` / `SAFETY.md` / `dsh/versions.md` /
  `tools/check-config.sh` / `tools/export-instructions.sh`、
  `~/.agents/README.md`、`~/.agents/bin/agents-sync.rs` /
  `mcp-sync.rs` / `check.sh`、`~/.agents/references/agent-bridge.md`、
  インストール済み DSH の `docs/` と `src/profile-boot.ts`
