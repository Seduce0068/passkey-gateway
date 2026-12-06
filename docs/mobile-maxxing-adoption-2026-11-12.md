# dsh-mobile-maxxing 導入（2026-11-12）

スマホ（Galaxy S26 Ultra / Edge Android）の DSH 体験を、PWA + モバイル UI + 端末別設定へ寄せた記録。
接続・認証（Tailscale / パスキーゲート / 同一性 Cookie）は**変更していない**。

## 結論

- 対象はスマホが実際に見ている **agentrouter プロファイル**（`https://<host>:8445/`、`DSH_HOME=/home/<user>/.dsh-agentrouter`）。
- `dsh-mobile-maxxing` 1.0.6 と `dsh-ntfy-notify`（承認待ち担当）を導入。
- プロファイルは稼働中プロセスが inotify で監視しているため、**再起動なしでホットリロードされた**（下記検証）。
- 通知が動いていなかった原因は、`dsh-ntfy-notify` が `web` プロファイル（`:3080`）にしか入っておらず、
  スマホの `agentrouter`（`:3081`）側には通知プラグインが無かったこと。

## 変更内容

| 対象 | 内容 |
| --- | --- |
| agentrouter プロファイル | `dsh-mobile-maxxing@1.0.6` を追加、bundle 登録済み |
| 同上 | `dsh-ntfy-notify`（`link:/home/<user>/.dsh/plugins/dsh-ntfy-notify`）を追加、bundle 登録済み |
| `cordis.patch.yml` | 末尾に `ntfy-notify` 行（承認待ちのみ通知）を追加 |
| `scripts/backup-offsite.sh` | `~/.dsh-agentrouter/dsh-mobile-maxxing` をバックアップ対象へ追加 |
| web プロファイル | **未変更**（PC 側の ntfy / web-ui-notify はそのまま） |

インストールした tarball は `/tmp` ではなく永続パスへ置いた（/tmp は再起動で消えるため）:

```text
~/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.6.tgz
sha256: bcede97dca44fd5c03df406a5f622dfb2ae63aa4561792ccc6993139fb8ee248
profile 依存: "dsh-mobile-maxxing": "file:/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.6.tgz"
```

補足: pnpm が GitHub Releases を直接取得すると TLS エラー
（`ERR_PNPM_PACKAGE_MANAGER_ADD_RESOLVE_TARBALL ... InvalidContentType`）になったため、
`curl -L` で取得した tarball を `file:` 指定で追加した。

## バックアップ（ロールバック用）

変更前のプロファイル一式（`passkey-gateway/backup/profiles-agentrouter-20261112/`）:

- `package.json`（sha256 `fe8c9218…`）
- `pnpm-lock.yaml`（sha256 `d7e48093…`）
- `cordis.patch.yml`（sha256 `7bdd636b…`）

## 検証（実測）

### 1. 一時インスタンスでの事前検証（本体を止めずに）

`DSH_HOME` を `/tmp` にコピーし、別ポート（:3099 / :3098）で起動して確認。

| 確認 | 結果 |
| --- | --- |
| `/sw.js` | 200, 15,651B, `text/javascript`, `service-worker-allowed: /` |
| `/dsh-mobile-maxxing.webmanifest` | 200, 1,589B, `display: standalone`, `lang: ja`, icons 5 / screenshots 2 |
| `/pwa/icon-192.png` | 200, 4,695B, `image/png` |
| index HTML | `<!--dsh-mobile-maxxing-->` と device-mode スクリプトが注入されている |
| boot graph | `dsh-mobile-maxxing` entry あり、`plugins/??dsh-mobile-maxxing/client.js` は 200 / 814,678B |
| `POST /api/ntfy-notify/presence` | 204（ntfy ホスト側ロード確認） |
| `/api/dsh-mobile-maxxing/push/preview` | Cookie あり 200 / なし 401（認証ガード確認） |
| `dsh --profile agentrouter --dump-config` | exit 0（合成エラーなし） |

### 2. 本番（稼働中プロセス）への反映

- プロセス: PID 2879585（2026-11-11 00:47 起動、**再起動していない**）
- 同じ PID が `/sw.js`・manifest・`/pwa/*`・`/api/ntfy-notify/presence` を返すことを確認
- `/proc/2879585/fdinfo/*` の inotify watch が
  `profiles/agentrouter/package.json` と `cordis.patch.yml` の inode を監視していることを確認
  → CLI からの bundle 追加と patch 編集はホットリロードされる
