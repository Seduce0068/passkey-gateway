# 設定バックアップと復元（パスキーゲート）

## 作成物

- `backup/passkey-config-<日時>.tar.gz`（0600・SHA256付き）
- 含むもの: ゲート/登録/入口の compose・Caddyfile、起動スクリプト、systemd unit、UFW/待受/コンテナのスナップショット。**`*.env*` は除外**（秘密は別経路で保管）
- 含むもの（自動バックアップ）: DSH の設定・**会話履歴**（`~/.dsh`, agentrouter の sessions/storages/profiles）
- 含まないもの: `*.env*`（`ENCRYPTION_KEY`・client secret 等）、`.dsh-agentrouter/speech-to-text`
- **含むもの（要注意）**: `trial/caddy/dsh-token.txt`（起動トークン）。アーカイブ自体を秘密として扱う

## 注意

- **秘密を含む**ため共有・チャット貼付・Git管理は禁止。0600 を維持する。
- DB は別途バックアップする（下記）。

## DBバックアップ（Pocket ID）

```bash
docker stop dsh-passkey-register-pocket-id
cp -a <root>/register/data/pocket-id.db <root>/register/data/pocket-id.db.bak-$(date +%Y%m%d-%H%M%S)
docker start dsh-passkey-register-pocket-id
```

※ 稼働中にコピーしない（WAL と不整合になる）。停止中に `-db` / `-wal` / `-shm` をそろえて退避するのが安全。

## 復元（新しい環境/設定破損時）

1. アーカイブを展開し、`config/` を元のパスへ戻す
2. `register/data/` に DB バックアップを戻す（**同じ ENCRYPTION_KEY** が必須）
3. スタック再起動（**system unit**。user unit は存在しない）
   `sudo systemctl daemon-reload && sudo systemctl restart dsh-passkey-stack`
4. 公開経路の復元: `cloudflared/` を元のパスへ戻して有効化する
   `cp cloudflared/cloudflared*.service cloudflared/cloudflared-config-watch.path ~/.config/systemd/user/`
   `systemctl --user daemon-reload && systemctl --user enable --now cloudflared cloudflared-config-watch.path`
   `cloudflared/config.yml` は token のみ。ingress は `cloudflared/ingress.json` と
   ダッシュボードの Public Hostname（app→14445 / id→14443 / code→14446）で復元する
5. 疎通の期待値（2026-12-02 実測）: `id` が 200、`app` と `code` が 302（`/oauth2/sign_in` へ）、
   `curl -s http://127.0.0.1:20242/ready` が `readyConnections >= 1`
6. **`ENCRYPTION_KEY` を別媒体から取得済みか必ず確認**（アーカイブには含まれない）。無いと DB を開けない
   - 事前準備: `scripts/export-encryption-key.sh` でパスフレーズ暗号化した鍵を作り、別媒体へ移す
   - 復号: `age --decrypt ~/ENCRYPTION_KEY.age`（パスフレーズ入力）

## 未対応（要判断）

- 外付け記憶域は `/dev/sda1`（LABEL `TS-BACKUP`, ext4 447G）が `/mnt/timeshift` にマウント済み。
  Timeshift のスナップショットは 3 世代（2026-11-08 / 11-22 / 11-29）存在する。
  未実施なのは**このマシン以外への複製**（同一ディスク障害には無防備）。
  マウントと書き込みに伴うリスク・対象範囲を決めてから行う。
- Timeshift は `Device: Not Selected`（0件）。NTFS は rsync モードの保存先に適さないため、
  別途 ext4 領域かデータバックアップ方式の選択が必要。

## Home Assistant 設定（2026-12-03 追加）

`scripts/backup-offsite.sh` が、稼働中の `homeassistant` コンテナ内で
`/config` を tar し（`home-assistant.log*` を除外）、`docker cp` で
`homeassistant-config.tar.gz` としてステージへ取り出します。
`.storage`（認証・デバイス登録・統合設定）を含みます。

復元は HA を停止してから:

```bash
docker stop homeassistant
sudo tar -xzf homeassistant-config.tar.gz -C /home/<user>/homeassistant
docker start homeassistant
```

（`.storage` は root 所有のため展開は root で行う。展開前に現行 `/config` を退避すること。）

## 自動バックアップ（2026-11-08 追加）

- スクリプト: `scripts/backup-offsite.sh`
- タイマー: `dsh-backup-offsite.timer`（**毎日 04:00**、Persistent=true、遅延10分、Timeout 900s）
- 保存先: 外付け ext4（TS-BACKUP, /mnt/timeshift）の `dsh-passkey-backup/auto-<日時>/`（**毎日04:00・最大14世代**）
- 内容: 設定（秘密含む）、DSHホームの設定と会話履歴、Pocket ID の整合DB、状態記録
- 除外: `.dsh-agentrouter/speech-to-text`（231M・再生成可能なモデル）、`node_modules`
- ディスク未接続時は**安全にスキップ**（exit 0、ログに SKIP）
- 書き込み後にハッシュ検証、失敗時はログに FAIL を残す

### 復元ドリル（2026-11-08 実施）

- ディスクを読み取り専用でマウントし、最新 `auto-*` の `sha256sum -c` → **全OK**
- `config.tar.gz` 内にゲート設定・systemd unit・DSHセッションを確認
- バックアップ内 `pocket-id.db` の `integrity_check` → **ok**、ユーザー1・パスキー2

## 復元の実地ドリル（2026-11-08 16:14 実施）

外付けディスクの最新 `auto-*` から実際に復元を試行した（本番には一切触れていない）。

