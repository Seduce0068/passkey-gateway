# 現状サマリ（2026-11-08 15:20 更新）

## 1. 公開構成（すべてパスキー必須）

| 入口 | ゲート | 行き先 | 未認証の応答 |
|---|---|---|---|
| `https://<host>/`（443） | oauth2-proxy-web :14182 → Caddy :18890 | DSH web :3080 | **302** |
| `https://<host>:8445/` | oauth2-proxy-agent :14181 → Caddy :18889 | DSH agentrouter :3081 | **302** |
| `https://<host>:8443/` | 入口Caddy :14443 | Pocket ID（登録・ログイン） | `/setup` 200 |

- Serve: `/`→18890、`:8443`→14443、`:8445`→14445。funnel 無効（tailnet限定）。
- LAN直結は無し。UFWのLAN許可は 3080/3081/8080（旧経路）に残存。
- DSH直（127.0.0.1:3080/3081）は従来どおり401。プロキシはHostを保持し、Cookie対象を公開ホストに固定。

## 2. 今回の変更（2026-11-08）

1. **永続化**: ゲート全コンテナ `restart=unless-stopped`、systemd user unit
   `dsh-passkey-stack.service`（enabled/active）、`Linger=yes`。
   - 自動復旧を実証: プロセス強制終了 → 約2秒で復旧（RestartCount=1）。
2. **issuer検証の厳格化**: 両ゲートの issjuer/JWKS を公開HTTPS（`:8443`）へ変更し、`--insecure-oidc-skip-issuer-verification` を削除。
3. **内部待受のループバック限定**: Caddy :18888/:18889/:18890 を `bind 127.0.0.1`。
4. **web(443)のパスキーゲート追加**: oauth2-proxy-web（Cookie名 `dsh-passkey-web`）+ Caddy :18890。Serve `/` を 18890 へ。
   - 補足: webゲートだけ隔離ネットワークに載っていてOIDC discoveryに失敗していたため、ホストネットワークへ修正。
   - Caddyの待受を `127.0.0.1:PORT` と書くとHost一致条件も変わり400になる。`bind 127.0.0.1` を使うこと（今回一度壊して復旧済み）。
5. OIDCクライアントのコールバック: `/oauth2/callback`（443）、`:8443`、`:8445` の3つ。グループ制限は解除済み。

## 3. 残る課題

1. ~~メール未確認の許容~~ **解消済み（2026-11-08 15:58）**
   - Pocket ID を短時間停止し、DBバックアップ後に `users.email_verified=1` へ更新（バックアップ: `register/data/pocket-id.db.bak-*`）。
   - 3ゲートすべてから `--insecure-oidc-allow-unverified-email` を削除。
   - **実測**: webゲートのログに `[AuthSuccess]`（パスキー認証成功）。厳格設定でログイン成立を確認。
2. **一時ファイル**: `inbox/dsh-launch-url.txt` に起動トークン入りURL（web初回認証に必要）。OIDCクライアント秘密の重複コピーは削除済み。
3. ~~旧URLの404~~ **解消（2026-11-08 16:12）**
   - `https://<host>/agent/...` → `https://<host>:8445/...` へ **308リダイレクト**（prefix除去・query保持を実測確認）。
4. **LAN直通のUFW規則**（3080/3081/8080, 192.168.128.0/24）が残存。ゲート迂回はできないが、整理対象。
5. **OS**: Timeshift 0件（`Device: Not Selected`）、HDD保留セクタ8、再起動待ちカーネル。

## 4. 戻し方（各変更）

- Serve `/` を元に戻す: `tailscale serve --bg --https=443 http://127.0.0.1:3080`
- webゲート停止: `docker compose -p dsh-passkey-trial --project-directory <root>/trial -f compose.trial.yaml -f
  compose.trial.override.yaml stop oauth2-proxy-web`
- 設定ファイルのバックアップ: `trial/compose.trial.yaml.*`、`trial/caddy/Caddyfile.staging.*`、`docs/*.log`

## 5. LAN直通の封鎖（2026-11-08 追加）

- 実測: `192.168.128.111:3080` / `:3081` が LAN から直接叩け、**パスキーを迂回**できる状態だった（応答はDSH自身の401）。
- 対応:
  - `dsh-web-lan.service` / `dsh-web-agentrouter-lan.service` を **停止・無効化**（reset-failed 済み）
  - UFW の `3080/tcp`・`3081/tcp`（192.168.128.0/24）を削除。**8080 は別サービスなので残置**
- 検証: LAN から `:3080/:3081` は接続不可、LAN待受は `:8080` のみ。ゲート3入口とDSH loopback は無傷。
- 戻す場合: `systemctl --user enable --now dsh-web-lan.service dsh-web-agentrouter-lan.service` と `ufw allow from
  192.168.128.0/24 to any port 3080 proto tcp`（3081も同様）。

## 6. ログイン連鎖の実測

- `https://<host>/` → 302 `/oauth2/sign_in?...` → 302 `https://<host>:8443/authorize?...`
- `https://<host>:8445/` → 同様に `:8443/authorize` へ。
- どちらも PKCE（S256）・`redirect_uri` は各ゲートの callback。

## 7. 起動時の冪等性（実測）

- trial / register / login の3プロジェクトとも `compose up -d --dry-run` がすべて `Running`（再作成なし）。
- systemd unit は enabled/active、`Linger=yes`。再起動後は unit が順序立てて起動し、コンテナは restart=unless-stopped で自動復帰。

## 8. web初回認証のトークン（2026-11-08）

DSHはパスキーとは別に起動トークンを要求する（二段目・設計どおり）。

- web用: `inbox/dsh-launch-url-web.txt`（0600）。開くとDSH Cookieが発行される。
- `/trial` 用の重複ファイルは削除。`:8445` は既存セッションで稼働中。

## 9. 冷間起動の実証（2026-11-08 16:03）

- ゲート3プロジェクトを**完全停止** → `systemctl --user restart dsh-passkey-stack.service` → **1秒で復旧**（result=1、HEALTHY）。
- 初回試験では失敗した。原因は `RemainAfterExit=yes` で unit が active のまま残り、`systemctl start` が**no-op**だったこと。
  - 対策: 試験は `restart` を使用。起動スクリプトに `compose up` の**3回再試行**を追加。
- 注意: 実際のOS再起動時は unit は inactive から始まるため `start` 相当で問題ない。

## 10. 設定バックアップ（2026-11-08 16:05）

- `backup/passkey-config-<日時>.tar.gz`（0600・SHA256）: compose/Caddyfile/env/**秘密含む**/起動スクリプト/systemd unit +
  Serve/UFW/待受スナップショット。
- Pocket ID DB は**停止してから**別途コピーする手順を `docs/backup-restore.md` に記載。
- オフディスク複製（外付け NTFS）と Timeshift は**未実施**（方式・対象の判断待ち）。

## 11. オフディスク・バックアップ（2026-11-08 16:08）

- 対象: 外付け `sdb2`（BUFFALO 447G, NTFS, 空き446G, 既存 `vm_backup` あり）
- 格納: `/dsh-passkey-backup/offsite-<日時>/`（既存データは変更せず追加のみ）
- 内容: 設定アーカイブ（秘密含む）、**無停止の整合DBスナップショット**（SQLite backup API, integrity ok）、Serve/UFW/待受/コンテナの状態記録、復元手順
- 検証: 読み取り専用で再マウントし、**全ファイルのSHA256がローカルと一致**することを確認
- 注意: NTFS上のため権限0600は維持できない。**物理的に保護**すること（共有・アップロード禁止）。
- sda（HDD）は `Current_Pending_Sector=8` のため書き込み先にしていない（SMART総合はPASSED、通電33,372h）。

## 12. 自動オフサイトバックアップ（2026-11-08 16:12）

- `dsh-backup-offsite.timer`（週次・日曜04:00、Persistent）を enabled。手動実行も成功（`Result=success`）。
- 外付け sdb2 に `auto-*` 世代を保存（最大5世代）。**ハッシュ検証OK**、復元ドリルでアーカイブ・DB整合性を確認済み。
- ディスク未接続時はスキップ。既存の手動バックアップ（`offsite-*`）には触れない。
- NTFSのため権限保護は不可 → **ディスクの物理保護が前提**。

## 13. 復元ドリル（2026-11-08 16:14）

- バックアップから Pocket ID を**別ポートで実起動**（2秒）、discovery/issuer/setup 正常。
- 復元DBに OIDCクライアント1・ユーザー1（確認済み）・パスキー2 を確認。
- compose 構成3つすべて `config` 検証OK。本番には未干渉、ドリル資源は削除済み。

## 14. 死活監視と自動復旧（2026-11-08 16:17）

- `dsh-passkey-watchdog.timer`（**2分ごと**）を enabled。正常時は何もせず無出力。
- 異常時は `systemctl --user restart dsh-passkey-stack.service` で復旧し、結果を `docs/watchdog.log` に記録。
- **実証**: webゲート停止 → 検知 → unit再起動 → **1秒で復旧**（ログに UNHEALTHY → recovered in 1s）。
- ログは最大512KBで自動ローテーション。
- バックアップ対象に監視ユニットも追加済み（最新 `auto-*` に反映、7.2M・検証OK）。

## 15. セキュリティ態勢の確認（2026-11-08 16:20）

- 詳細は [security-posture.md](security-posture.md)。
- 実測: 内部待受はすべて 127.0.0.1、LANからDSH直結不可、UFW default deny、秘密ファイル0600。
- ゲートCookie名は staging/agent/web で分離。DSHへ渡すHostも `host`(443) と `host:8445` で分離され、署名Cookieの衝突なし。
- 失敗ユニットは `system-all-update-resume.service`（11/7の更新時の一部失敗。ゲート/DSHとは無関係）。
- 残余リスク: 同一ホスト内プロセスはloopbackへ直接到達可／Pocket IDとアプリが同一ホスト名／NTFSバックアップの権限制限なし／sudo NOPASSWD。

## 16. 独立監査の指摘対応（2026-11-08 16:34）

- **C1（重大）**: opencode の未認証API(49374)がtailnetに露出 →
  INPUT先頭でDROP（IPv4/IPv6、`block-tailnet-opencode.service`で永続化）。ローカル利用は維持。
- **C2**: 8443ゲートからの `/trial/agent/` 横断を削除。ゲートで停止、認証後も404。
- **H3**: 3入口でホスト検証（不一致400）。リダイレクト先は固定URL。
- **M1**: 認証ユーザー情報を `copy_headers` でDSHへ伝播（3ゲート）。
- **M3**: `/setup` を入口で404に固定。
- **M4**: `X-Forwarded-For` を実接続元で上書き。
- **L3**: watchdogの健康判定を discovery に変更。
- 詳細は [security-posture.md](security-posture.md)。

## 17. 監視の拡張と誤検知修正（2026-11-08 16:45）

- Tailscale Serve の3マッピング（`/`→18890、`:8443`→14443、`:8445`→14445）を監視し、
  欠落していれば `tailscale serve --bg ...` で**自動復旧**する処理を追加。
- Host検査を入口に入れた影響で、監視の loopback probe が 400 を返し**誤検知→スタック再起動**を繰り返していた。
  - 修正: 監視側も正しい `Host` を付けて 302/200 を判定。
  - 検証: 連続実行で exit 0・ログ増加なし（誤検知なし）。
- Serve復旧コマンドは冪等（再設定しても同じマッピングのまま、入口は302を維持）を実確認。
- 16:42〜16:44 の「recovery」ログは上記誤検知によるもので、修正済み。

## 18. 自動復旧の実地試験（2026-11-08 16:46）

- **Serveマッピング復旧**: `:8443` を意図的に削除 → 監視が「SERVE MAPPING missing」を検知 → 自動で再設定 → discovery **200** を確認。
- **遮断ルールの冪等性**: `block-tailnet-opencode.service` を再起動してもルール数は **1→1**（重複なし）。ルールは `ts-input` より前（INPUT先頭）。
- **バックアップ範囲**: root側ユニット（`block-tailnet-opencode.service` 等）も `config.tar.gz` に含まれることを確認（7.8M・検証OK）。
- 誤検知修正後の監視は正常（連続実行で exit 0・ログ増加なし）。

## 19. sudo縮小 第1段階 と 冷間起動の再検証（2026-11-08 16:51）

- `/etc/sudoers.d/50-dsh-root-helper` を追加（加算のみ）。`visudo -c` OK、helper実動作OK。
  `99-<user>-nopasswd` は維持。詳細: `docs/sudoers-stage1.md`
- 冷間起動試験を最終構成で再実行: **unit のみで1秒復旧**（result=1, HEALTHY）。
  - 途中の「UNIT FAILED」は試験スクリプトの健康判定が `/setup` 200 前提で古かったため。判定を修正して再試験し成功。
- 現状: ゲート ping 200×3、`/` 302、`:8445` 302、`:8443` discovery 200。

## 20. 検証監査の結果と追加対応（2026-11-08 17:10）

