# DSH session-controller 破損復旧 (2026-11-20)

## 症候

- `:8445` の DSH Web GUI がエラーで開けない。
- `dsh-web-agentrouter.service` は `active (running)` だが、起動ログに以下が出力されていた。

```text
dsh: warning: 2 entries did not activate
session-controller (@deepseek-ai/dsh-api-session-controller): failed to import: SyntaxError: Invalid or unexpected token
ui-deliverables (@deepseek-ai/dsh-client-ui-deliverables): pending (waiting for service: sessionController)
```

## 原因

21:28〜21:33 に別プロセスがコアモジュール
`@deepseek-ai/dsh-api-session-controller` (v0.2.2-rc.5) の `src/` を直接改変し、
`tsdown` で再ビルドしていた。その結果 `lib/` が正規の 4 ファイル構成から
18 ファイル構成に変わり、以下の 3 ファイルに `@Remote` デコレータ構文が
未トランスパイルのまま残って Node の構文エラーとなった。

- `lib/index.js`
- `lib/file-references.js`
- `lib/skill-catalog.js`

21:33:10 に `systemctl --user restart dsh-web-agentrouter` が実行されたことで
破損した `lib/` が読み込まれ、`sessionController` が活性化せず UI が待機状態になった。

## 対応

1. 破損状態を `/tmp/dsh-session-controller-broken-20261120-214417/` へ退避。
2. `/tmp/restorepkg/package`（同一バージョンの正規ビルド）から `lib/` と `src/` を復元。
3. 作業残骸の `tsdown.config.ts` と `dist/` を退避先へ移し、パッケージを清浄化。
4. `systemctl --user restart dsh-web-agentrouter` を実行。

## 検証結果

| 項目 | 結果 |
| --- | --- |
| `node --check` (全 `lib/*.js`) | OK |
| 直接 `import('.../lib/index.js')` | OK |
| 再起動後の warning / failed to import | なし |
| `http://127.0.0.1:3080/` | 401 (認証要求・正常) |
| `http://127.0.0.1:3081/` | 401 (認証要求・正常) |
| `https://<host>:8445/` (ホスト名) | 302 → `/oauth2/sign_in` |
| 証明書検証 (`-k` なし) | OK (有効期限 70 日) |
| `health-report.sh` | fail=0 / warn=6 |

`warn=6` は今回の障害と無関係な既存項目
(journal 4G、backup verify 9 日前、SMART alerts、reboot pending など)。

補足: `https://100.117.19.54:8445/` のように IP 直接指定すると SNI 不一致で
`tlsv1 alert internal error` になる。実利用どおりホスト名でアクセスすること。

## 注意

21:28〜21:33 の改変（セッション一覧／ウィンドウの first-paint キャッシュ追加）は
復元により失われた。内容は退避先の `src/` に残っているため、再適用する場合は
そこから差分を取り出すこと。コアモジュールを直接書き換えて再ビルドすると
今回と同じ障害が再発するため、避けること。

## 再発 (2026-11-21 01:05)

前回復元後、21:58 に別プロセスが `lib/client.js` を再ビルドしていた。
正規ビルドは単一のバンドル済み CommonJS（import 0 個・94,693 バイト）だが、
再ビルド版は外部 import 9 個を含む非バンドル ESM（118,214 バイト）で、
正規ビルドと 3,189 行の差分があった。GUI 側モジュール解決エラーの原因として
疑わしいため、バックアップ (`/tmp/dsh-clientjs-modified-20261121-010546.js`) を
取得のうえ正規ビルドへ戻し、`dsh-web-agentrouter` を再起動した。

検証: `node --check` OK、直接 import OK、起動後 warning なし、
`https://<host>:8445/` 302、`http://127.0.0.1:3081/sw.js` 200。

なお今回の調査で見つかった以下は障害とは無関係。

- `dsh-passkey-stack.service` は 11/16 18:16 から failed（user unit は disabled、
  ゲート本体は別プロセスで稼働中で `:8445` は 302 応答）。
- `jarvis-event` の `OpenCode session creation failed (401 Unauthorized)` は
  HomeAssistant の `state_changed` 処理経路で、DSH Web GUI とは無関係。
