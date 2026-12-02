# dsh-TUI セットアップ（2026-11-10）

DeepSeek Harness の TUI フロントエンド
[`dsh-TUI`](https://github.com/ccch1mneyyy/dsh-TUI)（npm: `@deepseek-harness-tui/dsh-tui`）を
Kubuntu 2026.04 にインストールし、このマシンの DSH 環境（Web サービスと同じ `DSH_HOME`）で
そのまま使えるように設定した記録。

- 対象ユーザー: <user>
- 作業日: 2026-11-10
- 担当: dsh-tui-installer（Team Lead: lead）
- 詳細レポート / 証跡: `work/dsh-tui/report.md`, `work/dsh-tui/{install.log,verify/,firstrun/,secondrun/}`

---

## 1. 適用したもの（サマリ）

| 項目 | 内容 |
|---|---|
| 本体 | `npm install -g @deepseek-harness-tui/dsh-tui@0.19.0`（99 packages / 37s / exit 0） |
| コマンド | `~/.npm-global/bin/dsh-tui`, `~/.npm-global/bin/dst`（npm が作成） |
| ランチャー | `~/.local/bin/dsh-tui`（新規・700）＋ `~/.local/bin/dst`（symlink） |
| DSH プロファイル | `~/.dsh-agentrouter/profiles/dsh-tui/`（初回起動で自動生成、91MB） |
| TUI 設定 | `~/.dsh-tui/settings.json`（既定のまま）, `lang.json`（en）, `onboarding.json`（完了） |
| DSH 本体 | **未変更**（`@deepseek-ai/dsh@0.2.2-rc.1` のまま。Web サービス 2 本も active 継続） |

## 2. ランチャー（ラッパー）の理由

`dsh-TUI` は DSH プロファイルとして動作し、モデルの API キーを
「環境変数」または「DSH credential store」から解決する。本機では Web サービスが
`~/.config/opencode/dsh.env`（600）を EnvironmentFile として使っているため、
TUI にも同じキーを渡す必要がある。

そのため `~/.local/bin/dsh-tui`（`~/.local/bin` は `~/.npm-global/bin` より PATH 前方）で:

1. `~/.config/opencode/dsh.env` を `source`（DEEPSEEK_API_KEY / OPENCODE_GO_API_KEY 等）
2. `DSH_HOME=~/.dsh-agentrouter` を既定で設定（Web サービスとセッション/認証を共有）
3. 実体 `/home/<user>/.npm-global/bin/dsh-tui` を `exec`

ラッパー自体には秘密情報を書いていない。`dst` も同じ動作。
（`dsh-env` を変えたい場合は `DSH_ENV_FILE=/path/to/env dsh-tui` で上書き可。）

## 3. 設定

- **UI 言語**: 0.19.0 は `zh` / `en` のみ。既定は zh のため `~/.dsh-tui/lang.json` に
  `{"lang":"en"}` を保存し英語表示に固定（日本語 UI は未実装。`/lang` で切替可能）。
- **初回ガイド**: `~/.dsh-tui/onboarding.json` に `{"completed": true, "version": 1}` を保存し、
  起動のたびに出ないようにした。再実行は `/setup`。
- **その他**: テーマ・通知・モデル等は既定のまま（変更していない）。
  設定は `~/.dsh-tui/settings.json`（`values: {}`）に保存される。
- **DSH_HOME**: `~/.dsh-agentrouter`（Web サービスと共通）。
  既存の Web セッションもセッション一覧に出る（共有）。別ホームにしたい場合は
  `DSH_HOME=~/.dsh dsh-tui` のように上書き。

## 4. 検証結果（実測）

- `dsh-tui version` → launcher 0.19.0 / profile 0.19.0
- `dsh-tui help` / `safe` / `doctor` → exit 0
- PTY（120x42）起動: whale スプラッシュ → チャット画面。**クラッシュなし**
- 初回ガイド（env 読み込み前）: `✗ No DEEPSEEK_API_KEY yet` を確認
- env 読み込み後: `✓ DEEPSEEK_API_KEY detected` → `✓ Connected` /
  `2 models available` / `Balance CNY 3.21` を確認
- プロンプト実行（`Reply with exactly: TUI_OK`）: モデルが思考ストリームを表示し、
  ツール実行まで動作（≈¥0.01 の課金を確認）。英語 UI への切替後に
  `Sessions & workspaces` / `Say something` 等の英語表示と中国語 UI の消滅を確認
- Web サービス影響なし（`dsh-web.service` / `dsh-web-agentrouter.service` active 継続）

## 5. 使い方

```bash
dsh-tui            # ラッパー経由（推奨）。DST は dst
dsh-tui version    # バージョン確認
dsh-tui safe       # 読み取り専用の診断
```

- 終了: `/exit`（または Ctrl+C 系）。終了時に再開コマンド
  `DSH_TUI_RESUME_SESSION=<id> dsh --profile dsh-tui` が表示される。
- 主な操作は TUI 内の `/help` 参照。`/setup`（初回ガイド再実行）、`/provider`（APIキー）、
  `/model`、`/settings`、`Ctrl+B`（サイドパネル）など。
- 初回だけ `/setup` を実行して言語・テーマ・既定モデル・ワークスペースを決めるとよい。

## 6. 注意

- **`dsh-tui update` は実行しない**こと（DSH エンジン本体も更新され、Web サービスに影響する）。
- 日本語 UI は現バージョンに無い（`zh`/`en` のみ）。
- ラッパーを介さず `~/.npm-global/bin/dsh-tui` を直接実行すると env が無く、
  認証エラーや別 DSH_HOME（`~/.dsh`）になる点に注意。
- `~/.dsh`（従来の CLI ホーム）は変更していない。

## 7. ロールバック

```bash
npm uninstall -g @deepseek-harness-tui/dsh-tui
rm -f ~/.local/bin/dsh-tui ~/.local/bin/dst
rm -rf ~/.dsh-agentrouter/profiles/dsh-tui ~/.dsh-tui
```

（`~/.dsh-agentrouter/profiles/dsh-tui` は TUI 専用プロファイル。削除しても
Web 用の `web` / `agentrouter` プロファイルやセッションには影響しない。）
