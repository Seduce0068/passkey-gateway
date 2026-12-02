# DSHパスキー認証 — 導入準備

**2026-12-02 に本番切り替え済み。** 公開は `https://app.serpent.pp.ua/`（DSH）・`https://id.serpent.pp.ua/`（Pocket ID）・
`https://code.serpent.pp.ua/`（opencode）の **3 ホスト**で、Cloudflare Tunnel 経由。
Tailscale は撤去済み（`ts.net` 参照は稼働設定から 0 件）。

現行構成の要点:

| 層 | 実体 | 待受 |
| --- | --- | --- |
| 入口 Caddy | `login-entry/Caddyfile.login` | `14443`（id）/ `14445`（app）/ `14446`（code）/ `14490`（health） |
| ゲート Caddy | `trial/caddy/Caddyfile.gate` | `127.0.0.1:18889` / `14491`（health） |
| 認証 | oauth2-proxy（agent） | `127.0.0.1:14181` |
| IdP | Pocket ID v2.19.3 | `127.0.0.1:14111` |
| DSH | `dsh-web-agentrouter` | `127.0.0.1:3081` |
| opencode ゲート | `login-entry/Caddyfile.login` | `127.0.0.1:14446` → `:14183` → `:49374` |
| 公開 | cloudflared（4 接続） | 外向きのみ（app / id / code の 3 ホスト） |

- ホスト名の正: `site.env`（全スタックが参照）。初回は `cp site.env.example site.env`、
  `ln -s ../site.env trial/.env` と `ln -s ../site.env register/.env` を作る
- 設定変更は `scripts/gate-reload.sh`（無停止 reload）。`docker compose up -d` は
  イメージ・環境変数の更新時のみ使い、その間は約 8 秒の停止を許容する
- 退役: `:18888`（/trial）・`:18890`（443 web）・`:18891`（opencode）・DSH 3080
- 現行構成の 1 ページ要約: `docs/CURRENT-STATE.md`
- ワンコマンド診断: `scripts/doctor.sh`
- 詳細は `docs/` と Policy_discussion_casualconversation の `reports/2026-12-02-dsh-tailscale-exit-design.md`

前の「10項目PASS」は簡易疎通だけでした。認証済みのDSH、パスキー本人確認、PC／Galaxyでの動作が完成したという意味ではありません。準備物を再点検し、以下を修正しています。

## 修正したもの

- `host`ネットワークを廃止。外向き通信のない専用Dockerネットワーク、非root、read-only、capability削除で試験する。
- **試験用ポートはホストへ公開しない。** UDP actorもホストから隔離し、試験はその内部で行う。
- イメージは取得済みのバージョン＋ダイジェストへ固定。テスト時に自動pullしない。
- 鍵生成は0600・排他的な新規作成。既存鍵を再生成せず、空ファイル、シンボリックリンク、危険な権限、鍵なしの既存DBを拒否する。
- 毎回独立したプロジェクトと使い捨てDBを作る。既存のステージング／DSHを停止・削除しない。
- 静的検証失敗で起動しない。失敗を非0の終了コードへ反映し、生ログ・Cookie・state・復旧コードを報告に出さない。
- 認証前のAPI／WebSocket、新しいCookieやヘッダの偽装、認証サービス停止時の拒否を追加試験する。
- 模擬転送で `/agent/` のprefixを剥がし、Host／queryを保持する。**模擬転送の成功は実認証成功とは別に表示する。**

## 使うソフト

取得済み: Pocket ID 2.19.2、OAuth2 Proxy 7.15.6、Caddy 2.11.9。ダイジェストは[試験構成](</home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/compose.staging.yaml>)で固定しています。新しい配布版への更新はこの試験では行いません。

DSH標準の起動トークン＋署名Cookie認証を残し、その手前にパスキー認証を追加する案です。手動改造で既存認証を無効化しません。

## 検証範囲

- 鍵生成の回帰試験: **8項目成功**（新規生成、鍵長・0600、再実行の保持、空ファイル、既存DB、シンボリックリンク、危険な権限、秘密非表示）。
- ゲートの最新結果: **36項目成功・失敗0**。[検証ログ](</home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/verification-log.txt>)はローカル模擬試験であり、実パスキーの成功ではありません。認証拒否が相対リダイレクトのパス条件誤解釈で素通りする不備も修正して、再試験済みです。
- 検証用コンテナと専用ネットワークは削除済み。元のコンテナ、DSH応答、Serveマッピングを前後比較し、変わっていないことを確認しました。
- 本番ドラフトはダミー値での構文変換まで確認。TLSファイルの検証や実際のサーバー起動は行っていません。
- 本番の証明書・LAN DNS・本物のOIDC callback・実パスキー・認証済みDSH・Edge／PWA・認証済みWebSocket／ストリーミングは未確認。

## 再実行

```bash
# 作業ディレクトリはワークスペースのルート
PYTHONDONTWRITEBYTECODE=1 python3 passkey-gateway/scripts/test_staging_env.py
（`verify_staging.py` は 2026-12-02 に退役。現行は `scripts/verify-all.sh` と `scripts/health-report.sh` を使う）
  --output /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/verification-log.txt
```

検証は自分の専用プロジェクトだけを起動・停止します。元の実値ファイルとDBは再利用しません。`--keep`は廃止しました。失敗時に清掃できなかった専用資材は0700領域へ保護して残し、無条件に消しません。

**試験DBへ実アカウントや本番パスキーを登録しないでください。** 最終HTTPSホスト名を決めて、専用の登録環境を承認・準備してから本人が登録します。

## 切り替え前の検討記録（2026-12-02 以前・履歴）

以下は当時の検討項目。現行は app / id / code の 3 ホスト構成で、8443 共有案は**採用していない**。

1. LANで使うDNSの所在・対象端末と、Android／EdgeのDNS経路。
2. 専用ログインホスト名を用意するか、同一ホスト8443のCookie共有を受け入れて対策するか。
3. DSH CookieのSecure属性と、別プロファイル間のCookie名／署名の整合。
4. 許可ユーザー、予備鍵、独立した管理端末、証明書更新、正確なロールバック。

[未決事項](</home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/open-questions.md>)、[登録・復旧](</home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/passkey-enrollment.md>)、[切り替え条件](</home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/cutover.md>)、[戻し方の設計](</home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/docs/rollback.md>)を訂正済みです。

[本番ドラフト](</home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/caddy/Caddyfile.production.draft>)は**そのまま起動できる最終設定ではありません**。`/agent`転送・HTTPS情報の扱いは修正しましたが、上の選択と実認証試験が完了するまで切り替えません。

## 共有しないもの

実値の環境ファイル、暗号鍵、クライアント秘密、DBとそのバックアップ、Cookie、起動トークン、短命の復旧URL、試験一時領域を共有しないでください。Gitの除外設定だけでは保護になりません。共有対象はこの説明・公開テンプレート・秘密を含まない検証要約に限定します。