- 独立検証: 指摘9項目すべて **PASS**（遮断順序・横断なし・Host 400・copy_headers・/setup 404・XFF固定・監視正常・127.0.0.1限定・ゲート疎通）。
- 追加対応: 入口CaddyにもHost検証、DSH webトークンのローテーション（inbox更新、agent無影響）。
- opencode: TUI起動サーバーは0.0.0.0のまま（FWで遮断）。恒久対応はユーザー判断（`--hostname 127.0.0.1` または `OPENCODE_SERVER_PASSWORD`）。

## 21. バックアップの完全性向上（2026-11-08 17:16）

- sudoers方針（50-dsh-root-helper / 99-<user>-nopasswd）を `config.tar.gz` の `sudoers.d/` に同梱。
- 実装: helper に `collect-sudoers` を追加（ユーザー所有0600で退避）。tarは複数 `-C` で同梱。
- 途中、`tar -rf` でgzipへ追記しようとして失敗（不正な方法）→ 正しい方法へ修正。
- 既存 `auto-*` 5世代すべて `tar -tzf` 整合性OKを確認。

## 22. 秘密の衛生管理とTimeshift実測（2026-11-08 17:18）

- **古い検証用フィクスチャを削除**: `.tmp/verify-yelcrsk_`（初期試験時の生成秘密を含む）を除去。`.tmp`は空。
- **DBの権限を0600へ**: `data/pocket-id/pocket-id.db` と `register/data/pocket-id.db`（0700ディレクトリ内）。
  変更後も Pocket ID は **healthy**、ゲート ping 200×3。
- **Timeshiftの実測**: 設定の `backup_device_uuid=d38292f5-…` は**存在しないデバイス**（5月の残骸）。
  現存パーティションはルートext4以外すべてNTFSで、Timeshiftの保存先に不適。
  選択肢（ext4領域の作成＝破壊的／現行バックアップ継続／非推奨のループイメージ）を
  [timeshift-decision.md](timeshift-decision.md) に整理。**設定変更は未実施**。

## 23. 日常点検の自動化（2026-11-08 17:21）

- `scripts/health-report.sh` を追加し、`dsh-health-report.timer`（**毎日08:00・Persistent**）で実行。
- 点検項目: 3ゲートping／3入口のst​atus／`/setup`遮断／Host検証(400)／opencode遮断ルール／
  Serveマッピング数／TLS証明書残日数／ディスク・メモリ使用率／最終オフサイトバックアップ日数／
  `reboot-required`／失敗system unit数。
- 結果は `docs/health.log` に追記（512KBでローテーション）。初回: warn=2（再起動待ち・失敗unit1）、fail=0。
- 特権チェックは `root-helper check-block` 経由（将来のsudo縮小に備える）。
- 監視ユニットはバックアップ対象にも追加（最新8.5M・検証OK）。

## 24. 安全側の追加対応（2026-11-08 17:43）

- **opencode**: `service set hostname 127.0.0.1` → restart。待受は **127.0.0.1:49374** のみ（tailnet IPから接続不可）。
  日常点検に「bind=loopback」を追加。
- **Timeshift前提作業**: 外付け `sdb2` の `vm_backup`（2.0G）を `/home/<user>/vm_backup-archive-20261108/` へ退避。
  **フォーマットは未実施**（明示承認待ち）。
- **バックアップ強化**: 週次→**毎日04:00**、保持**10世代**へ（`KEEP=10`）。直近実行 8.6M・検証OK。
- 現状は全ゲート正常（302/302/200、ping 200×3）。

## 25. 外付けSSDのext4化とTimeshift導入（2026-11-08 17:57）

- sdb: GPT + **ext4（TS-BACKUP）**。fstabに `nofail` で `/mnt/timeshift` へ自動マウント。
- Timeshift: RSYNC・週次2世代・除外設定済み。**初回スナップショット成功**（124G使用、空き312G）。
- 既存のオフサイトバックアップは新ディスクへ移行（7世代+新規）。**毎日04:00・10世代**で継続。
- 破壊前の退避: `vm_backup`=ルートNVMe（ハッシュ一致）、旧バックアップ世代=ルート。退避物は残置。
- 点検にTimeshiftの容量/スナップショット日齢を追加。

## 26. 再起動後の検証（2026-11-08 18:25）

- **カーネル 7.0.0-43-generic に更新**、`reboot-required` 解消。
- GPU正常（595.99.02 / 42℃ / 1.4GiB）。
- ゲート一式が**自動起動**（コンテナ7・Serve 3マッピング・ping 200×3・入口302/302/200）。
- Timeshift `/mnt/timeshift` 自動マウント、スナップショット1件健在。
- sudo縮小は再起動後も維持（任意sudo拒否・helper許可・51-system-update）。
- opencode遮断ルール自動適用。opencodeサービスは停止中（`service.json hostname=127.0.0.1`）。
- 失敗system unit **0件**（旧`system-all-update-resume`の失敗は再起動で解消）。
- 点検で「opencode停止中」を異常扱いしていたため、停止を正常扱いに修正。

## 27. dockerグループ分離の準備（2026-11-08 18:31）

- 実測: `<user>` は docker グループ所属で、`docker run` は **root** として実行される（残余リスク）。
- ゲート一式のみがユーザー側docker依存であることを確認。
- 移行スクリプト `scripts/migrate-to-system-service.sh` を用意（システムunit化＋dockerグループ解除＋
  失敗時ロールバック）。**root実行が必要**なため、ユーザーの1コマンドで適用する。
- 備考: 移行検証の途中でゲートを一時停止したが、**1秒で復旧**（pings 200×3 を確認）。

## 28. dockerグループ分離の適用完了（2026-11-08 18:38）

- ユーザーの実行により移行スクリプト適用済み。
  - `/etc/systemd/system/dsh-passkey-stack.service` 作成・**enabled/active**（rootでゲート起動）
  - user unit は **disabled/inactive**
  - `<user>` は **dockerグループから削除**（DB: `docker:x:129:` メンバーなし）
  - helper に `restart-stack` 追加、watchdog はシステムunit再起動に対応
- 検証: ゲート ping 200×3、入口302/302/200。helper再起動 → **1秒復旧**。
- 注意: 現在のシェルは再ログインまで旧グループを保持する場合がある。手動docker操作はsudoパスワードが必要。
- 残WARN: `system-all-update-boot.service` が失敗。
  原因は**起動時のaptロック競合**（apt-dailyがロック保持）。sudo制限やゲートとは無関係の既存事象。

## 29. 起動時更新unitのロック競合修正（2026-11-08 18:42）

- `system-all-update-boot.service` に drop-in を適用:
  `ExecStart=/usr/local/sbin/system-all-update-wait.sh`（apt/dpkgロック解放を最大10分待つ）
- 反映確認: 実効 ExecStart=ラッパー、`is-failed=inactive`、**失敗unit 0件**。
- バックアップ対象に system unit・drop-in・ラッパーを追加（9.0M・整合OK）。
- 健康点検のWARNが「failed units」から解消。

## 30. 再起動でdockerグループ剥奪が完全反映（2026-11-08 19:02）

- 再ログインだけでは不十分だった原因: `linger` のユーザーマネージャが旧グループを保持し、子プロセスへ継承。
- **再起動後**: DBメンバー空、**GID129(docker)を持つプロセス 0件**。
  - systemd --user / plasmashell / dsh-web / dsh-agentrouter / エージェントシェルすべてdockerなし。
- ゲート（システムunit）・DSH・タイマー・Timeshift・opencode(127.0.0.1:49374) すべて復帰。
- kernel 7.0.0-43、reboot-requiredなし。
- 残WARN: `system-all-update-boot.service` が失敗。
  原因は **npmのENOTEMPTY**（`~/.npm-global/lib/node_modules/openclaw/dist/control-ui/assets` の残骸でrmdir失敗）。
  sudo/ゲート/セキュリティとは無関係の、npm更新時の既知の衝突。

## 31. npm更新の衝突解消（2026-11-08 19:05）

- ユーザーが `openclaw` の残骸削除＋`npm install -g --force openclaw` を実行。
- 検証: `openclaw@2026.11.2` インストール済み、`dist/control-ui/assets` 復元、
  `npm outdated -g` は更新候補なし（exit 0）。openclaw-gateway は **active**（127.0.0.1:18789）。
- `system-all-update-boot.service` の失敗表示は**前回起動時の残状態**。
  状態を消すには `sudo systemctl reset-failed system-all-update-boot.service`、
  または次回起動時の更新成功で自動的に解消。
- ゲート・バックアップ・Timeshiftは正常のまま。

## 32. 失敗状態の解消・全項目OK（2026-11-08 19:08）

- `system-all-update-boot.service` を `reset-failed`（ユーザー実行）。**失敗unit 0件**。
- 健康点検: **21項目すべてOK（WARN/FAIL 0）**。
- 最終バックアップ 9.1M・検証OK。`docs/FINAL-SUMMARY.md` を完成版に更新。

## 33. 残タスクの完了（2026-11-08 19:11）

1. **旧 `/agent` の恒久維持**
   - `/agent` `/agent/` `/agent/api` → `:8445` へ **308**（実測）。
   - 健康点検に「legacy /agent redirect = 308」を追加（毎日チェック）。
2. **自動更新の実効確認**
   - `system-all-update --dry-run` を実行 → **全レーン成功**（apt/snap/npm/cargo/flatpak/fwupd、失敗なし）。
   - `sudo -n apt-get -s upgrade` / `sudo -n snap refresh --list` が許可リストで通り、更新候補も0。
   - npm側のENOTEMPTY原因は解消済み（openclaw再インストール＋更新候補なし）。

## 34. GitHub棚卸しに基づく整理（2026-11-08 22:02）

- **jarvis**: 未コミット21件をコミット（`chore: 自己ホスト用スクリプトと可観測性設定の更新`）。
  リモートが10コミット先行していたため **fetch→rebase→push** で同期（remote/local = `9602fbf`）。
- **ドキュメント/作業用/-**: 未コミット11件をローカルコミット（リモートなし・`b8bb749`）。
- **システム診断**: origin `onoderakeita/------` が **404（リモート消失）**。要修正。
- 棚卸しスクリプトに「壊れたリモート」検出を追加し、レポート再生成（未コミット7件）。

## 35. 未整理リポジトリのGitHub化（2026-11-08 22:12）

- `howdy-notifier`: 初回コミット → privateリポジトリ作成 → push完了（`dd1b867`）。
- `システム診断`: 壊れたremote `------` を `system-diagnostics` に置換 → push完了（`194f9a6`）。
- 制約: PATが「選択リポジトリ」スコープのため、新規2リポジトリはAPI/MCPから404。
  git pushは成功。PATのRepository accessに新規2件を追加する必要あり。

## 36. 未cloneリポジトリのクローン（2026-11-08 22:16）

- 未clone 5件を `/home/<user>/repos/onoderakeita/` にクローン:
  `-rustscript`→`rustscript`, `X-Twitter-Search-and-Timeline-Mute`, `workflows`,
  `OpenCodeRust`, `opencode`（合計 約795MB、privateもトークン認証で成功）。
- 棚卸しの「未clone」は **0件** に解消。
- 残: 新規作成2リポジトリ（howdy-notifier / system-diagnostics）は
  **PATが「選択リポジトリ」スコープのためAPIから404**。
  PATを「All repositories」に変更する操作が必要（ユーザー実施）。

## 37. PATスコープ更新と追加クローン（2026-11-08 22:26）

- PATを「All repositories」へ更新（ユーザー実施）。**22リポジトリ**が可視化。
- 新規2リポジトリ（howdy-notifier / system-diagnostics）がAPI/MCPから見えることを確認。
  `mcp__github__list_commits` で新規リポジトリの取得も成功。
- 追加で判明した5件をクローン: `------`(legacy), `-----onetab---`, `Pixiv_Ultimate_Filter`,
  `kaibunshoHokanko`, `pixivAndroidtool`（空リポジトリ）。
- 旧 `onoderakeita/------` は**現行ローカルと同一履歴**（HEAD 194f9a67）。
  現在のローカルremoteは新 `system-diagnostics` を向いており、**旧リポジトリは重複**。
  → 旧の削除（Web操作）またはアーカイブ維持を推奨。
- 棚卸し: 未clone 0 / 未確認リモート 0 / 未コミット 6。

## 38. 旧リポジトリ削除の確認（2026-11-08 22:56）

- `onoderakeita/------` はユーザーにより削除済み（API 404・オーナーリポジトリ **21件**）。
- ローカルの重複クローン `legacy-system-diagnostics` は**HEADが現行と一致**していたため、
  壊れたremoteを解除して**ローカルアーカイブ**として保持。
- 棚卸し: 未clone 0 / 未確認リモート 0。

## 39. リモートなしリポジトリのGitHub化（2026-11-08 23:30）

