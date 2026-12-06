---
type: Runbook
title: DSH ホーム統合の準備（agentrouter → ~/.dsh）
description: 8445 の agentrouter プロファイル廃止と DSH_HOME 統合の現状調査と移行計画。
tags:
  - dsh
  - migration
  - agentrouter
  - passkey-gateway
generated:
  by: lead/dsh
  at: '2026-11-25T19:19:19+09:00'
status: draft
---

## 目的

`https://<host>:8445/` が使う `~/.dsh-agentrouter`
（`agentrouter` プロファイル）を廃止し、`~/.dsh` に統合する。
AgentRouter のモデルは OpenCode Console 導入時に実質置換されており、
専用プロファイルを維持する理由が失われた。

## 現状（2026-11-25 実測）

### 2 ホームの比較

| 項目 | `~/.dsh` | `~/.dsh-agentrouter` |
| --- | --- | --- |
| 合計 | 5.8 MB | 3.1 GB |
| sessions | 396 KB / 18 | 2.6 GB / 17,366 |
| storages | 88 KB / 10 | 131 MB / 8,730 |
| profiles | 704 KB | 93 MB |
| credentials | あり | あり（固有キー） |
| env | あり | あり |
| anonymous-id | `fd40be20-...` | `aaadeea4-...` |
| cordis.patch | 582 行 | 555 行 |

- agentrouter 側の sessions は zstd 8,683 + lock 8,683。
- agentrouter 固有: attachments / backups / mobile-maxxing / speech-to-text。
- `~/.dsh` 固有: plugins（4 MB）。

### サービス構成

| サービス | ポート | DSH_HOME | プロファイル |
| --- | --- | --- | --- |
| `dsh-web` | 3080 | `~/.dsh` | `web` |
| `dsh-web-agentrouter` | 3081 | `~/.dsh-agentrouter` | `agentrouter` |

- 8445 は oauth2-proxy-agent（14181）→ `dsh-web-agentrouter`（3081）。
- 旧 `/agent` は 308 で 8445 へリダイレクト。
- 認証は Pocket ID / OAuth2 Proxy / Caddy。
- `dsh-passkey-watchdog.timer`（2 分毎）が `:3081` の停止を検知すると、
  `dsh-web-agentrouter` を自動再起動する（watchdog.sh の :3081 監視）。

### agentrouter が未使用の根拠

起動ログ（2026-11-25 19:10）:

```text
llm-agentrouter: the profile patch layer replaced llm-pi-ai.providers,
dropping the agentrouter route; re-declared it
```

- Console が `llm-pi-ai.providers` をワークスペースモデルで置換。
- `agentrouter` route は再宣言されただけ。
- 既定モデルは `opencode-go / hy4-flash-free`。
- 実効モデルは Console の `opencode / claude-sonnet-5-5`。

## 移行方針

`dsh-web-agentrouter.service` を変更する。

| 項目 | 変更前 | 変更後 |
| --- | --- | --- |
| DSH_HOME | `~/.dsh-agentrouter` | `~/.dsh` |
| ExecStart | `--profile agentrouter` | `dsh web`（完全形は下記） |

8445 のパスキーゲート、ポート、public URL は維持する。
ExecStart の変更後形は、ポート・trusted-host・public-url を落とさず
次の完全形を使う（unit の実測値を維持）:

```text
ExecStart=/home/<user>/.npm-global/bin/dsh web --no-open --port 3081 \
  --trusted-host 192.168.128.111 \
  --trusted-host onoderakeita-systemproductname.tailb706b0.ts.net \
  --public-url https://onoderakeita-systemproductname.tailb706b0.ts.net:8445/
```

## 移行対象データ

### 必須

1. sessions（2.6 GB）: 移行元 → `~/.dsh/sessions`。
   同名ディレクトリがあるため `rsync` には `--ignore-existing` を付与し、
   既存ファイルを上書きしない。退避は後述の SNAP を参照する。
2. storages（131 MB）: 移行元 → `~/.dsh/storages`。
   `storages/workspace.json` が衝突する（実測 1,112 bytes vs 13,293 bytes）。
   移行直前に `stat -c %s` で再計測し、保持する版を明示決定する。
3. attachments: 移行元 → `~/.dsh/attachments`。
4. credentials / env:
   - `.anonymous-user-id` はセッション所有権ではなく、
     telemetry / feedback の相関に使われる（公式 README 明記）。
     所有権という前提を外し、テレメトリを継続する観点で ID を選ぶ。
   - `.credentials.yaml` は固有キーがあるためマージ（上書き禁止）。
   - `.env` は両方同じ内容だが念のためマージ。