- ただし `node_modules/dsh-mobile-maxxing` 自体は watch 対象外なので、
  **プラグイン更新時は bundle 名を変えるか再起動**が必要（次回更新時の注意）

## 通知の設計（重複なし）

| イベント | 担当 | 備考 |
| --- | --- | --- |
| ターン完了 | `dsh-mobile-maxxing` の Web Push | 既定 `onlyMobileTurns: true` = スマホ起点のターンのみ |
| 質問待ち | `dsh-mobile-maxxing` の Web Push | 前面ならアプリ内バナー、背面なら Push |
| 承認待ち | `dsh-ntfy-notify` | 他イベントは `false` に設定済み |

Android 実機の Web Push 受信はプラグイン側でも未確認のまま。
動かない場合の切替は `cordis.patch.yml` の `notifyQuestion` / `notifyTurnComplete` を `true` に
（ホットリロードで反映、再起動不要）。PC 起点ターンも通知したい場合はスマホの
「設定 → モバイル」で該当トグルを ON（または profile の `notifications.onlyMobileTurns: false`）。

## スマホ側の手順

1. `https://<host>:8445/` を再読み込み（PWA は閉じて開き直し。SW は有効化に2回目の読み込みが要る場合あり）
2. 設定 → モバイル → 通知を有効化 → ブラウザ/OS の許可 → テスト通知
3. ホーム画面アプリのアイコン・名前が変わらない場合は、ホーム画面から削除して再インストール
4. ntfy 側（承認待ち）: Termux の `ntfy subscribe <topic>` か ntfy アプリの購読が生きているか確認

## ロールバック

```sh
# 1. プロファイルを元に戻す
cp passkey-gateway/backup/profiles-agentrouter-20261112/{package.json,pnpm-lock.yaml,cordis.patch.yml} \
   ~/.dsh-agentrouter/profiles/agentrouter/
# 2. 依存を戻す（package.json に合わせて再インストール）
cd ~/.dsh-agentrouter/profiles/agentrouter && pnpm install
# 3. 反映（ホットリロードが効かない場合のみ）
systemctl --user restart dsh-web-agentrouter.service
```

## 注意

- ゲート・パスキー・DSH 起動トークン Cookie・SameSite=Lax パッチは**未変更**。
  SW は `response.ok && type === "basic"` のみキャッシュし `/api` は素通し、ゲート切れの 302 はキャッシュしない。
- `cordis.patch.yml` は GUI の設定保存でも書き換わる（同日 23:36 に `logfare` プロバイダが追記された）。
  末尾の ntfy ブロックが消えた場合は再追記する。
- `~/.dsh-agentrouter/dsh-mobile-maxxing/push.json`（VAPID 鍵・購読, 0600）が新たに生成される。
  バックアップ対象へ追加済み（次回 04:00 のバックアップから含まれる）。
- プラグインの更新は `file:` 固定のため自動では入らない。
  新 tarball を `~/.dsh/plugins/artifacts/` に置いて `dsh plugin --profile agentrouter add file:…` で更新する。

## 追記: バックグラウンド通知が届かない問題の修正（2026-11-15）

### 症状

PWA が前面にある間は通知が出るが、背面・終了時には OS 通知が届かない。

### 根本原因

スマホから送信したターンの `turn/end` で `fromPhone` が常に `false` のままだった。
`user/message` イベントの `source.rpcId` がクライアントの `requestId` と一致せず、
`mobileSends` のルックアップが常に失敗していた。`onlyMobileTurns: true` と組み合わさり、
ホストが Web Push をスキップしていた。

### 修正（`notify/host.js`）

1. `mobile-send` 呼び出しをセッション単位でも記録（`mobileSessions` Map）。
2. `user/message` 到達時に rpcId が一致しなくても、そのセッションに最近の phone 送信があれば
   `fromPhone=true` に倒すフォールバックを追加。
3. **バックグラウンド Push のスキップゲートを撤去**（`if (copy.onlyMobileTurns && !fromPhone) return;`）。
   購読が存在する origin には必ず Push を送る。前面ページは ACK で抑制される。

### 検証

- デバッグログで `user/message` の `source` 形式を確認（goal メッセージでは `kind="goal"` で
  rpcId undefined、これは想定どおり）。