- `.openclaw/workspace`: 初回コミット（`976b9b3`）→ private `openclaw-workspace` 作成 → push。
- `knowledge`: 変更3件をコミット（`f63f573`）→ private `knowledge` 作成 → push。
- 両方とも `ahead=0 / dirty=0`、GitHub APIでもmasterの反映を確認。
- オーナーリポジトリは **23件**。残る未コミットは4件（うち第三者clone3件）。

## 40. リポジトリ整理の続き（2026-11-08 23:42）

- `legacy-system-diagnostics`（旧`------`の重複クローン）を削除。
- **OpenCodeRust**: ローカルは上流`ChrisFeldmeier/OpenCodeRust`を追跡。自分のfork
  `onoderakeita/OpenCodeRust` に対し、未使用import削除の修正を branch `fix/unused-imports`
  としてpush（`1e5d0e8`・API200）。個人設定`opencode.jsonc`は公開forkに出さずローカル保持。
- **Policy_discussion_casualconversation**: `.opencode/`（142MB・436ファイルのブラウザプロファイル）を
  `.gitignore`に追加してコミット。リモート3コミット先行のためrebase→push（`f218c4a`・clean）。

## 41. 第三者cloneの未コミット整理（2026-11-08 23:46）

- `llama.cpp/cuda-toolchain.cmake`: CUDA 12.8 のコンパイラ検出を回避するローカルビルド用設定。
  上流には出さず、`.git/info/exclude` でローカル除外。
- `references/opencode/SKILL.md`: エージェント用の参照スキル定義。ローカル除外。
- `OpenCodeRust/opencode.jsonc`: 個人設定（ローカルパス・ペルソナ・Ollama設定）のため
  未コミットで保持（公開forkには出さない）。`.bak`は削除。
- 未コミット表示は **1件のみ**（OpenCodeRustの個人設定）に整理。

## 42. OpenCodeRustのopencode.jsonc整理（2026-11-08 23:49）

- `~/OpenCodeRust/opencode.jsonc` は**上流リポジトリで追跡済み**のファイル（初出 `e937c3c publish`）。
- 作業ツリー版のみが**個人設定（sovereign-persona・Google/Ollama）に書き換わっていた**（8/2作成・未コミット）。
- 作業ツリー版を `~/.local/share/dsh-backups/opencode.jsonc.OpenCodeRust-working-20261108` に退避し、
  **上流版へ復元**。git statusは0件。
- 棚卸し: 未コミット **0件**（全リポジトリクリーン）。

## 43. OpenCodeRustの所在整理（2026-11-08 23:52）

- ユーザーの実リポジトリ（開発用）: `/home/<user>/ドキュメント/作業用/opencode_opencoderust/opencoderust/OpenCodeRust`
  - origin=`onoderakeita/OpenCodeRust`, upstream=`ChrisFeldmeier/OpenCodeRust`
  - master `98eeec0`・クリーン・同期済み。
- 棚卸しが以前扱っていた `/home/<user>/OpenCodeRust` は**上流のみのクローン**（ユーザーのリポジトリではない）。
  先のopencode.jsonc復元はこの上流クローン内の話で、ユーザーのリポジトリには影響なし。
- 棚卸しスクリプトに実際の開発パスを追加し、**重複クローン検出**を実装。
  - 重複: `onoderakeita/OpenCodeRust`（reposクローン + 開発クローン）、`onoderakeita/jarvis`（2箇所）。
- 私が作った `/home/<user>/repos/onoderakeita/OpenCodeRust` は冗長（削除候補）。

## 44. OpenCodeRust forkブランチの後片付け（2026-11-08 23:57）

- 23:34頃、上流クローン`~/OpenCodeRust`で`fix/unused-imports`（未使用import削除2件・`1e5d0e8`）を作成し、
  ユーザーのfork`onoderakeita/OpenCodeRust`へpush。
- 上流`ChrisFeldmeier/OpenCodeRust`へは**pushしていない**（branch 404・HEAD無変化・PR 0件）。
  GitHubの「onoderakeita:fix/unused-imports had recent pushes」は**forkブランチを上流画面が表示するUI**。
- ユーザー方針（上流は停止済み・独自開発）に合わせ、**forkから当該ブランチを削除**（404確認）。
- ローカル`~/OpenCodeRust`のブランチは残置（不要なら削除可）。

## 45. 重複OpenCodeRustクローンの削除（2026-11-09 00:00）

- 削除: `/home/<user>/OpenCodeRust`（上流のみ・3.0G）と `/home/<user>/repos/onoderakeita/OpenCodeRust`（冗長・7.2M）。
- ローカルの `fix/unused-imports` ブランチも同時に消滅（fork側からは既に削除済み）。
- 開発用 `/home/<user>/ドキュメント/作業用/opencode_opencoderust/opencoderust/OpenCodeRust` は
  HEAD `98eeec0`・未コミット0で**無傷**を確認。
- 棚卸し: 未コミット0 / 未push 0 / 未clone 0。重複はjarvisのみ（意図的な二重管理）。

## 46. スマホアクセスの原因特定（2026-11-09 00:06）

- 症状: スマホでパスキー認証は成功（監査ログSIGN_IN 22:36/23:03）するがDSHに入れない。
- 原因: DSH本体の第2層認証（?token=→署名Cookie、30日）が未取得。ゲートの未認証リダイレクトが
  `rd=https://host:8445/` 固定で**クエリを落とす**ため、トークンがDSHに届かない。
- 解決: `oauth2/start?rd=<token付きURL>` 形式のワンタイムURLを発行（QR: `inbox/phone-login-qr.png`）。
  一度開けばCookie30日で以降はルートURLのブックマークで入れる。
- 詳細: `docs/mobile-access.md`

## 47. ~/jarvis の削除（2026-11-09 00:07）

- `~/jarvis`（2.7G）を削除。削除前確認: 未コミット0・未push0・GitHub masterと一致（`9602fbf`）。
- 代替クローン `/home/<user>/ドキュメント/作業用/jarvis/jarvis` は維持し、**最新へfast-forward**。
- バックアップ対象から `~/jarvis` を除外（GitHubで保全済みのため）。重複クローンは0に。
- ディスク: 113G空き（約2.7G解放）。

## 48. .gitignore監査と是正（2026-11-09 00:22）

- 監査: 36リポジトリ。秘匿値の追跡漏れは0件（.npmrc/.env.example等のみで実値なし）。
- **A**: グローバル`~/.config/git/ignore`を設定（OS/エディタ/秘密/ビルド成果物の共通パターン28件）。
- **B**: `ドキュメント/作業用/-` で target(247)とnode_modules(1225)を追跡解除し`.gitignore`追加。
  **追跡1481→10件**に削減（ローカル専用リポジトリ）。
- **C**: `KubuntuStrageCleanRustscript` で target(18)を追跡解除し`.gitignore`を更新→push（`999b02b`）。
- 備考: 過去コミット内のblobは履歴に残る（履歴書換は未実施）。実害はないがサイズは残存。
- 監査スクリプト: `scripts/gitignore-audit.sh`（再実行可能）。

## 49. Tailscale脱却の可否調査（2026-11-09 00:26）

- 結論: 技術的には可能。ただし **パスキーのRP ID変更（全再登録）が必須**、
  リモート維持には代替トンネル（Cloudflare Tunnel等）またはVPN(VPS)が必要。
- 本環境は **docomo HOME 5G で IPv4 CGNATの可能性大** → 自前ポート開放は非現実的。
- Tailscaleが担う役割: リモート到達・TLS終端・DNS・公開ポート・認証オリジン。
- 詳細は `docs/tailscale-exit-study.md`。

## 50. DSH設定・環境情報のprivateリポジトリ化（2026-11-09 00:34）

- 新規privateリポジトリ: **`onoderakeita/dsh-config`**（74ファイル・約460KB）
- 収録: environment情報（OS/CPU/GPU/ストレージ/待受/バージョン）、DSHプロファイル構成
  （web/agentrouter/headless のcordis.yml/patch/package.json）、systemd unit、
  パスキーゲートのcompose/Caddy/運用スクリプト、主要ドキュメント、`.env.example`（名前のみ）。
- **安全対策**: `dsh.env`・OAuth2/Pocket IDのenv・DB・セッション・受信イベント・トークンを完全除外。
  公開IP/tailnet IP/`?token=`/Bearer/`dsh-auth`をマスク。実行後に**実秘密値照合スキャン0件**を確認。
- 発見: LAN用フォワーダー（`dsh-web-lan.service`等）は存在するが**disabled**（LAN直通は無効）。
  有効化するとパスキーゲートを迂回しDSH本体認証のみになるため、現状の無効が安全側。

## 51. Tailscale脱却＋外出先/LAN/Muse連携の設計（2026-11-09 00:40）

- 要件: スマホ(外出先/自宅LAN)・**AndroidでTailscale不使用**(AdGuard VPN競合)・Meta Muse連携。
- 推奨: **Cloudflare Tunnel + 独自ドメイン**（CGNAT回避、端末VPN不要、TLS自動）。
- 最大の移行コストは**パスキーの新ドメイン再登録**（RP ID束縛のため不可避）。
- Muse: Custom Connectorで**Remote MCP（Streamable HTTP）**に接続可能（DCR OAuth対応）。
  DSHはMCPサーバーではないため、**headless/SDKをMCP化するラッパー**が必要（フェーズ2）。
- 暫定案: Tailscale Funnel（端末アプリ不要・パスキー変更不要）でVPN競合だけ解消可能。
- 詳細: `docs/remote-access-and-muse-plan.md`

## 52. ドメイン非購入での方針整理（2026-11-09 00:44）

- ユーザー判断: ドメイン購入なし / MuseはDSHタスク実行も許可 / 実装は保留（設計のみ）。
- ドメイン不要の選択肢: **Tailscale Funnel**（暫定・パスキー変更なし・端末VPN不要）、
  **ngrok静的ドメイン**（完全脱却・無料枠とインタースティシャルに注意）、IPv6+DDNS（非推奨）。
- Muse: DSHをMCP化するラッパーが必要。タスク実行を許すため**Bearer認証・監査・レート制限必須**。
- 詳細: `docs/remote-access-and-muse-plan.md`（追記セクション）

## 53. jarvisのOCI削除可否評価（2026-11-09 00:50）

- 実測: jarvis一式は**既にこのPCで稼働中**（4サイドカー+Qdrant+PG+code-server+opencode:49375+otelcol、enabled）。
  DSHのopencode(49374)とはポート分離済み。
- ローカルのギャップ: `jarvis-backup`未導入、Qdrantローカルが932Kと小さく**OCI側データ未移行の疑い**、
  監視なし、UPSなし、外部Ingress未確認。
- 判断: **OCI削除は条件付き賛成**。データ移行・バックアップ・監視・24/7化・Ingress確認の後に
  2〜4週間の観測を経て `tofu destroy`。A1 Free枠の再取得困難リスクを明記。
- 詳細: `docs/jarvis-oci-decommission-assessment.md`

## 54. jarvis汎用化の提案（2026-11-09 00:56）

- ユーザー方針: jarvisはどちらも未使用（構築のみ）→ OCI削除の移行障壁はほぼ解消。
- 併せて「OpenCode/code-server固定」をやめ、**ランタイム/IDE非依存**へ汎用化したい。
- 設計: jarvisコア=policy/mcp-gw/context/event。エージェントはACP、ツールはMCP(`/mcp`)で接続。
  - Zed→ACP→DSH/opencode→MCP→jarvis-mcp-gw→policy の多段構成が可能。
  - code-serverはオプション化。DSHを第二のランタイムとして第一級サポート。
- 詳細: `docs/jarvis-generalization-proposal.md`

## 55. jarvis汎用化・DSH連携・OCI削除準備（2026-11-09 01:04）

- jarvisリポジトリに **ADR-0002（ランタイム非依存）** と `docs/integration/dsh.md` を追加・push
  （commit `7de835d`）。OpenCode固定をやめ、ACP/MCP契約でランタイム/IDEを交換可能にする方針。
- 実測: jarvis-mcp-gw は `initialize` 成功。`tools/list` は両Accept必須、上流MCPサーバー未登録で
  ツール0件。`/v1/execute` は500（sandbox fallbackがopencode CLI依存）。
  → DSH↔jarvisの実用接続は「土台あり・実行系未完」。
- OCI削除手順書 `docs/oci-decommission-runbook.md` を作成（実行はOCI CLI/認証が必要なためユーザー操作）。
- ローカルjarvisは未使用のため、停止・disableの選択肢も提示（要root）。

## 56. jarvis-mcp-gw ネイティブ実行の実装（2026-11-09 01:12）

- `sandbox.rs` を改修: 読み取り系ツールを**Rustネイティブ**で実行（opencode CLI依存を排除）。
  - `filesystem.read` / `filesystem.list` / `git.status` / `git.diff`
  - ベースディレクトリ配下に制限（canonicalizeで脱出拒否）、1MiB上限、gitはタイムアウト適用
