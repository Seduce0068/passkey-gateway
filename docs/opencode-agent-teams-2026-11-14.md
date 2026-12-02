# opencode の Agent Teams（ensemble）

DSH の Agent Teams に相当する機能を opencode で使うための手順。
2026-11-11 の隔離ラボ検証（`work/ensemble-trial/`）と 2026-11-14 の再確認に基づく。

## 結論

| 項目 | 状態 |
|---|---|
| 配布 | `@hueyexe/opencode-ensemble@0.20.0`（npm、取得可能を確認） |
| ライフサイクル | team_create → spawn → status → shutdown → cleanup は**実機で完走** |
| teammate メッセージ収集 | **未達**（小型ローカルモデルが報告前に shutdown したため） |
| worktree 分離・merge | **未検証** |
| 必須の追加作業 | **互換プラグイン**（Code Mode 問題の回避） |
| 前提 | opencode v2（`plugins` 配列）、Node >= 22.6、高品質モデル |

## なぜ互換プラグインが必要か

opencode v2 はプラグイン tool を**既定で Code Mode に登録**する（`Tool.Options.codemode`
既定 true）。ensemble 0.20.0 は `options` を指定していないため、`team_*` 14 ツールが
ネイティブの tool 一覧に出ず、`execute` 経由でしか見えない。小型モデルは `read` 等へ
誤誘導される。

正本の互換プラグイン `~/.agents/harness/opencode/plugins/ensemble-native.ts` が、
ensemble の**後に**読み込まれて `team_*` の `options.codemode` を `false` に更新する。
本体改造・上流 PR は不要。

## 導入手順

### 1. 配置

```bash
mkdir -p ~/.config/opencode/plugins
cp ~/.agents/harness/opencode/plugins/ensemble-native.ts \
   ~/.config/opencode/plugins/ensemble-native.ts
```

### 2. opencode.jsonc へ追記

`plugins` 配列で **ensemble → 互換プラグインの順**に指定する。順序を逆にすると
`team_*` が Code Mode に戻る。

```jsonc
{
  "plugins": [
    "@hueyexe/opencode-ensemble@0.20.0",
    "~/.config/opencode/plugins/ensemble-native.ts"
  ]
}
```

注入する場合は `~/.agents/bin/` の手順に従う（`opencode.jsonc` は秘密情報を含むため
非追跡。手動追記でよい）。

### 3. worktree を使う場合の権限

ensemble は teammate ごとに git worktree を切る。worktree はリポジトリ外に作られるため、
`permissions` で `external_directory` を許可する（v2 は `permissions` 配列）。

```jsonc
{
  "permissions": [
    { "action": "external_directory", "resource": "*", "effect": "allow" }
  ]
}
```

worktree を使わない場合は不要（`team_spawn` で `worktree=false`）。

### 4. 動作確認

```bash
opencode debug config | grep -A5 '"plugins"'   # 2 件登録されているか
```

セッション内で `team_create` を実行し、`team_*` がネイティブ tool として見えることを
確認する。`execute` の中にしか無い場合は順序が逆。

## 14 のツール

| 分類 | ツール |
|---|---|
| ライフサイクル | `team_create` / `team_spawn` / `team_shutdown` / `team_status` / `team_view` / `team_merge` / `team_cleanup` |
| 通信 | `team_message` / `team_broadcast` / `team_results` |
| タスクボード | `team_tasks_list` / `team_tasks_add` / `team_tasks_complete` / `team_claim` |

## DSH の Agent Teams との違い

| 観点 | DSH | ensemble |
|---|---|---|
| ワークスペース | **共有**（同一ディレクトリ） | teammate ごとに git worktree → merge |
| 待機 | `wait_agent` | メッセージ駆動＋watchdog |
| タスクボード | 共有（list/get/claim/complete） | 同等（tasks_list/add/complete/claim） |
| UI | 標準 | dashboard（既定 :4747）、TUI widget |
| 追加設定 | 不要 | 互換プラグイン＋worktree 権限 |

## 既知の限界

- **実プロジェクトでの検証が不足**。ラボではローカル小型モデルの能力不足で
  teammate の報告収集に至らなかった。高品質モデルでの再検証が必要。
- 互換プラグインはプラグイン読み込み順に依存する。順序変更で Code Mode に戻る。
- モデル利用ポリシー: opencode Zen の無料モデルは opencode 以外のハーネス/CLI 自動化で
  使わない。opencode-go / NVIDIA 無料 / ローカル Ollama / 有料モデルを使う。
- ラボの証跡: `work/ensemble-trial/evidence/`（tool 一覧 26 件中 team_* 14 件を確認）、
  再現手順は `work/ensemble-trial/README.md`。

## 未導入の理由（現状）

グローバル設定には未導入のまま。理由は次のとおり。

1. 現在の主力は DSH の Agent Teams（本セッションで使用中）で、並行して導入すると
   タスクボードとセッションが二重化する。
2. teammate メッセージ収集と worktree merge が未検証で、実運用の信頼性が未確定。
3. 導入は `opencode.jsonc` への 2 行追記とファイル 1 つの配置で完結するため、
   必要になった時点で即座に有効化できる。

必要になったら上記「導入手順」を実行する。