5. cordis.patch.yml:
   - `~/.dsh` 側は Console + Context7 + exa + tavily を含む。
   - `mcp-jarvis` は agentrouter プロファイルにしか無い。
     `~/.dsh` 側へ追加してから切替えるか、廃止の明示決定をする。
   - agentrouter 固有プラグインの移行/廃止を判断する。
6. dsh-mobile-maxxing（push.json 等）:
   - agentrouter 固有の `dsh-mobile-maxxing` を `~/.dsh` へ移行する。
   - ntfy のフラグと `clickUrl` の差分を比較・反映する。
   - 通知は PWA の実機でも確認する（チェックリストを参照）。

### 廃止候補

- `~/.dsh-agentrouter/profiles/agentrouter`
- `~/.dsh-agentrouter/profiles/{acp,dsh-tui,headless,web}`
- `~/.dsh-agentrouter/speech-to-text`（231 MB・再生成可能）
- `dsh-llm-agentrouter` 依存

## リスクと対策

| リスク | 対策 |
| --- | --- |
| telemetry 相関の断絶 | 継続したい ID を選択 |
| credentials の上書き | 退避後マージし `betterleaks` で走査 |
| 2.6 GB コピー失敗 | SNAP 退避 + `rsync --ignore-existing` + checksum 検証 |
| `workspace.json` の衝突 | 移行直前に再計測し保持版を決定 |
| 8445 の PWA 切断 | 既知。再ログインで復旧 |
| ゲート設定 | unit の public URL と upstream を維持 |
| 通知プラグイン停止 | bundle と設定を移行し実機確認 |
| watchdog による :3081 再起動 | 作業前に timer 停止、完了後に再開 |
| 秘密の平文バックアップ | 除外または暗号化し `chmod 700` とハッシュ |

## 移行前バックアップ（未実行）

作業前に watchdog の timer を停止し、`:3081` の自動再起動を止める。
バックアップは `~/.dsh-agentrouter` と `~/.dsh` の両ホームを対象にする。
パスは別セッションから参照するためファイルへ永続化する。
秘密（`.credentials.yaml` / `.env`）は平文で含めず、除外または暗号化する。

```bash
date -u '+%Y-%m-%dT%H:%M:%SZ'
systemctl --user stop dsh-passkey-watchdog.timer
systemctl --user stop dsh-web-agentrouter
BACKUP_ROOT="$HOME/document/deepseek-harness/default-workspace"
BACKUP_ROOT="$BACKUP_ROOT/passkey-gateway/backup"
STAMP="$(date +%Y%m%d-%H%M%S)"
SNAP="$BACKUP_ROOT/dsh-home-consolidation-$STAMP"
mkdir -p "$SNAP"
printf '%s\n' "$SNAP" >"$HOME/.dsh-migration-backup-path"
for h in .dsh-agentrouter .dsh; do
  rsync -a --info=progress2 \
    --exclude='*.env*' --exclude='*credentials*' \
    --exclude='*.key' --exclude='*.pem' --exclude='certs' \
    "$HOME/$h/" "$SNAP/$h/"
done
cp -p "$HOME/.config/systemd/user/dsh-web-agentrouter.service" "$SNAP/"
# 秘密を退避する場合は暗号化し、平文はバックアップへ置かない。
chmod 700 "$SNAP"
( cd "$SNAP" && find . -type f -print0 | sort -z | xargs -0 sha256sum \
    >SHA256SUMS )
diff -rq --exclude='*.env*' --exclude='*credentials*' \
  --exclude='*.key' --exclude='*.pem' --exclude='certs' \
  "$HOME/.dsh-agentrouter" "$SNAP/.dsh-agentrouter" | head -20
diff -rq "$HOME/.dsh" "$SNAP/.dsh" | head -20
du -sh "$SNAP"
```

注: 秘密ファイルを暗号化して含める場合は `gpg -c` 等で暗号化し、
復号鍵はバックアップ先に置かない。

## 移行手順（ドラフト・未実行）

```bash
rsync -a --ignore-existing \
  "$HOME/.dsh-agentrouter/sessions/" "$HOME/.dsh/sessions/"
rsync -a --ignore-existing \
  "$HOME/.dsh-agentrouter/storages/" "$HOME/.dsh/storages/"
rsync -a --ignore-existing \
  "$HOME/.dsh-agentrouter/attachments/" "$HOME/.dsh/attachments/"
rsync -a --ignore-existing \
  "$HOME/.dsh-agentrouter/dsh-mobile-maxxing/" \
  "$HOME/.dsh/dsh-mobile-maxxing/"
# credentials は手作業でマージ（差分確認必須）
# anonymous-user-id はテレメトリ継続の観点で選択
# workspace.json は再計測結果に従い保持版を決定（--ignore-existing）
# ntfy フラグ / clickUrl の差分を反映
# mcp-jarvis を ~/.dsh 側へ追加するか廃止を明示決定
# unit の DSH_HOME と ExecStart（完全形）を変更
systemctl --user daemon-reload
systemctl --user start dsh-web-agentrouter
curl -sS -o /dev/null -w '%{http_code}\n' http://localhost:3081/
systemctl --user start dsh-passkey-watchdog.timer
```