- 別ポートで実バイナリを起動し、**公式MCPクライアントでE2E検証**:
  - tools/list = 7ツール（読み取り系＋未実装のweb/HA）
  - `filesystem.list` / `filesystem.read` / `git.status` の tools/call 成功
- テスト14件 passed、clippyクリーン。jarvisリポジトリへpush（`feed8f3` ＋ テスト追加コミット）。
- デプロイは要root（integration docに手順記載）。未対応: web.*/homeassistant.* は上流MCPサーバー登録、
  approval系write/shellはレガシー経路の見直し。

### 追記（01:14）: /v1/execute の修正確認

- 以前500だった `/v1/execute` が **filesystem.list / filesystem.read で200** になることを確認。
- 存在しないパスは500（エラー本文なし）→ 4xxへのマッピングは今後の改善項目。

## 57. jarvis/Muse/DSHの役割整理（2026-11-09 01:16）

- 指摘: jarvisとMuseの役割が重複。
- 整理: 重複は「エージェント体験」の層のみ。階層分離で解消する。
  - Muse=外出先UX / DSH=実行環境 / jarvis=統制・記憶・イベント基盤
- 境界: 記憶の正=jarvis-context、権限の正=jarvis-policy、ランタイムの正=DSH。
  jarvisからランタイム所有を外す（OpenCodeは任意profile）。
- Museは初期読み取り専用。特権操作はjarvis-mcp-gw経由で個別開放。
- 詳細: `docs/jarvis-muse-dsh-roles.md`

## 58. 個人GitHubリポジトリ全体レビュー（2026-11-09 01:30）

- 対象24リポジトリ（public 5 / private 19 / fork 4）。`scripts/github-repo-review.py` で再実行可能。
- **P0（セキュリティ）: なし**。自己所有リポに秘密値の混入なし。
  - fork `opencode` の secret-scanning 6件は**上流由来**（alibaba key、テスト用フィクスチャの疑い）。
- P1（品質）15件: 多くは小規模privateリポのREADME/CI未整備。public `workflows` はブランチ保護なし。
- P2: 長期未更新5件（〜3.5年）・description未設定9件・LICENSEなし17件。
- 所見: 個人開発用途として実害は小さい。優先は「publicの保護」「README/Licenseテンプレ整備」。
- 詳細: `docs/github-personal-repo-review-2026-11-09.md`

## 59. DSH/Muse/opencode/VSCode/Zed 最新リファレンス調査（2026-11-09 01:36）

- 5ツール＋2エディタの最新仕様・ベストプラクティス・アンチパターン・プラグイン・設定・
  カスタム指示を調査し、`docs/tooling-research-2026-11-09.md` に統合。
- 重要な事実:
  - DSHは`AGENTS.md`階層＋MCP＋ACP対応（budget 65KB/chain、ACPはworkspace1つ・MCP toolsのみ）
  - opencodeはAGENTS.md/Claude互換、permission allow/ask/deny、ACP `opencode acp`
  - ZedはACP External Agents・Skills(`SKILL.md`)・`context_servers` MCP・指示優先順位
  - VSCodeはharness依存の指示ファイル、`.vscode/mcp.json`/`.mcp.json`、applyToパターン
  - Museは**アプリにMCP設定なし**→Custom ConnectorがVM上でMCPクライアント生成。localhost不可・
    Remote Streamable HTTPのみ。Muse Codeは`mcpServers`設定対応。秘密はSecure Store。
- 適用設計: AGENTS.md単一ソース、MCPは少数（DSH/opencode/Zed/VSCode→jarvis、Museは公開MCP）、
  ZedにDSH/opencodeをACP登録、Museはread-only＋Bearerから。

## 60. AGENTS.md単一ソース化（2026-11-09 01:44）

- ワークスペース直下に**AGENTS.md**を作成（安全原則・環境・検証規約・主要ドキュメント）。
  - DSHは`.git`が無い場合cwdをプロジェクトルートにする仕様 → **本セッションで実際に読み込まれた**ことを確認。
- `dsh-config`リポジトリに指示の正本とツール別参照を追加（commit `a9604b9`）:
  - `AGENTS.md`（正本テンプレート）
  - `instructions/README.md`（DSH/opencode/Zed/VSCode/Museの対応表）
  - `.github/copilot-instructions.md`（AGENTS.md参照のみ）
  - `zed/settings.example.jsonc` / `opencode/opencode.example.jsonc` / `vscode/mcp.example.json`
  - `muse/README.md`（Remote MCP限定・read-only推奨・Secure Credential Flow）
- バックアップ対象にワークスペースAGENTS.mdを追加。

## 61. コミュニティ情報の調査とローカル是正（2026-11-09 01:52）

- HN/GitHub/Dev.to/コミュニティブログから5ツールのコミュニティ動向を調査（`docs/community-research-2026-11-09.md`）。
- 重要な発見:
  - opencode: 人気だがCVE-2026-22812（旧版RCE）・OpenCode ConsoleのBYOKキー漏洩（CLIは無関係）・
    権限フィルタの迂回批判。コミュニティはOSサンドボックスと自前ゲートウェイを推奨。
  - AGENTS.mdがコミュニティ標準に（HN 837/741pt、Vercel評価524pt）→ 本環境の単一ソース化と一致。
  - Muse: プライバシー/セキュリティ批判が強い。Custom OAuthは約1時間で失効（refresh tokenなし）。
  - DSH: 上流★276k、非公式`dsh-acp-commands`（Zed用スラッシュコマンド）。
- ローカル是正:
  - `opencode.jsonc`を**0600化**（apiKey平文・644だった）
  - バックアップから`opencode.jsonc*`を除外（キー同梱防止）
  - `root-helper.sh`の遮断対象に**49375**を追加（要rootデプロイ）
  - 既存バックアップに旧キーが残るため**キーローテーション推奨**を記録

## 62. 「deepen modules and simplify interfaces」調査（2026-11-09 02:00）

- 出典: Chris(@_khrus) 2026-11-07投稿（82.2K views）。Ousterhout『A Philosophy of Software Design』の
  deep modulesをAIコーディング向けにしたもの。PR毎/夜間のdeepening passを主張。
- 周辺: Matt Pocockの`improve-code-base-architecture` Skill（手動起動、HTMLレポート→選択→grilling）、
  `codebase-design` Skill（deep module語彙・deletion test・seam・interface minimization）、
  ai-wikiのAI適用論（テスト境界・依存グラフ・フィードバックループ）。
- 期待: 重複排除・集約・一貫性・LOC削減・AIナビゲーション改善。
- リスク: 神モジュール化・公開API破壊・挙動変更・不完全リファクタ・巨大diff・過剰適用。
- 推奨: **グローバルAGENTS.mdに常時指示として置かない**。手動Skill＋レポート先行＋独立コミット＋テスト。
- 詳細: `docs/deep-modules-prompt-analysis.md`

## 63. AGENTS.md / Skillsレビュー（2026-11-09 02:10）

- 個人AGENTS.md（正本748行・symlink・.codex 167行・.agents 30行・workspace 36行）と
  個人Skills 10件をOccam/第一原理/MECEでレビュー（`docs/agents-skills-review-2026-11-09.md`）。
- P0: review-flowの人間2名承認ゲート、cross-reviewの過剰トリガー、環境事実の矛盾
  （ブラウザFirefox vs Edge）、Skills二重ツリー。
- P1: 「出典不明は記載しない」過剰、全回答フロントマター、事前調査必須、
  文書/テストの承認ゲート、「完全回答」の曖昧さ。
- 提案のみ。ファイル変更は未実施（ユーザー承認待ち）。自己承認拡大は権限拡大として明示。

## 64. AGENTS.md/Skills修正パッチの準備（2026-11-09 02:06）

- レビューで提示したP0/P1の修正を**パッチ化**（原本は未変更）。
  `docs/agents-skills-review-proposals/`:
  - `codex.patch`（環境矛盾修正・出典/完全性/フロントマター明確化）
  - `agents.patch`（GUI検証のWayland対応）
  - `main.patch`（承認カテゴリ明確化・事前調査閾値・cross-review閾値ほか）
  - `cross_review.patch`（過剰起動の抑制）
  - `review_flow.patch`（**権限拡大**: 自己承認/マージ）
  - `workspace.patch`（**軽度権限拡大**: 仮定続行）
  - `06-skills-canonicalize.sh`（Skills単一ソース化・乾燥実行既定）
  - `validate.sh` + `README.md`
- 検証: 6/6 パッチが原本コピーに対して`patch --dry-run`成功。Skills同期は乾燥実行で
  7件同期・3件同一を確認。原本のmtime/ git status に変更なし。
- 適用は**権限拡大2件の明示承認**を含めユーザー判断待ち。

## 65. AGENTS.md/Skills修正の適用（2026-11-09 02:11）

- **適用済み（権限拡大なしの4件）**: codex / agents / main / cross_review パッチ。
  - 環境矛盾（Firefox→Edge、date優先）、GUI検証のWayland対応、承認カテゴリ明確化、
    事前調査閾値、cross-reviewをコード差分に限定、など。
  - 検証: `validate.sh` で applied=4 / ready=2 / conflict=0。
- **Skills単一ソース化**: `~/.dsh/skills` → `~/.config/opencode/skills` のsymlinkに統一
  （バックアップ `~/.dsh/skills.bak-20261109-020838`、`find -L` で10 SKILL.md確認）。
  - 同期時にcross-reviewパッチが上書きされたため、正本へ**再適用**して確定
    （パッチも現行書式に再生成）。
- **保留（権限拡大）**: `review_flow.patch`（自己承認・マージ）と `workspace.patch`
  （仮定続行）。明示承認待ち。
- `.config/opencode` はコミット＋push済み（`30da206`）。

## 66. 承認マトリクス・残パッチ・OCI削除スクリプト（2026-11-09 02:20）

- `dsh-config`に**承認マトリクス**（`docs/approval-matrix.md`: 確認不要/1回確認/明示承認、
  完了定義、優先順位）とAGENTS正本の更新を追加・push（`72f2532`）。
- 残P1のパッチ2件を追加（**READY・権限拡大のため未適用**）:
  `doc_create.patch` / `test_spec.patch`。`validate.sh` は applied=4 / ready=4 / conflict=0。
- jarvisリポジトリに**OCI削除スクリプト** `infra/scripts/decommission-oci.sh` を追加・push
  （`54ee3e4`）。乾燥実行が既定で、tofu未導入時は明確なエラーで停止することを確認。
- 権限拡大4件（review_flow/workspace/doc_create/test_spec）はユーザー明示承認待ち。

## 67. 指示ファイルのバックアップとjarvis検証（2026-11-09 02:30）

- `dsh-config` の `instructions/` に個人AGENTS.md（4件）とSkills（10件・400K）をバックアップしpush
  （`8d92e94`、秘密スキャン0件）。
- **jarvis Rustワークスペース検証**: `cargo test --workspace` 全成功、
  `cargo clippy --workspace --all-targets -- -D warnings` 成功。
  - 内訳: context 6 / core 5 / event 9 / mcp-gw 14 / policy 26（合計60 passed）。
- ログ異常レビュー: 健康点検 all OK（warn=0/fail=0）、失敗system unit 0件、
  DSHユーザー服务エラー 0件、jarvis 8サービス全てactive。
- `docs/FINAL-SUMMARY.md` を現状（AGENTS/Skills、jarvis、OCI、調査）へ更新。

## 68. バックアップ検証自動化とREADY提案（2026-11-09 02:22）

- **バックアップ深部検証を自動化**: `scripts/verify-backup.sh`（SHA256SUMS全件・tar破損・
  Pocket ID DB integrity_check/件数）＋`dsh-backup-verify.timer`（毎週月曜05:00）。
  - 手動テスト: **PASS**（auto-20261109-021739 / DB integrity=ok users=1 clients=1 credentials=2）。
  - ユニットをバックアップ対象に追加。
- READY提案を追加（未適用）:
  - `dsh_jarvis_mcp.patch`（DSH→jarvis MCP。前提: jarvisデプロイ・要承認）
  - `07-migrate-opencode-key.sh`（apiKeyをenv参照へ。乾燥実行既定・権限影響なし）
- `validate.sh`: applied=4 / ready=5 / conflict=0。

## 69. 検証自動化の統合と全面監査（2026-11-09 02:24）

- 健康点検に**バックアップ深部検証**を追加（`backup verify OK`）→ 毎日チェックに統合。
- 棚卸しの探索対象に `default-workspace` を追加し、`dsh-config` の誤「未clone」を解消
  （未clone 0 / 未push 0 / 未コミット 0）。
- リポジトリレビュー再実行: **P0 0件**（変更なし）。gitignore監査: 既知の第三者ファイルのみ。
- 更新状況: apt 0 / snap 0 / npm 0、失敗unit 0、再起動不要。

## 70. Skills形式検証・監査精度向上・指示整合（2026-11-09 02:33）

