# AGENTS.md / Skills 修正パッチ一式（2026-11-09）

**適用状況（2026-11-09 02:11）**: 権限拡大を含まない4件（codex/agents/main/cross_review）は適用済み。

- 適用確認: `bash validate.sh` → applied=4 / ready=5（review_flow, workspace, doc_create, test_spec, dsh_jarvis_mcp）
- Skillsは `~/.dsh/skills` → `~/.config/opencode/skills` のsymlinkに統一済み（バックアップ: `~/.dsh/skills.bak-20261109-020838`）
- 原本はバックアップ（`*.bak-<ts>`）と `.config/opencode` のgit履歴で復元可能

## 重要: 権限への影響

| パッチ | 内容 | 優先 | 権限影響 |
|---|---|---|---|
| `codex.patch` | 環境事実の矛盾修正（Firefox→Edge）、日付確認をdate優先、端末雑情報削除、出典/完全性/敵対レビューの明確化、フロントマターを成果物限定 | P0/P1 | なし（事実・明確化） |
| `agents.patch` | GUI検証をXwayland/Wayland両対応＋取得不能時フォールバック | P2 | なし |
| `main.patch` | 「完全回答」「出典不明」「敵対レビュー」の明確化、事前調査の閾値、承認カテゴリの明確化、**能力を減らす変更は承認不要**、cross-review起動閾値 | P0/P1/P2 | **自律性に影響**（破壊的権限の拡大なし） |
| `cross_review.patch` | 「確認して」での過剰起動を抑制（コード差分限定・閾値・除外条件） | P0 | 制限（安全方向） |
| `review_flow.patch` | 人間2名承認ゲートをリスク階層へ（個人=自己承認、High/Critical=ユーザー承認、チーム=従来） | P0 | **⚠ 権限拡大**（自己承認・マージ）— 明示承認が必要 |
| `workspace.patch` | 「不明点は1つ質問」→不可逆/仕様分岐のみ1回質問、他は仮定を明記して続行 | P2 | **⚠ 軽度の権限拡大**（仮定で続行）— 承認が必要 |

## 適用方法

```bash
cd <このディレクトリ>
HOME_DIR="$HOME"
ts=$(date +%Y%m%d-%H%M%S)

# バックアップ（必須）
cp -a "$HOME_DIR/.codex/AGENTS.md"                 "$HOME_DIR/.codex/AGENTS.md.bak-$ts"
cp -a "$HOME_DIR/.agents/AGENTS.md"                "$HOME_DIR/.agents/AGENTS.md.bak-$ts"
cp -a "$HOME_DIR/.config/opencode/AGENTS.md"       "$HOME_DIR/.config/opencode/AGENTS.md.bak-$ts" 2>/dev/null || true
cp -a "$HOME_DIR/document/deepseek-harness/default-workspace/AGENTS.md" "$HOME_DIR/document/deepseek-harness/default-workspace/AGENTS.md.bak-$ts"

# 個別適用（-d はホーム）
patch -p1 -d "$HOME_DIR" < codex.patch
patch -p1 -d "$HOME_DIR" < agents.patch
patch -p1 -d "$HOME_DIR" < main.patch
patch -p1 -d "$HOME_DIR" < cross_review.patch
# 権限拡大を含むものは明示承認後のみ:
# patch -p1 -d "$HOME_DIR" < review_flow.patch
# patch -p1 -d "$HOME_DIR" < workspace.patch
```

- `~/.config/opencode` は **git管理**なので、`git -C ~/.config/opencode diff` で確認し、
  `git checkout -- <file>` で戻せます。
- 他ファイルは `.bak-<ts>` から復元してください。

## Skillsの単一ソース化（任意・権限影響なし）

```bash
bash 06-skills-canonicalize.sh          # 乾燥実行（変更なし）
bash 06-skills-canonicalize.sh --apply  # 実行（バックアップ自動作成）
```

- 正本: `~/.config/opencode/skills`（opencode公式パス）
- `~/.dsh/skills` の新しい内容を正本へ同期 → `~/.dsh/skills` をバックアップ後に
  `~/.config/opencode/skills` へのsymlinkへ置換
- 適用後: `ls -l ~/.dsh/skills` と `find ~/.dsh/skills -name SKILL.md | wc -l` を確認
  （DSHのskill探索がsymlinkを辿るかは適用後テストで確認）

## 検証

```bash
bash validate.sh
```

## 追加提案（READY・権限拡大のため未適用）

| パッチ | 内容 | 権限影響 |
|---|---|---|
| `doc_create.patch` | TODOマーカーを外部事実のみに限定、個人リポはセルフレビュー、外部文書のみ承認 | **⚠ 権限拡大** |
| `test_spec.patch` | 高保証変更のみ全項目PASS必須、通常変更は対象テスト+カバレッジで可 | **⚠ 権限拡大** |

## 未パッチ（要検討）

- `.codex` のOKF/フロントマター全面整理（Codex固有のため）

## 追加（2026-11-09 02:22）

### `dsh_jarvis_mcp.patch`（READY・前提: jarvisデプロイ済み / 要承認）

- DSH agentrouterプロファイルに `mcp-jarvis`（`http://127.0.0.1:8082/mcp`, serverName=jarvis）を追加。
- **前提**: `jarvis-mcp-gw` がネイティブハンドラ版に更新済みであること（現行systemdは旧バイナリ）。
- 権限影響: DSHからjarvisの読み取り系ツールを使えるようになる（能力追加のため承認要）。
- 適用後はDSHサービス再起動が必要（このGUIは数秒切断）。

### `07-migrate-opencode-key.sh`（推奨・権限影響なし）

- `opencode.jsonc` の平文apiKeyを `{env:OPENCODE_API_KEY}` へ移行。
- 既定は乾燥実行。`--apply` で 600のenvファイルへ退避＋置換（値は表示しない）。
- 適用後: シェルrcでenvをsource → opencode再起動。**APIキーのローテーション**も推奨。

## 追加（2026-11-09 04:52）: web.fetch有効化の安全策

### `web_fetch_approval.patch`（READY・jarvis設定）

- allowlistの`web.fetch`は既に登録済み（`requires_approval = false`）のため、
  **新バイナリのデプロイで有効化される**。
- 本パッチは `requires_approval = true` に変更し、承認フロー実装までの呼び出しを拒否する。

  ```bash
  # 推奨: デプロイ前に適用
  sudo cp -a ~/ドキュメント/作業用/jarvis/jarvis/infra/config/mcp_allowlist.toml /tmp/mcp_allowlist.toml.bak
  patch -p1 -d "$HOME" < web_fetch_approval.patch
  # その後 /etc/jarvis/mcp_allowlist.toml へ反映（setup/deployの手順に従う）
  ```

- 承認フローが整ったら false に戻すか、宛先ドメイン制限を導入する。