移行完了後、`~/.dsh/*` の変更を `dsh-config-export` へ同期し、
差分確認 → コミット → push まで行う（AGENTS.md の自動コミット規約）:

```bash
SRC="$HOME/.dsh"
DST="$HOME/document/deepseek-harness/default-workspace/dsh-config-export"
cp -p "$SRC/cordis.patch.yml" "$DST/dsh/dsh/cordis.patch.yml"
# 必要な設定ファイルも dsh/dsh/ へ同期する。
git -C "$DST" add dsh/dsh/
git -C "$DST" diff --cached
git -C "$DST" commit -m 'dsh: ホーム統合の設定を同期'
git -C "$DST" push
```

## ロールバック（未実行）

順序は「サービス停止 → home 復元 → unit 復元 → daemon-reload → 起動」。
永続化したパスを読み、両ホームを復元する。

```bash
systemctl --user stop dsh-web-agentrouter

SNAP="$(cat "$HOME/.dsh-migration-backup-path")"
rsync -a "$SNAP/.dsh-agentrouter/" "$HOME/.dsh-agentrouter/"
rsync -a "$SNAP/.dsh/" "$HOME/.dsh/"
cp -p "$SNAP/dsh-web-agentrouter.service" \
  "$HOME/.config/systemd/user/dsh-web-agentrouter.service"
systemctl --user daemon-reload
systemctl --user start dsh-web-agentrouter
curl -sS -o /dev/null -w '%{http_code}\n' http://localhost:3081/
systemctl --user start dsh-passkey-watchdog.timer
```

ロールバック後も `dsh-config-export` へ同期し、差分確認 → コミット →
push まで行う。復号した秘密はリポジトリへ入れない。

```bash
SRC="$HOME/.dsh"
DST="$HOME/document/deepseek-harness/default-workspace/dsh-config-export"
cp -p "$SRC/cordis.patch.yml" "$DST/dsh/dsh/cordis.patch.yml"
git -C "$DST" add dsh/dsh/
git -C "$DST" diff --cached
git -C "$DST" commit -m 'dsh: ホーム統合のロールバックを同期'
git -C "$DST" push
```

## 未解決の判断事項

1. anonymous-user-id の選択先（8445 側か 3080 側か）。
   テレメトリ継続の観点で判断する（所有権は理由にしない）。
2. 固有プラグインの移行/廃止
   （ntfy / mobile-maxxing / resilient-retry / 自作 3 件）。
3. `acp` / `dsh-tui` プロファイルの使用状況。
4. `mcp-jarvis` を `~/.dsh` へ追加するか廃止するか。
5. `workspace.json` の保持版（移行直前の再計測で決定）。
6. 実行タイミング。このセッションは 8445 上で動作するため、
   3080 側の別セッションから実行する必要がある。

## 検証チェックリスト

- [ ] バックアップの `diff -rq` が差分なし（終了コード 0 を確認）
- [ ] `SHA256SUMS` が `sha256sum -c` で検証できる
- [ ] バックアップに `.credentials.yaml` / `.env` の平文が無い
- [ ] credentials マージ結果を `betterleaks dir` で走査
- [ ] `dsh --profile web --dump-config` が exit 0（YAML パース成功）
- [ ] 3080 / 3081 とも 401（ローカル）
- [ ] 8445 が 302（パスキーゲート）
- [ ] スマホから会話履歴が見える
- [ ] Console モデルが選択できる
- [ ] exa / tavily / context7 が新規セッションで使える
- [ ] `mcp-jarvis` が `~/.dsh` 側で使える（または廃止が明示済み）
- [ ] dsh-mobile-maxxing の push.json / ntfy フラグ / clickUrl が移行済み
- [ ] PWA の通知がスマホ実機で届き、`clickUrl` が正しく開く
- [ ] watchdog timer が再開し `:3081` が監視されている
- [ ] `dsh-config-export` への同期とコミット・push が完了

## 関連資料

- [FINAL-SUMMARY.md](FINAL-SUMMARY.md)
- [legacy-urls.md](legacy-urls.md)
- [502 インシデント](incident-502-agentrouter-2026-11-22.md)
- [2 ホーム構成の経緯](agent-config-consolidation-2026-11-12.md)