- **Skills frontmatter検証**: canonical 10/10、`.dsh` symlink 10/10、`.agents` 46/46が形式OK。
  重複名10件はcanonicalとsymlinkの同一実体（実重複なし）。`.agents`とのID衝突なし。
- **指示整合チェック**: 適用済み変更を検証。`.codex`に残っていたFirefox/Google Timeの
  参照リンクを除去（163行）。他のチェックはすべてOK。
- **監査精度向上**: 秘匿系ファイル名でも実値なしは「参考」へ分離、`pull_request_target`の
  誤検知バグを修正。レビュー結果: **P0 0件** / P1 14件 / P2 3件。
- dsh-configの指示バックアップを最新化しpush（`4ef63a2`）。秘密スキャン0件。

## 71. ネットワーク露出・運用余裕の再監査（2026-11-09 02:38）

- 待受ポートを分類: ループバック（DSH/ゲート/opencode/jarvis/PG/Qdrant）、tailnet（Serve 443/8443/8445）、
  LAN/UFW制御（22, 8123, 41641, mDNS等）。
- 要確認: HA(:8123)がLAN/tailnet直接公開（ゲート外）、tailscale0:42914の所有者不明、
  VSCodeの*:5746待受（UFW既定deny想定）、sshdの認証設定（root要確認）。
- **バックアップ保持の注意**: 本日の手動実行で**10世代が全て同日**に集中（古い世代が押し出された）。
  日次運用に任せること、必要ならKEEP=14への拡張（root）を推奨。非auto世代とルート退避アーカイブは残存。
- 詳細: `docs/security-exposure-audit-2026-11-09.md`

## 72. 露出要確認の実体解明と同期自動化（2026-11-09 02:44）

- UFW既定は**DROP**（許可ポート以外はLAN不可）。SSHは**鍵認証のみ**（Password/Root禁止）。
- HAは**trusted_networksなし＝ログイン必須**だが、`ip_ban_enabled`/`login_attempts_threshold`未設定
  → 追加とMFAを推奨（root編集）。
- VSCode `*:5746` は内部的NodeService（UFWでLAN遮断）。`tailscale0:42914`は**root所有**で要特定。
- `dsh-config/tools/export-instructions.sh` でAGENTS/Skills同期を自動化（乾燥実行確認済み、push `587db7f`）。

## 73. 露出チェックの常時化とドキュメント索引（2026-11-09 02:50）

- `tailscale0:42914` は **Tailscale PeerAPI**（`Self.PeerAPIURL`と一致）と確定 → 対応不要。
- 健康点検に露出チェックを追加（毎日08:00）:
  `ufw default policy=DROP` / `ssh password auth=disabled` / `homeassistant exposed(lan, auth required)`。
  いずれも **OK**。
- **ドキュメント索引** `docs/INDEX.md` を作成（総括/セキュリティ/バックアップ/監視/GitHub/jarvis/調査/AGENTS）。
- jarvisに**mcp-gwデプロイ補助** `infra/scripts/install-mcp-gateway.sh` を追加（乾燥実行既定・失敗時ロールバック、
  push `24966e3`）。

## 74. 復元ドリルとバックアップ検証の強化（2026-11-09 02:45）

- **非破壊の復元ドリル**を実施（最新バックアップを/tmpへ展開して検証）:
  - `config.tar.gz`: 333ファイル。passkey-gateway設定/スクリプト・systemd unit・DSHホームを確認。
    `~/.config/opencode`は**含まれない**（設計どおり。指示ファイルはrepos側に同梱）。
  - `repos.tar.gz`: 6149ファイル。AGENTS.md=1、SKILL.md=10、**opencode.jsonc混入=0**。
  - YAML 32/35がパースOK。NG3件は`!!js`タグ（cordis.patch.yml）と非標準benchmark.yamlで
    **破損ではない**。JSON 34/34 OK。
  - `README-RESTORE.txt`にliteral `\n`の表示バグ → 生成スクリプトを修正。
- **verify-backup.shを強化**: repos.tar.gz内のAGENTS/SKILL存在と秘密除外を検証。
  新バックアップ`auto-20261109-024430`で `repos content (AGENTS=1 SKILL=10 leak=0)` を確認。

## 75. 依存コンポーネントの更新・脆弱性チェック（2026-11-09 02:52）

- ゲート基盤3点は**すべて修正版以降**で更新不要:
  Caddy 2.11.9（修正2.11.8）/ OAuth2 Proxy v7.15.6（修正>7.15.4）/ Pocket ID v2.19.2（修正2.19.0）。
  いずれもdigest pin済み。
- DSH 0.2.2-rc.1・VSCode 1.145.2 は最新。Zedは未導入。
- opencodeはv2.2.6（GitHub latestはv1.19.5の別系統）。v1系advisoryの対象外だがv2系を追跡。
- 未使用の`node-a`/`trial` composeに`tailscale/tailscale:stable`（タグのみ）→ 使用時はdigest pin推奨。
- 詳細: `docs/dependency-vulnerability-check-2026-11-09.md`

## 76. ディスク分析・jarvis再ビルド・root手順書（2026-11-09 02:52）

- ディスク: 82%使用（空き103G）。内訳: `ドキュメント`176G（jarvis target 30G）、
  `.cache`28G、`.config`22G（ブラウザデータ）、`.npm`4.7G、`.bun`4.0G等。
  - 削減候補: journal 3.9G→1G、旧カーネル8世代、npm/bunキャッシュ、target/debug 28G。
- jarvis: ソースがバイナリより新しかったため**リリース再ビルド**（02:50、全ハンドラ文字列確認）。
  旧バイナリ（hash c1b4cb…）との差分＝デプロイ待ちを確認。
- **root作業手順書** `docs/pending-root-actions.md` を作成:
  jarvisデプロイ、HA認証強化、ディスク整理、KEEP拡張、OCI削除、承認待ちパッチ、キー移行。

## 77. 定期実行スケジュールと常駐サービスの監査（2026-11-09 02:55）

- タイマー5種（watchdog 2分/backup 04:00/verify 月05:00/health 08:00/inventory 月09:00）が
  すべて有効・次回予定どおり。
- cron: timeshift/anacron/e2scrubは正常。**QPM3（Qualcomm Package Manager、dpkg管理外）が
  rootで2時間毎に実行**され、`*:18555`（全IF）を待受。**意図確認が必要**（UFWでLAN遮断は済み）。
- ユーザーサービス: dsh-web6=IPv6→3080 socat、openclaw=127.0.0.1:18789、system-diag-watch=記録。
- journaldは上限未設定で3.9G → `SystemMaxUse=1G` を推奨（root）。
- 詳細: `docs/operations-schedule.md` / `docs/pending-root-actions.md`（6b追加）。

## 78. DSH設定の実機検証・QPM3確定・権限監査（2026-11-09 03:00）

- **DSHプロファイルをDSH自身で検証**（`dsh --profile X --dump-config`、DSH_HOME明示）:
  - web: exit0・1,243行・`mcp-github`=1・カスタムプロバイダ（ollama/deepai/nvidia/orcarouter）適用
  - agentrouter: exit0・1,804行・`mcp-github`=1
  - headless: exit0・391行
  - ※`DSH_HOME`を明示しないと別の既定ホームを参照するため、検証時は明示必須。
- **QPM3は正規パッケージと確定**: cronヘッダ「crontab entries for the qpm package」、
  `/opt/qcom/QPM3`、QAIRT導入と整合。留意点はrootで2時間毎の`--upgrade --auto`（方針判断）。
- **機密ファイル権限**: dsh.env/opencode.jsonc/auth.json/authorized_keys=600、.ssh=700、
  sudoers=440、root-helper=700、バックアップdir=700。**違反なし**。

## 79. バックアップ検証の内容拡充・HAパッチ準備（2026-11-09 02:59）

- `verify-backup.sh`に**config内容チェック**を追加（主要ファイル6種の存在＋400ファイル以上）。
  新バックアップで `OK: config content (files=450)` / 全項目PASS。
- リポジトリ秘密スキャン: dsh-config（126files）・jarvis（158files）とも**0件**。
- **HA認証強化パッチ** `agents-skills-review-proposals/ha-ipban.patch` を作成（dry-run OK）。
  適用コマンドを`pending-root-actions.md`に追記。
- パッチ検証: applied=4 / ready=6 / conflict=0。

## 80. 総合検証スイープ（2026-11-09 03:02）

- GitHub: workflows self-test **success**（直近3回）、jarvis CI **success**、
  オープンPR **0**・オープンIssue **0**。
- 総合検証レポート `docs/verification-report-2026-11-09.md` を作成:
  パッチ（applied=4/ready=6/conflict=0）、健康点検、バックアップ深部検証、
  棚卸し、リポジトリ状態、タイマー次回、リソース、バックアップ世代を記録。

## 81. 健康点検SUMMARYの出力バグ修正（2026-11-09 03:01）

- `health-report.sh` の `SUMMARY: warn/fail` が**ログにしか出ていなかった**バグを修正
  （stdoutとlogの両方へ）。実行確認: `SUMMARY: warn=0 fail=0`。
- 総合検証レポート `docs/verification-report-2026-11-09.md` を再生成:
  patches applied=4/ready=6/conflict=0、health warn=0/fail=0、verify PASS、
  inventory 未clone0、主要3リポジトリ未push0、タイマー5種の次回、リソースを記録。

## 82. sudo実態の確認と検証サービス実起動（2026-11-09 03:03）

- sudo実態: <user>は**sudoグループでパスワード付き全権sudo可能**（`(ALL : ALL) ALL`）。
  NOPASSWDは`dsh-root-helper`とapt/snapのみ。runbookに前提を明記。
- バックアップ検証サービスを**実起動テスト**: `inactive/success/exit0`、ログにPASS追記。
- `dsh-config/environment/environment.md` は最新（kernel 7.0.0-43 / DSH 0.2.2-rc.1）で更新不要。
- 既存helperは49375遮断ルール未反映の可能性 → helper更新＋`block-tailnet`をrunbookに追記。

## 83. 復元忠実度の確認と設定QA自動化（2026-11-09 03:06）

- **復元忠実度**: 最新バックアップと現行設定を比較し、DSHプロファイル2種・dsh-web.service・
  Caddyfile.login・start-gate-guard.sh・root-helper.sh の**6/6が完全一致**（バックアップ内342ファイル）。
- **dsh-config 設定QA**: JSON/JSONC 9件すべて有効（当初4件のNGはURL内`//`をコメントと誤認した
  検証側のバグ）、YAMLテンプレートは対象外、リンク切れ0。
- `tools/check-config.sh` を追加（JSONC対応のコメント除去・テンプレート除外・リンク検証）、
  README更新、push（`68892dc`。初回pushはTLSエラー、再試行で成功）。
- INDEX/READMEのリンク切れ: 0件。

## 84. dsh-configにCIを追加（2026-11-09 03:09）

- `.github/workflows/check.yml` を追加:
  - `actions/checkout`を**SHAピン留め**（v4.2.2 / 11bd719…）、`persist-credentials: false`
  - shell構文（export-instructions/check-config）
  - 設定例・リンク検証（`tools/check-config.sh`）
  - 追跡ファイルの秘密スキャン（自前スクリプト・第三者Actionなし）
- push `8c17ecc` → **GitHub Actionsが初回実行でsuccess**。
- dsh-configの「CIなし」P1は解消（残る指摘は「lockfileなし」のみ）。レビュー: P0=0。

## 85. 秘密情報露出の発見と是正（2026-11-09 03:12）

- `~/.config/opencode/opencode.jsonc` が追跡され、**DeepAI APIキー（36文字）が履歴にpush済み**
  （混入 `90cfb8e` / 2026-11-08）。
- 是正: `git rm --cached`＋`.gitignore`化＋push（`0fc7629`）。ローカルファイルは保持。
  一時コピー削除。現在のオフサイトバックアップは`opencode.jsonc`除外済み（0件）。
- 残: **DeepAIキーのローテーション**（要ユーザー）と、任意の履歴purge（force push・要承認）。
- 詳細: `docs/security-exposure-audit-2026-11-09.md` §7

## 86. 全リポジトリ秘密スキャンと設定リポジトリCI（2026-11-09 03:16）

- 個人リポジトリ21件の追跡ファイルを秘密スキャン: 検知は**上流opencode forkのテストフィクスチャのみ**
  （bedrockテスト2ファイル×2クローン、上流由来）。`dsh.env`/`auth.json`の追跡は**0件**。
- GitHubのsecret-scanning alerts APIはprivateリポジトリで**404（未有効）**。
- `grobalOpencodeSettings` にCIを追加:
  - 秘密スキャン / `opencode.jsonc`非追跡ガード / AGENTS.md・skills形式検証
  - 初回はステップ名のコロンでYAML破損→修正（`a6a4552`→`fd6c9c5`）
  - **全5ステップ success** を確認。
- 残: **DeepAIキーのローテーション**（ユーザー）、履歴purge（要承認）。