1. 設定アーカイブを展開 → `trial` / `register` / `login-entry` の compose を `docker compose config` で検証 → **すべて OK**
2. 復元DBの `integrity_check` → **ok**（users=1, passkeys=2）
3. 復元した DB と env で **Pocket ID を別ポート(14119)で実起動**
   - **2秒で起動**、discovery 200、issuer 正常、`/setup` 200
   - OIDCクライアント1件・ユーザー1（メール確認済み）・パスキー2件を確認
4. ドリル用コンテナを停止・削除、作業ディレクトリ削除、待受ポート残存なし

→ **設定と本人確認データは、バックアップから実際に起動できることを確認済み。**
（本番ゲートの差し替えまでは行っていない。必要なら停止時間を取って実施する。）

## sudoers方針の同梱（2026-11-08 17:16）

- `root-helper collect-sudoers` で `/etc/sudoers.d/50-dsh-root-helper` と `99-<user>-nopasswd` を
  **ユーザー所有0600**で退避し、`config.tar.gz` 内の `sudoers.d/` に同梱する。
- 復元時は `sudo install -o root -g root -m 0440 sudoers.d/... /etc/sudoers.d/` で配置し、
  `visudo -c` で検証する。
- 検証: 最新および既存の `auto-*` 全5世代で `tar -tzf` の整合性OK、sudoers同梱を確認。

## システムunit・更新ラッパーの同梱（2026-11-08 18:43）

- 追加で同梱: `etc/systemd/system/dsh-passkey-stack.service`、
  `system-all-update-boot.service.d/override.conf`、`usr/local/sbin/system-all-update-wait.sh`。
- `usr/local/sbin/dsh-root-helper`（root:root 0700）は一般ユーザーのtarでは読めないため含まれない。
  復元時は同梱の `scripts/root-helper.sh` を root で install する。
- 検証: 最新アーカイブの `tar -tzf` 整合性OK、上記パスと sudoers 3点を確認。

## 個人リポジトリの同梱（2026-11-08 19:16）

- `repos.tar.gz` を追加。**作業ツリー＋.git**（未コミット・未pushを含む）を保存し、ビルド生成物は除外。
- 対象（11）: `~/jarvis`, `~/.config/opencode`, `~/ドキュメント/作業用/-`,
  `.../Policy_discussion_casualconversation`, `.../rustscript/system_all_update`,
  `.../ZenzaWatch`, `.../userscript/userscript`, `.../UserScripts`, `~/knowledge`,
  `~/.openclaw/workspace`, `~/.codex/memories`
- 世代あたり約**6.3GB**（config 6.31GB + repos 147MB + DB 5.7MB）、生成時間 約5分。
  保持14世代で約88GB。
- 大容量リポジトリ（jarvis/jarvis 19.9G、openIllustration 34G、openrustbooks 32.8G、システム診断 1.9G）は
  GitHub へpush済みのため**同梱せず**（必要なら個別に追加可能）。

## 深部検証の自動化（2026-11-09）

- `scripts/verify-backup.sh`: SHA256SUMS全件・tar破損・Pocket ID DBのintegrity_check/件数を検証。
- `dsh-backup-verify.timer`: 毎週月曜05:00（04:00のバックアップ直後）。
- 健康点検（毎日08:00）にも `backup verify` として統合済み。
- 手動実行: `passkey-gateway/scripts/verify-backup.sh`（ログ: `docs/backup-verify.log`）。

## 保持世代の注意（2026-11-09 追記）

- 自動世代は**14世代固定**（`root-helper.sh` の KEEP）。手動実行を繰り返すと古い世代が押し出される。
- 通常は日次04:00の自動実行に任せ、手動実行は控える。
- 保持数拡張は `root-helper.sh` の `KEEP` を変更しrootで再配置（現状14）。

## 復元ドリル結果（2026-11-09 02:45）

- config.tar.gz: **333ファイル**（ゲート設定・unit・DSHホーム）。`~/.config/opencode`は含まない。
- repos.tar.gz: **6149ファイル**、AGENTS.md=1 / SKILL.md=10 / opencode.jsonc混入=0。
- 検証の自動化: `verify-backup.sh` が「repos内容（AGENTS/SKILL/秘密除外）」も確認する。
- YAMLの`!!js`タグ（cordis.patch.yml）は仕様上のカスタムタグでパース不可（破損ではない）。

## 注意（2026-12-02 実測）

- `*.env*` は除外されるため、`config.tar.gz` に **env は含まれない**。
  復元時に `ENCRYPTION_KEY` 等が必要なら別経路で保管した値を使う。
- 稼働中 DB の整合コピーは `pocket-id.db`（`.backup` API 産物）のみを使う。

## RTO / RPO と起動順（2026-12-02 実測）

| 項目 | 値 |
| --- | --- |
| RPO | 日次バックアップ（04:00）＝最大 24 時間 |
| RTO（再起動） | 約 25〜90 秒（boot → stack 25s、DSH 起動ログ 35s、モデル一覧 90s） |
| RTO（復元） | **未測**（鍵の取得・ingress 再設定・イメージ取得の手作業を含む） |

起動順の注意:

- `oauth2-proxy` は起動時に `https://id.serpent.pp.ua` の discovery を取得するため、
  **cloudflared → 入口 Caddy → Pocket ID の順に立ち上がっている必要**がある。
- cloudflared は user unit、ゲートは system unit で起動順の定義がない。ブート直後に
  ゲートのログインが一時的に失敗する場合は、cloudflared の起動を待ってから再試行する。
- イメージは `pull_policy: never` のため、`docker prune` 後は復旧できない。
  `docker save` で退避しておくこと。