- 修正後、サービスは active、`/sw.js`・manifest 200、syntax OK。
- 実機のバックグラウンド通知はスマホからの実送信で最終確認が必要（ユーザー側でテスト）。

### 注意

- 修正は `node_modules`（tarball 由来）にのみ適用。プロファイル再インストール時は再適用が必要。
- 原本 tarball は `/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.6.tgz`。

## 追記: Web Push が実機で届かないため ntfy へ切替（2026-11-15）

### 症状

`/push/test` はホスト→FCM 201 成功だが、スマホに OS 通知が届かない（Edge Beta / Android）。

### 対応

- ntfy の `notifyQuestion` / `notifyTurnComplete` を `true` に変更（承認待ちに加え、質問待ち・ターン完了も ntfy で通知）。
- Web Push 側はそのまま残す（前面のアプリ内バナー + ACK 抑制は維持。背面では ntfy がカバー）。
- 両方が届くようになった場合は ntfy の `notifyQuestion` / `notifyTurnComplete` を `false` に戻して Web Push に一本化。

## 追記: v1.0.9 への更新（2026-11-20）

### 内容

- `1.0.6` → `1.0.9` へ更新（上流 [v1.0.9](https://github.com/kuraneko1/dsh-mobile-maxxing/releases/tag/v1.0.9)、2026-11-18 公開）。
  DSH `0.2.2-rc.4` 対応、描画軽量化、横断バグ修正を含む。稼働中の DSH は `0.2.2-rc.5`。
- 新 tarball: `/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.9.tgz`
  （sha256 `74153369b243d4f1952317b8e31ee845df03d77e913922b6680ee337058aebfd`、リリースの `SHA256SUMS` と一致）。
- プロファイル依存を `file:` で差し替え（`dsh plugin --profile agentrouter add file:…`）。
  `pnpm-lock.yaml` も 1.0.9 に更新。`cordis.patch.yml` は未変更。

### ローカル修正の扱い

- 1.0.6 に手で当てていた `notify/host.js` の PR #150 相当の修正
  （`agents.roots()` 廃止に伴う root 判定）は v1.0.9 に上流反映済み（`isRootSession()`）。
  再適用は不要で、更新によりローカル差分は解消された。
- 旧ファイルは `/home/<user>/.dsh-agentrouter/backups/manual-20261120-mobile-maxxing-109/` に退避。

### 検証

- `dsh --profile agentrouter --dump-config`: exit 0、プラグイン参照 3 件を確認。
- 設定エクスポート `dsh-config-export` の `package.json` を同期し、
  `bash tools/check-config.sh` 成功・gitleaks 異常なし・コミット/push 済み。
- 更新時点で稼働中プロセスは旧 SW（約 15.6KB）を配信しており、
  新 SW（22,783B）反映には再起動が必要。

### 再起動とスマホ側の操作

- この更新作業を行ったセッション自身が `dsh-web-agentrouter.service` 上で動作するため、
  即時再起動するとセッションが切れる。作業完了後に遅延再起動を予約する。
- 再起動後、スマホの PWA を閉じて開き直す（SW 更新は 2 回目の読み込みで有効になる場合あり）。
- 通知設定は現状 `notifyQuestion: false` / `notifyTurnComplete: false`（`cordis.patch.yml` 実値）。

### ロールバック

```sh
cd ~/.dsh-agentrouter/profiles/agentrouter
dsh plugin --profile agentrouter add file:/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.6.tgz
systemctl --user restart dsh-web-agentrouter.service
```

## 追記: ローカル改造版 1.0.9-local.1（2026-11-20）

上流 v1.0.9 をベースに、スマホ運用で発生した2点を修正したカスタムビルド。

### 変更内容

1. **稼働中セッションのアニメーションを無効化可能に**
   - 設定 → モバイル → 「表示」にチェックボックス「稼働中セッションのアニメーションを無効化」を追加。
   - 選択は `localStorage` の `dsh-mobile-maxxing:running-anim = "none"` に保存（端末・ブラウザ単位）。
   - 既存の `data-rdsh-anim="none"`（静止ステータス表示）を再利用するため、プロファイル設定や上流コードの
     `runningAnimation` は変更しない。未設定時は従来どおりプロファイル設定に従う。
2. **セッション一覧スクロール中の長押しメニュー誤発動を修正**
   - 原因: ネイティブスクロール開始時にブラウザが発行する `pointercancel` で長押しタイマーが解除されず、
     480ms 後にセッション行のアクションメニューが開いていた。
   - `pointercancel` でタイマーと候補を破棄。加えてスクロール対象が候補行を含む場合は
     capture phase の `scroll` リスナーでも破棄（`pointercancel` を出さないエンジン向け）。
   - ブラウザ標準のコンテキストメニューが勝った場合も自前メニューを続行しない。
   - 指を動かさない本来の長押し（480ms）は従来どおり動作。

### 成果物と検証

- ソース: `/home/<user>/document/deepseek-harness/default-workspace/.scratch/dsh-mobile-maxxing`
  （ローカルコミット `901055b`、上流 `origin/main` は v1.0.9 のまま、push はしない）。
- tarball: `/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.9-local.1.tgz`
  （sha256 `5c113e30204d2ae749e9566b7bf7b03c2a7b3654b25fe2d3a25a07739d5a3f4c`）。
- `npm test`: 866 tests / 851 pass / 0 fail / 15 skip。
  `npm run check:locale:generated`: OK。`dsh --profile agentrouter --dump-config`: exit 0。
- 設定エクスポート同期済み（`dsh-config-export` コミット `f677d88`、push 済み）。
- 旧版退避: `/home/<user>/.dsh-agentrouter/backups/manual-20261120-mobile-maxxing-local1/`。

### 反映とロールバック

プラグイン本体は `file:` 固定のため、再起動後に PWA を開き直す（SW の更新は2回目の読み込みで有効な場合あり）。
元の v1.0.9 に戻す場合は次を実行する。

```sh
cd ~/.dsh-agentrouter/profiles/agentrouter
dsh plugin --profile agentrouter add file:/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.9.tgz
systemctl --user restart dsh-web-agentrouter.service
```

## 追記: ローカル改造版 1.0.9-local2（2026-11-21）

### 変更内容

セッション一覧の「セッションをさらに表示」を1回押すと、設定した件数まで一括で表示する。初期表示は20件のまま変えない。2回目以降の押下は20件ずつ追加する。

- 設定 → モバイル → 「表示」に「1回で表示するセッション数」を追加した。範囲は20〜1000、既定値は150。
- 設定は `localStorage` の `dsh-mobile-maxxing:session-more-limit` に保存する。この端末のブラウザだけに適用される。
- 数値入力はフォーカスが外れた時点で範囲内に丸めて保存する。入力中にエラーを表示しない。
- 未設定のときは既定値150を使う。`0` や空文字は範囲内に丸めず、既定値に戻す。

### 成果物と検証

- ソース: `/home/<user>/document/deepseek-harness/default-workspace/.scratch/dsh-mobile-maxxing`
  （ローカルコミット `0a6b7fb`、上流 `origin/main` は v1.0.9 のまま、push はしない）。
- tarball: `/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.9-local2.tgz`
  （sha256 `3a0e307d788dfcd1361b906e0d4cc0643a751126d5225fd15ffe779d184ee259`）。
- `npm test`: 869 tests / 866 pass / 0 fail / 3 skip。`npm run check:locale:generated`: OK。
  `dsh --profile agentrouter --dump-config`: exit 0。
- 設定エクスポート同期済み（`dsh-config-export` コミット `e0ce7c9`、push 済み）。
- 旧版の退避: `/home/<user>/.dsh-agentrouter/backups/manual-20261121-mobile-maxxing-local2/`。

### バージョン表記

前回の `1.0.9-local.1` は `package.json` のバージョンを書き換えていたため、配布物のバージョンを照合する4件のテストが失敗した。今回は `package.json` を `1.0.9`
に戻し、ローカルビルドは tarball のファイル名だけで識別する。上流の `dsh-mobile-maxxing-1.0.9.tgz`（sha256 `74153369…8ebfd`）は上書きしていない。

### 反映とロールバック

再起動後、PWA を閉じて開き直す。1.0.9-local.1 に戻す場合は次のコマンドを実行する。

```sh
cd ~/.dsh-agentrouter/profiles/agentrouter
dsh plugin --profile agentrouter add file:/home/<user>/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.9-local.1.tgz
systemctl --user restart dsh-web-agentrouter.service
```