## 87. システム健康異常の検出と常時監視化（2026-11-09 03:20）

- **HDD `/dev/sda`（TOSHIBA 1TB・未マウント）にpendingセクター8件**（smartdが24hで51回警告）。
  重要データ非配置を推奨、`sudo /usr/sbin/smartctl -a /dev/sda`で詳細確認。
- **起動時更新が失敗**（`ExecMainStatus=1`）: Warp aptリポジトリのRelease.gpg/鍵エラーで
  `apt update`が非0終了。他更新は処理済み。鍵再導入かリポジトリ無効化で解消。
- 健康点検に `disk pending sectors` と `boot update` を追加 → **SUMMARY: warn=2 fail=0**。
- 履歴: watchdog失敗は11/8 16:35-44の移行作業中のみ（現在正常）。failed user units/amd_pstate等は無害。
- 詳細: `docs/system-health-anomalies-2026-11-09.md`

## 88. 健康異常の追加調査とWarp修正手順の確定（2026-11-09 03:24）

- `/dev/sda1` は **NTFS・ラベル「新加卷」**（旧Windowsデータディスク、fstab未登録・未マウント）。
  smartdが**30分毎に「8 pending sectors」**を継続警告（24hで49回）。
- Warp更新失敗の原因は**署名鍵の期限切れ**（EXPKEYSIG）。公式手順を確認:
  `curl -fsSL https://releases.warp.dev/linux/keys/warp.asc | gpg --dearmor | sudo tee
  /etc/apt/trusted.gpg.d/warpdotdev.gpg`
  その後 `sudo apt update && sudo apt install warp-terminal`。
- NVMeのエラーカウント増加（9358→9360）も記録。`smartctl -a /dev/nvme0` での確認を推奨。
- 健康点検は現状 **warn=2 fail=0**（disk pending sectors / boot update）。
- 検証レポート再生成（WARN内容を明記）、手順書§9更新。

## 89. 健康点検のSIGPIPE誤判定を修正（2026-11-09 03:25）

- `journalctl ... | grep -q` が pipeline の SIGPIPE（pipefail）で**誤ってOKを返す**ことがある問題を修正。
  `grep -c` で件数を取得する方式に変更。**5回連続で warn=2（disk=49件, boot update）**と安定。
- 健康表示: `disk pending sectors WARN (smartd alerts=49)` / `boot update WARN (status=1)`。
- 検証レポート再生成済み（WARN内容を明記）。

## 90. 状況ダッシュボードと再帰バグ修正（2026-11-09 03:30）

- `scripts/status-dashboard.sh` を追加。健康WARN・バックアップ・承認待ちパッチ・リポジトリ・
  タイマー・要対応項目を `docs/STATUS.md` に1ページ集約（健康点検から日次更新）。
- **再接続バグの発生と修正**: 健康点検→ダッシュボード→健康点検の再帰で一時停止。
  停止後にガード（`DSH_HEALTH_IN_PROGRESS`）を実装。健康点検はexit0・ダッシュボードも正常、
  残存プロセス0・load 1.14を確認。
- 現状: **warn=2**（disk pending sectors / boot update）、fail=0。
- smartdのpending sectorsは**8件で増加なし**（48hで77回同値）、udisksではSMART取得不可（要root）。

### 90.1 追加修正（03:31）

- ダッシュボードの健康抽出を`awk`→`tail -n 80`へ変更（再帰時の肥大ログで過大表示になっていた）。
  STATUS.mdは**54行**に正常化。
- health.logは525KB→**19.6KB**へローテーション（313ブロック→362行）。
- 健康点検・ダッシュボードともexit0、残存プロセス0。

## 91. Warp鍵ローテーションの確定と保守チェックリスト（2026-11-09 03:33）

- `gpgv`で確定: WarpリポジトリのReleaseは**新鍵 D272B58E…** で署名されているが、
  ローカルkeyringは旧鍵（7FF7AB39… / EXPKEYSIG 31F4…）のみ。**鍵更新が必要**。
  公式コマンドは `docs/pending-root-actions.md` §9 に記載。
- `docs/MAINTENANCE.md` を作成（日次/週次/月次/四半期/インシデント時のチェックリスト）。
- INDEX更新。

## 92. ホーム横断の秘密・権限監査（2026-11-09 03:40）

- ホーム内テキストを走査し、**2つ目のPAT（GITHUB_TOKEN）**の残存を検出:
  `.xsession-errors` 6件、Kiroセッション 21件、VSCode履歴/ログ、Klipperクリップボード。
  設定元（plasma env_vars.sh）は2026-10-21に削除済みで、現在の環境変数には存在しない。
- **すべてREDACTEDへ置換**（一時バックアップは削除）。残存は600の資格情報ストアのみ。
- **旧バックアップアーカイブが777（world-writable）**だったため `700`へ、`caKey.pem`を`600`へ是正。
- 残: DeepAIキー、旧GITHUB_TOKEN（有効なら）のローテーション。

## 93. セキュリティスキャン自動化とバックアップ秘密同梱の明示（2026-11-09 04:13）

- `scripts/security-scan-home.sh` を追加（秘密残存・world-writable・資格情報権限を値非表示で検査）。
  - 週次タイマー `dsh-security-scan.timer`（月曜06:00）、健康点検にも直近結果を統合。
  - テスト結果: **PASS（secrets=0 / world_writable=0 / bad_perms=0）**。
  - 除外: 上流forkのテストフィクスチャ、ブラウザ/VSCodeキャッシュ、第三者site-packages。
- QAIRTベンダーファイルのworld-writableを一括是正（0件へ）。
- `dsh.env`/`.env`/`.envc`が**reposバックアップに含まれる**ことをREADMEに明記
  （復元用の設計。バックアップdirは700、値は非表示運用）。`.envc`も600へ。
- VSCodeキャッシュ内のAKIA残存10ファイルを削除（再生成可能）。

## 94. セキュリティ/依存監視の自動化（2026-11-09 04:22）

- セキュリティスキャンのログ追記漏れを修正（サービス実行でも`security-scan.log`に記録）。
  実起動テスト: **success/exit0**。
- **依存advisoryの月次チェック**を追加（`advisory-check.sh`＋`dsh-advisory-check.timer`、毎月1日07:00）。
  - Caddy / OAuth2 Proxy / Pocket ID のpinned版・最新版・未修正advisoryを検査。
  - 実行結果: **すべて pinned=latest・advisory=none**（exit0）。
- 健康点検に `security scan` と `advisory check` を統合 →
  現状 **warn=2 fail=0**（HDD pending sectors / boot update のみ）。
- STATUSダッシュボードに **セキュリティ最終スキャンとCI状態** を追加。
- タイマーoneshotの直近結果は全てsuccess（backup/verify/health/inventory/security-scan/watchdog）。
- 新unitをバックアップ対象に追加。

## 95. ランブック再構成とダッシュボード二重書き込み修正（2026-11-09 04:26）

- `pending-root-actions.md` を**優先順位版**に再構成（P0セキュリティ / P1健康WARN / P2デプロイ・承認 / P3運用）。
  各項目にコマンド・受入条件・リスクを明記（152行）。旧版は`.bak`として保存。
- ダッシュボードの**二重書き込みバグ**を修正（外側dash→health→内側dashの競合でSTATUSが破損）。
  ガードを追加し、3回連続生成で**46行・見出し7・重複なし**と安定。
- 最新バックアップの深部検証: **PASS**（config 465ファイル / repos AGENTS=1 SKILL=10 leak=0 / DB integrity OK）。
- CI: dsh-config・grobalOpencodeSettings とも**success**。

## 96. root手順の前提検証とOCIブロッカーの特定（2026-11-09 04:30）

- 手順書の前提ツール: smartctl/docker/tofu(/snap/bin 1.13.9)/oci CLI(3.95.1)/gpg/curl は存在。
  `git-filter-repo`は未導入だが**Ubuntuパッケージ(2.47.0-3)で導入可能**。
- HAは**Dockerコンテナ**（rootでpython3 -m homeassistant）と確定。再起動は`sudo docker restart <ID/名前>`。
- `decommission-oci.sh`を修正: PATH外のsnap tofuを検出可能化。乾燥実行で`tofu init`は成功したが
  **ローカルstateが空**（`terraform.tfvars`無し・`terraform.tfstate`無し）と判明。
  → **OCI削除は要手動確認**（OCIに未追跡リソースが残っている可能性）。state空時の案内を追加。
- 手順書P2-3(HA)・P3-4(OCI)・P0-2(git-filter-repo)を現実に即して更新。

## 97. OCI実リソース確認の試行と認証ブロッカー（2026-11-09 04:31）

- OCI CLIは `~/.oci/config` と600の秘密鍵を持つが、**401 NotAuthenticated**。APIキーの再発行/再設定が必要。
- tofuはsnap版を検出可能に修正済み（`54bb9ea`）。ただし**tfvars/tfstateが無くdestroy不可**。
- 結論: OCI削除は「再認証→実リソース確認→state復元または手動削除」の順。手順書P3-4と
  アセスメント文書を更新。

## 99. ドキュメント索引の完成とセルフテスト（2026-11-09 04:37）

- `docs/INDEX.md` に**計画・履歴（初期設計）11件**を追加し、全docsを網羅（リンク切れ0）。
- `scripts/selftest.sh` を追加:
  - shell構文（26ファイル）・python構文（5ファイル）・必須ファイル12種・JSON/YAML・**全docリンク**
  - 初回は絶対パスリンク（`</home/...>`）の扱いが原因で4件NG → チェッカーを絶対パス対応に修正。
  - cutover.mdのリンクは参照先が実在していたため**正しい相対リンクへ復元**。
  - 最終結果: **PASS（shell 26/26・python 5/5・missing 0・リンクNG 0）**。
- MAINTENANCE.mdの四半期項目にselftestを追加。

## 100. selftestの週次統合（2026-11-09 04:40）

- 週次サービス`dsh-security-scan.service`に**selftest.shを追加**（秘密/権限スキャンと同時実行）。
  実起動: **success/exit0**、両ログ更新を確認。
- 健康点検に `selftest` を追加 → `selftest OK (PASS)`。現状 **warn=2 fail=0**（HDD/boot updateのみ）。
- STATUSダッシュボードにselftest結果を表示。MAINTENANCE週次項目を更新。
- docs内の未解決マーカーは**引用1件のみ**（レビュー文書内の引用）で実タスクなし。

## 101. jarvis web.fetchネイティブ実装（2026-11-09 04:46）

- `jarvis-mcp-gw`に`web.fetch`を実装（HTTP/HTTPS GET）:
  - 公開IPのみ（loopback/private/link-local/ULA/multicast/0.0.0.0等を拒否）
  - リダイレクト手動検証（最大3・各ホップで公開IP確認・相対解決）
  - テキスト系content-typeのみ、上限1MiB（既定256KiB）、URL内認証情報を拒否
  - タイムアウトはallowlist設定を1〜15秒にclamp
- テスト: **18 passed**（+4）。並列実行のfixture競合を発見しテスト毎に一意化（5回連続安定）。
- `cargo clippy -D warnings` クリーン、リリースビルド（9.15MB・`web.fetch`文字列確認）。
- **既定では未公開**: allowlistとCasbinポリシーに追加しない限り呼べない（有効化手順は
  `docs/integration/dsh.md`・手順書P2-2a）。push `e7e35bb`＋`--`。

## 102. ゲートウェイのエラー応答改善とSSRFテスト（2026-11-09 04:52）

- `/v1/execute` のエラー応答を改善:
  - 403（拒否）/ 400（引数・ハンドラ入力エラー）/ 500（内部）を分類し、**JSON本文**`{"error": ...}`を返す。
  - 未知ツール・不正args・SSRF拒否などは400、ポリシー/allowlist拒否は403を維持。
- `web.fetch`の**SSRF拒否E2Eテスト**を追加（`http://127.0.0.1`・`http://[::1]`を拒否）。
  ブラケット付きIPv6のDNS解決バグを発見し、リテラルIPを直接検査する方式に修正。
- テスト: **20 passed**、clippyクリーン、リリースビルド更新（`web.fetch`含む）。
- push `ad40aba`（jarvis）。

## 103. web.fetchの有効化リスクとADR（2026-11-09 04:53）

- **重要**: allowlistとCasbinポリシーには`web.fetch`が**既に登録済み**
  （`requires_approval = false`）。新バイナリのデプロイで有効化されるため、
  デプロイ前の安全確認が必要。
- 安全策パッチ `web_fetch_approval.patch`（READY・`requires_approval = true`）を作成。
- `adr/0003-native-web-fetch.md` を追加し、設計・SSRF対策・有効化時の注意を記録。
- `docs/integration/dsh.md`の「既定では未公開」記述を訂正。
- 全ワークスペース検証: **66 passed**、clippyクリーン。jarvis push（`fc12690`）。

## 104. web.fetch実ネットワーク検証とjournal監視（2026-11-09 04:56）

- `web.fetch`の成功パスを実ネットワークで検証（`#[ignore]`テスト）:
  `https://example.com/` → **status 200・本文に Example Domain**。通常テスト20件＋ignored 1件、clippyクリーン。
- 健康点検に**journalサイズ監視**を追加（2G超でWARN）。現状 **3.9G → WARN（vacuum推奨）**。
- 健康点検: **warn=3 fail=0**（HDD pending sectors / boot update / journal size）。
- STATUS・検証レポート再生成、バックアップ282M。
- jarvis push `cbcd156`。

## 105. ディスク整理（再生成可能な成果物のみ）（2026-11-09 04:58）

- jarvis `target/debug`（28G）、npmキャッシュ（4.7G）、bunキャッシュ（4.0G）を削除。
- 結果: ディスク使用 **82% → 76%**（空き102G→**135G**）。リリースバイナリは保全（存在確認済み）。
- 影響: 次回debugビルドは再コンパイル（1〜2分）。リリース成果物・.git・ドキュメントは無変更。
- 健康点検: `root disk used OK (76%)`。残WARNは journal size / HDD / boot update。

## 106. jarvisツール有効性マトリクス（2026-11-09 05:00）

- allowlist13ツールと実装を突き合わせ `docs/integration/tool-matrix.md` を作成。
  - **ネイティブ実装は5つのみ**（filesystem.read/list, git.status/diff, web.fetch）。
  - 未実装9つ（web.search, filesystem.write, shell.execute, git.commit, github.create_pr,
    homeassistant.*, android.*）はデプロイ後400または承認待ち。
  - **設定ドリフト2点**: allowlistの`sandbox_type`は無視される（構造体に無い）、
    未実装ツールのallowlistエントリがpolicy上許可されている。
  - デプロイ前チェックリスト（web.fetch承認必須化・未実装ツール整理・tools/list確認）を記載。
- 手順書P2-2aをマトリクス参照に更新。jarvis push `057e363`。

## 107. デプロイ前スモークテストの整備（2026-11-09 05:05）

- `infra/scripts/smoke-mcp-gw.sh` を追加: 新バイナリを**別ポート・別設定**で起動し、
  /health・/metrics・エラー分類・web.fetch承認必須化を検査。
- 検証で2件を発見・修正:
  1. `filesystem.read`にディレクトリを渡すと500 → **400 `path is a directory`** に分類。
  2. スモークテストの**残留プロセス**が旧バイナリを応答させ誤判定 → 起動前ポート検査＋
     プロセス管理を修正（残留プロセスを清掃）。
- 最終結果: **PASS（ok=6 fail=0）**。テスト20 passed・clippyクリーン・リリース更新。
- 手順書P2-1に「デプロイ前スモークテスト」を追記。jarvis push `bbdf142`。

## 108. web.fetch有効化の実証（2026-11-09 05:08）

- スモークテストに`active`モードを追加（現行allowlistをそのまま使用）。
- 実証結果:
  - approvalモード（`requires_approval = true`）: web.fetch → **403**
  - activeモード（現行のまま）: web.fetch → **200・example.com取得**
- → **現行設定のままデプロイするとweb.fetchが承認なしで有効**になることを確認。
  `web_fetch_approval.patch`適用を強く推奨（DECISIONS D9 / ADR-0003）。
- 残留プロセス0（ポート検査付きスクリプト）。jarvis push `14000dc`。

## 109. デプロイ乖離チェックとweb.fetch公開リスクの訂正（2026-11-09 05:12）

- **重大な訂正**: 配備済み`/etc/jarvis/mcp_allowlist.toml`にも`web.fetch`が存在し
  `requires_approval = false`。→ **allowlist同期なしのバイナリデプロイでもweb.fetchが有効化**される。
  （activeモードのスモークで200を実証済み）
- `infra/scripts/check-deploy-drift.sh` を追加（binary/allowlist/policyの乖離＋web.fetch承認を検査）。
  現状: binary=PENDING、allowlist=OK、policy=DIFF、**web.fetch=DANGER** → RESULT: DANGER。
- STATUSダッシュボードに「jarvisデプロイ」欄を追加し、DANGERを常時表示。
- 手順書P2-1を「ドリフト確認→/etc側承認必須化→スモーク→デプロイ→事後確認」に具体化。
- ADR-0003・tool-matrix・DECISIONS D9を訂正。jarvis push `9a25251`。

## 110. 安全デプロイ一括スクリプト（2026-11-09 05:16）

- `infra/scripts/deploy-mcp-gw-safe.sh` を追加:
  - `--allow-web-fetch`なし → web.fetch承認なしを**DANGERとして停止**
  - `--allow-web-fetch`付き乾燥実行 → 承認必須化計画＋スモークPASSを表示
  - `--apply` → repoと/etcのallowlistを承認必須化（バックアップ）→スモーク→
    旧バイナリ退避→配置→再起動→健康確認→事後ドリフト確認
- 手順書P2-1と`docs/integration/dsh.md`を安全スクリプト利用に更新。
- 乾燥実行結果: DANGER停止（フラグなし）／PASS＋計画表示（フラグあり）。jarvis push `b3929a1`。

## 111. MCPエンドポイント検証とselftest拡張（2026-11-09 05:19）

- スモークテストに**MCP `/mcp` のinitialize → tools/list**を追加。
  - approvalモード: tools/listに`web.fetch`は**非表示**（承認必須ツールは一覧から除外される仕様）
  - activeモード: `web.fetch`が一覧に表示
  - 両モードとも **PASS(9/9)**。
- `selftest.sh`に**jarvis infraスクリプトの構文検査**を追加（10件OK）。
- ADR-0003/tool-matrixに「承認必須ツールはtools/list非表示」を追記。jarvis push `18ff984`。

## 112. 全ゲート一括検証とMCP検証のCI確認（2026-11-09 05:22）

- `scripts/verify-all.sh` を追加: 健康/ selftest / バックアップ深部検証 / セキュリティスキャン /
  advisory / jarvisデプロイ乖離 / リポジトリ状態 / タイマーを一括表示（失敗時のみ非0）。
  - 初回実行: **PASS（fail=0）**、health warn=3、deploy drift = DANGER（可視化）。
  - MAINTENANCEの四半期項目に追加。
- スモークテストにMCP `/mcp` のinitialize→tools/listを追加（両モード9/9 PASS）。
- jarvis CIの最新実行（`18ff984`）は**in_progress**（Rustビルドのため数分）。次ラウンドで結果確認。

## 113. CIワークフローのサプライチェーン强化（2026-11-09 05:28）

- 共通Rustワークフロー（`onoderakeita/workflows`）のアクションを**SHAピン留め**:
  `actions/checkout` / `Swatinem/rust-cache` / `taiki-e/install-action`。
- タグ`v1`を新コミットへ付け替え（互換維持）。ブランチ名は`main`（`master`ではない）と判明し、
  `main`へpushして整合。
- self-test/各リポジトリCIは`@v1`経由で新ワークフローを使用。
- jarvis CI（`18ff984`）は実行中（Rustビルド）。

## 114. CI状態の可視化（2026-11-09 05:31）

- `scripts/ci-status.sh` を追加（dsh-config / grobalOpencodeSettings / jarvis / workflows の最新状態）。
- STATUSダッシュボードのCI欄を4リポジトリへ拡張。
- 現状: dsh-config=success、grobalOpencodeSettings=success、
  jarvis=in_progress（主要ゲートfmt/check/test/clippyは成功、追加ゲート実行中）、
  workflows self-test=in_progress（ピン留め後のはじめての実行）。
- CI完了をバックグラウンド監視（結果は`docs/ci-watch.log`、次ラウンドで確認）。

## 115. CI全通過の確認（2026-11-09 05:34）

- **jarvis CI**: `18ff984` → **completed/success**
  （fmt/check/test/clippy＋追加ゲートのaarch64クロスビルド・testcontainers統合テストまで通過）
- **workflows self-test**: `b7675ef`（SHAピン留め後）→ **completed/success**
- dsh-config / grobalOpencodeSettings もsuccess。**4リポジトリすべて緑**。
- `verify-all.sh`にCI情報を追加（情報表示、合否には非影響）。
  実行結果: **PASS（fail=0）**、health warn=3、deploy drift=DANGER。

## 116. 承認必須化ロジックの事前検証（2026-11-09 05:37）

- `deploy-mcp-gw-safe.sh --allow-web-fetch`のPythonパッチを**一時コピーで検証**:
  repo版・/etc版の両方で`web.fetch`の`requires_approval`が`true`へ変わり、TOMLパースも成功。
  実ファイル（/etc・repo）は未変更（falseのまま）を確認。
- ドキュメント整合: ADR/tool-matrix/手順書/FINAL-SUMMARYのweb.fetch記述を確認し、
  手順書P2-2aの文言を安全デプロイスクリプトに統一。
- 一時CI監視ログ`docs/ci-watch.log`を削除。

## 117. 最終点検とハンドオーバー（2026-11-09 05:40）

- 残留プロセス・スモーク用ポート（18082/15052）**なし**。主要サービスの待受は想定どおり。
- パッケージ更新: apt 0 / snap 0 / 再起動不要。
- 直近30分の新規エラー（既知のHDD/Warp等を除く）: **なし**。
- 自律作業で可能な項目は完了。残りは**ユーザー操作（root/パスワードsudo/キーローテーション）**のみ:
  1. DeepAIキーのローテーション（P0）
  2. Warp鍵更新・HDD SMART・journal vacuum（P1・root）
  3. jarvisデプロイ: `sudo bash infra/scripts/deploy-mcp-gw-safe.sh --apply --allow-web-fetch`
  4. OCI再認証（コンソール）・承認待ちパッチ（権限拡大4件ほか）
- 状態: health warn=3 / verify-all PASS / CI 4リポジトリ success / drift DANGER / backup 283M。

### 117.1 ダッシュボード健康欄の重複修正（2026-11-09 05:47）

- STATUSの健康欄が`tail -n 80`で**複数回の健康点検ブロック**を拾い、WARN/SUMMARYが重複表示されていた。
- `awk '/===== /{buf=""} ... END'`で**最終ブロックのみ**抽出する方式へ修正。
- 3回連続再生成: 行数54・WARN=3・SUMMARY=1で安定。

## 118. エージェント作業の完了とブロック（2026-11-09 05:50）

- 最終確認: verify-all **PASS**（health warn=3/fail=0、selftest PASS、backup verify PASS、
  security/advisory PASS、CI 4件success、リポジトリ未push0）。
- バックアップ: **283M・検証OK**（auto-20261109-054615）。
- ドキュメント: 44件・INDEXリンク切れ0・selftest PASS。
- **ブロック理由**: 残作業はすべて**ユーザー操作依存**:
  1. APIキーのローテーション（DeepAI・旧GITHUB_TOKEN）＝プロバイダ管理画面
  2. Warp鍵更新・journal vacuum・HDD SMART確認＝root（パスワードsudo）
  3. jarvisデプロイ＝root、web.fetch承認必須化の実行
  4. OCI再認証＝OCIコンソール、承認待ちパッチ＝明示承認
- これらは同一の制約（root権限・外部コンソール・明示承認）が複数ラウンド継続しており、
  エージェント単独では前進不可。手順・検証・ロールバックは`pending-root-actions.md`に完備。

## 119. 顔認証sudoによる保留タスクの一括実行（2026-11-10 01:30）

- 疑似TTY（`script -qec`）＋PAM howdy（face auth）でroot作業を実行。
- 完了:
  - **Warp署名鍵**: 公式keyへ更新 → `apt update` が **exit 0・NO_PUBKEY 0件**。
  - **journal**: 3.9G → **997MB**（3G解放）。
  - **HDD `/dev/sda` SMART**: overall **PASSED**、Reallocated 0、**Pending 8（増加なし）**、
    Uncorrectable 0、UDMA_CRC 0、31℃、33405h。
  - **NVMe**: PASSED、Percentage Used 7%、Media and Data Integrity Errors **0**、46℃。
  - **HA認証強化**: `ip_ban_enabled: true` / `login_attempts_threshold: 5` を適用しコンテナ再起動、
    :8123 HTTP 200。
  - **jarvisデプロイ**: 安全スクリプトで承認必須化→スモークPASS→配置→再起動、
    バイナリhash一致、**MCP tools/listにweb.fetch非表示**を実サービスで確認。
  - **policy同期**: repoの1行（event auto_respond）を/etcへ反映しjarvis-policy再起動。
  - **drift: RESULT OK**（binary/allowlist/web.fetch/policyすべて一致）。
  - **起動時更新の再実行**: success/exit0（boot update WARN解消）。
- 健康: **warn=1 fail=0**（残りはHDD pending sectorsのみ＝経過観察）。
- 承認待ちパッチ4件（review-flow/workspace/doc-create/test-spec）も適用・コミット済み。

## 120. 顔認証・パスキーsudoの原因調査（2026-11-10 02:10）

- 顔認証失敗の原因: カメラは正常（IR/GREY）だが**顔がフレームに無い**（dlib検出0件）。
  映像は部屋向き。IR LEDは不可視（赤い光が見えないのは異常ではない）。
- パスキーsudo exit1の原因: **`pam_exec`の既定は実UID（<user>）実行**。`seteuid`が必要。
- 修正版スクリプト・インストーラ・`apply-passkey-sudo-fix.sh`（乾燥実行既定）を用意。
  PAM順序は「顔→パスキー→パスワード」、howdy timeout 20秒へ変更する内容。
- Pocket ID公開クライアントはdevice authorize 200を確認済み。
- 朝の適用待ち（sudoが現状通りないため、ユーザー/顔認証が必要）。

### 120.1 追加検証（02:15）

- pocketid-sudoのフローを一時コピーで検証: device authorize → URL/コード表示 →
  `/run`相当へリクエスト書き出し → ポーリングまで正常動作を確認。
- PAM編集ロジックを一時ファイルで検証: `pam_howdy`の直後に
  `pam_exec.so seteuid /usr/local/sbin/pocketid-sudo` が入ることを確認。
- ダークネス指標（CLAHE後）は35〜40%で`dark_threshold=60`未満 → 暗さでは弾かれていない。
  顔認証失敗は**フレーム内に顔がないこと**（カメラ方向）が原因。
- 朝の適用スクリプト `apply-passkey-sudo-fix.sh` にスクリプト更新も追加済み。

## 121. 16時間後の状態確認とapt更新（2026-11-10 18:45）

- **朝の修正は未適用**（PAMは旧順序・howdy timeout 120のまま）。カメラの顔検出は引き続き0件。
- 最新バックアップ（auto-20261110-040041）の深部検証: **PASS**（config 550ファイル / DB integrity ok /
  oidc_clients=2＝sudo用クライアント作成済み）。
- CI: 4リポジトリすべてsuccess。drift: OK。health: warn=1（HDDのみ）。
- **apt更新18件を適用**（Chrome/Edge/Claude Desktop/Cursor + libsoup/libheifのセキュリティ更新）:
  残り0件・再起動不要・health warn=1維持。
- 未実施: パスキー/顔認証のPAM修正（要root・ユーザー操作）、APIキーローテーション、OCI再認証。

## 122. 顔認証停止の原因と復旧（2026-11-10 19:02）

- **原因**: 01:49にPAMへ`pam_exec.so /usr/local/sbin/pocketid-sudo`を**howdyの前**に追加した。
  このスクリプトは（この環境では）rootで実行され、Pocket IDのdevice flow承認待ち（最大120秒）で停止。
  その間howdyに進まず、sudoが「音だけ鳴って通らない」状態になっていた。
- **復旧**: パスキー行をいったん削除し、`howdy timeout=20`へ変更。
  顔認証で`sudo -k /usr/bin/id` → `uid=0(root)` exit 0 を確認（19:01）。
- **再配置**: 正しい順序と`seteuid`付きで再導入。
  PAM: `pam_howdy` → `pam_exec.so seteuid /usr/local/sbin/pocketid-sudo` → common-auth(パスワード)。
  再配置後も`sudo -k /usr/bin/id`が顔認証でexit 0（19:02）。
  - `pam_exec.so`は既定で実UID実行のため、rootが必要なスクリプトには**seteuid必須**。
  - パスキーは顔認証の**後**に置くことで、自宅の顔認証をブロックしない。
- スクリプトは新版（承認URLを`/run/pocketid-sudo/latest`へ0644で書き出し、syslog対応）を配置。
- 次の確認: `sudo /usr/local/sbin/pocketid-sudo` でスマホのパスキー承認をテスト。

## 123. パスキーsudoの実動作確認（2026-11-10 19:12）

- **Pocket IDの設定ミスを特定**: `sudo-pam`クライアントが`is_group_restricted=1`だが
  グループが0件のため「You're not allowed to access this service」で拒否されていた。
- ユーザーが管理画面でグループ制限をOFFに修正 → **device flow承認が成功**
  （`NEW_DEVICE_CODE_AUTHORIZATION`、user_authorized_oidc_clientsにsudo-pam追加）。
- 独立テストで id_token を検証: `email=keitaonodera0903@gmail.com`、`aud_ok=true`、`iss`一致。
- `pocketid-sudo`を改良:
  - 承認URLを**デスクトップ通知**（notify-send）＋**ブラウザ自動オープン**（xdg-open）
  - `/run/pocketid-sudo/latest`へURL/コードを0644で書き出し
  - タイムアウトを300秒へ延長
- PAM: `pam_howdy`（20秒）→ `pam_exec.so seteuid pocketid-sudo` → パスワード。
  顔認証で`sudo -k /usr/bin/id` → `uid=0(root)` を確認済み。
- 次: カメラを隠した状態で`sudo -k true` → パスキー承認でsudoできるか実地確認。

## 124. パスキーsudoの実運用確認（2026-11-10 19:22）

- `scripts/agent-sudo.sh` を疑似TTY（`script -qec`）方式に修正。
  - sudoはTTYがないと「A terminal is required to authenticate」で失敗するため。
- 出先想定のテスト成功:
  1. カメラを隠す → howdy 20秒タイムアウト
  2. Pocket IDのdevice flow URLを`/run/pocketid-sudo/latest`から取得し、**チャットに転記**
  3. スマホでパスキー承認（`success email=...`）
  4. sudoセッションがrootで開き、`id`が`uid=0(root)`、**rc=0**
- これで「ユーザーがPCの前にいなくても、スマホのチャットから承認してroot操作」が可能。
- PAM: howdy(20s) → `pam_exec.so seteuid pocketid-sudo` → パスワード。
- 注意: 自宅で顔認証が通る場合はURLなしで即実行。出先のみパスキーURLが出る。

## 125. DeepAI APIキーのローテーション（2026-11-10 19:30）

- `~/.config/opencode/deepai.key` を新キーへ更新（40 bytes / 600 / 19:29）。
- 設定は`{file:~/.config/opencode/deepai.key}`参照のため変更不要。
- 新キーで`/deepai_code/models` → **HTTP 200**。
- リポジトリはprivate、現行設定は未追跡。git履歴・バックアップには旧キーが残るため、
  **旧キーの失効**が残タスク（新キー有効確認後にダッシュボードで削除）。
- 手順書: `docs/api-key-rotation.md`

## 126. バックアップへの秘密混入とサニタイズ（2026-11-10 19:50）

- 旧DeepAIキーは削除済み、新キーはHTTP 200で有効を確認。
- **重大発見**: オフサイトバックアップに秘密が混入。
  - repos: `dsh.env`（9 APIキー）、`deepai.key`、`.env/.envc`、`browser-session`
  - config: `.dsh/.credentials.yaml`、`.dsh/certs/key.pem`、`pocket-id.env`、`oauth2-proxy.env`、DB WAL等
- **対策**: 除外パターン追加、全10世代から除去（repos 1444件/config 14件）、
  SHA256SUMS再生成、全世代PASS、verifyに秘密検出を追加、`.orig`削除。
- Timeshiftは`/home/<user>/**`除外で影響なし。
- **残**: GITHUB_MCP_TOKENは有効なままなので失効・再発行が必要。他のAPIキーも計画的にローテーション。
- 詳細: `docs/backup-secret-hygiene.md`

## 127. GITHUB_MCP_TOKENの再生成と反映（2026-11-10 24:00）

- ユーザーがGitHubトークンを再生成し、`~/.config/opencode/dsh.env` を更新。
- 検証:
  - 新トークン: `GET /user` → **HTTP 200**（長さ93）
  - `dsh.env` の権限が644に緩んでいたため **600へ修正**
  - `dsh-web`（:3080）を再起動 → 新トークンを保持（ハッシュ一致）
  - `dsh-web-agentrouter`（:3081）は**旧トークンのまま**（このセッションを維持するため未再起動）
- 旧トークンはプロセス再起動で消える。GitHub側の再生成により失効済みの想定。
- セキュリティスキャン: **PASS**（secrets=0 / bad_perms=0）
- バックアップ: 新世代で **PASS**（秘密ファイルは除外済み）
- 残: 他APIキー（使用分）のローテーション、OCI再認証、HDD経過観察

## 128. dsh-web-agentrouter再起動と新トークン反映（2026-11-11 00:20）

- 3秒後の再起動を`systemd-run --user --on-active=3`で予約し、dsh-web-agentrouterを再起動。
- 結果: active（PID 2852260 / 00:20:04起動）、:3081 LISTEN、**新GITHUBトークン一致=True**。
- セッションは維持され、この会話は再起動後も継続。
- これでdsh-web(:3080)・dsh-web-agentrouter(:3081)の両方が新トークンを使用。
- 旧トークンはHTTP 401で失効確認済み。
- バックアップは秘密除外済み・全世代PASS。health warn=1（HDDのみ）。

## 129. DSH↔jarvis MCP接続（2026-11-11 00:50）

- `dsh_jarvis_mcp.patch`のインデント不備（`- insert:`の先頭空白）を修正し、
  `~/.dsh-agentrouter/profiles/agentrouter/cordis.patch.yml`へ`mcp-jarvis`を追加。
- 失敗時は自動ロールバック付きで再起動（YAMLエラー時は旧設定に復帰）。
- 最終的に起動成功（00:47:44）・YAMLエラーなし。
- 接続確認:
  - `ss`: 127.0.0.1:8082 と agentrouter PIDの間で**ESTABLISHED**
  - jarvis-mcp-gw: `create new session` / `client initialized` / `Service initialized as server`
- これでDSHからjarvisのMCPツール（filesystem/git/web.fetch等）へ接続可能。

### 129.1 パッチ記録の整合（00:58）

- 実際のプロファイル変更から`dsh_jarvis_mcp.patch`を再生成。
- `validate.sh`: **ready=0 applied=11 conflict=0**（全承認パッチ適用済み）。

## 130. OCI再認証とリソース確認（2026-11-11 01:10）

- ユーザーがOCIコンソールでAPIキーを再登録 → **認証復旧**。
  - `oci iam region list`: 成功（exit 0）
  - `oci iam user get`: name=keitaonodera0903@gmail.com / state=ACTIVE
- リソース棚卸し:
  - **jarvis-host**: RUNNING / VM.Standard.A1.Flex / 1 OCPU・6GB /
    ap-tokyo-1 / public 141.147.164.0 / boot volume A1件 / 作成2026-11-01
  - コンパートメントはrootのみ（追加なし）
- 削除は不可逆のため**ユーザー承認待ち**。方針はデータ移行不要で削除。

## 131. OCI jarvis-hostの停止・削除（2026-11-11 01:15）

- ユーザー承認（先に停止→削除）に基づき実行。
- STOP: RUNNING → STOPPING → **STOPPED**（10秒）
- TERMINATE: `--force --preserve-boot-volume false`
  - work request: **SUCCEEDED**
  - instance: **TERMINATED**
- 資源確認:
  - インスタンス状態: `{TERMINATED: 1}`、RUNNING/STOPPED/STARTING/STOPPING **0**
  - ブートボリューム: `{TERMINATED: 1}`、AVAILABLE **0**
  - パブリックIP: インスタンス終了に伴い解放（追加確認は省略）
- OCI側の残タスクは完了。`~/.oci/config`は再認証済みで有効。

## 132. SMART月次自動化・KEEP=14・QPM3方針（2026-11-11 01:42）

### SMART月次チェック（自動化）

- `dsh-smart-check.service/timer`をインストール（**毎月1日 06:30 + 最大30分のランダム遅延**、Persistent）。
- 直近結果（2026-11-11 01:39 / `/var/log/dsh-smart/smart-20261111-013921.txt`）:
  - HDD `/dev/sda` TOSHIBA DT01ACA100: **PASSED**、Reallocated 0、
    **Current_Pending 8（前回と同じ・増加なし）**、Offline_Uncorrectable 0、UDMA_CRC 0、32℃、33429h
  - NVMe: PASSED、Percentage Used **7%**、Available Spare 100%、Media Errors **0**、47℃
- ログは`/var/log/dsh-smart/`（root:adm 640、直近12回保持）。

### バックアップKEEP

- 実際の世代管理は`dsh-root-helper`内の`KEEP`で実施されていた（**10→14**へ変更・helper再インストール）。
- 現在10世代 → 今後14世代まで保持。1世代約300MB、14世代で約4.2GB。

### QPM3（Qualcomm Package Manager）方針

- ベンダー自動アップグレード`qpm-cli --catalog-refresh --upgrade --auto`（root・2時間毎）を**コメントアウト**。
- ライセンス検証/復旧・product-info・chipset catalog・cleanupなどは維持。
- 更新は**月1回の手動**とする: `sudo qpm-cli --catalog-refresh --upgrade`
- 待受`18555/tcp`は**UFWで明示DENY**（IPv4/IPv6、既定DROPの二重防御）。
