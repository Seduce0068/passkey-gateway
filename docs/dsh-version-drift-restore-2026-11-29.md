---
type: Incident
title: "DSH Web の全プラグイン未活性化: グローバル依存ツリーのバージョン混在と復旧"
description: "0.2.3-alpha.3 の api-gateway / session-controller が alpha.2 ツリーへ混入し、client-modules と typert-gateway が壊れた事象の原因・切り分け・復旧手順"
tags:
  - dsh
  - incident
  - npm
  - client-modules
  - recovery
generated:
  by: opencode-agent
  at: "2026-11-29T15:50:00+09:00"
verified:
  by: opencode-agent
  at: "2026-11-29T15:50:00+09:00"
status: resolved
---

## 症状

HARNESS Web UI の起動時に「Failed to load plugins」が表示され、必須エントリを含む多数の
プラグインが `pending` になった。代表的なエラーは次の2つ。

```text
@deepseek-ai/dsh-api-job-controller: import failed: client-modules:
require("@deepseek-ai/dsh-api-gateway/client") missed the module table
（… a build-time externals drift, or a dynamic dependency that did not arrive）

@deepseek-ai/dsh-client-ui-layout (required): pending
（waiting for services: theme, locale, shortcuts）
```

## 原因

グローバル導入ツリー（`~/.npm-global/lib/node_modules/@deepseek-ai/dsh`）が
**0.2.3-alpha.2 のまま、一部パッケージだけ 0.2.3-alpha.3 に差し替わっていた**。
2026-11-29 15:09 に `dsh-api-gateway` と `dsh-api-session-controller` が alpha.3 へ更新され、
alpha.2 の元ディレクトリは同階層へ `.bak-20261129-150908` として退避されていた。

ホスト側の実際の失敗は journal に明示されていた。

```text
typert-gateway (@deepseek-ai/dsh-api-gateway): failed to import:
  import { hasPlainPrototype } from "@deepseek-ai/dsh-util-values";
SyntaxError: The requested module '@deepseek-ai/dsh-util-values'
  does not provide an export named 'hasPlainPrototype'
```

alpha.3 の gateway は alpha.3 の `dsh-util-values` を前提とするが、ツリー内は alpha.2 のままなので
ESM 解決に失敗する。その結果:

1. `typert-gateway` サービスが登録されない。
2. `typertGateway` を inject する `api-remotes` が pending になり、`remote` 不在。
3. `remote` を待つクライアント系プラグイン（locale 経由でほぼ全 UI）が連鎖的に pending。
4. gateway のクライアントバンドルも boot graph に materialize されず、
   `require("@deepseek-ai/dsh-api-gateway/client")` が module table を外れる。

`dsh` 本体も alpha.3 の session-controller を「dsh 0.2.3-alpha.2 と非互換」として無効化していた。

## 切り分け

- `npm ls` で `invalid:` / `deduped invalid:` が gateway と session-controller に集中。
- `node_modules/@deepseek-ai/*/package.json` のバージョン分布が
  `0.2.3-alpha.2` 338 件に対し `0.2.3-alpha.3` 2 件。
- `.bak-20261129-150908` の存在が部分差し替えの証拠。
- 退避ディレクトリ側との差分は gateway クライアントの再生成物
  （`lib/client.browser.js` が 53 KB → 66 KB）で、クライアント externals が変化していた。

## 復旧

```bash
BASE=~/.npm-global/lib/node_modules/@deepseek-ai
mv "$BASE/dsh" "$BASE/dsh.bak-rc5-$(date +%Y%m%d-%H%M%S)"
npm install -g @deepseek-ai/dsh@0.2.3-alpha.2 --no-fund --no-audit
systemctl --user restart dsh-web dsh-web-agentrouter
```

別ポート（3099）での事前起動確認を経てから本番サービスを再起動した。
復旧後の boot ログは「2 entries did not activate」のみで、必須エントリの pending は解消した。

## 残課題

`@klarkxy/dsh-git-commit@0.3.11` と `@klarkxy/dsh-current-title@0.3.11` は
`cannot get property "root" without inject` で活性化に失敗する。
cordis 4.2.0-alpha.x で `ctx.root` の参照条件が変わったことによるもので、
混入前（15:12 時点）から同一エラーが出ていた既存の非互換である。本体の起動には影響しない。
恒久対応はプラグイン側の更新待ちで、`node_modules` の直接パッチは行わない。

## 再発防止

- グローバルツリーへ単一パッケージだけを上書きしない。更新は必ず
  `npm install -g @deepseek-ai/dsh@<version>` の全体再導入で行う。
- ローカルビルド（`.scratch/dsh-source` など）を試す場合は `--prefix` で別ツリーへ入れ、
  稼働中のグローバルツリーを共有しない。
- 復旧時は `npm ls` の `invalid` と、`@deepseek-ai/*/package.json` のバージョン分布を確認する。
- 2026-11-29 15:38 に rc.5 へ全体を戻す試行があったが、プロファイル側の alpha.2 プラグインが
  「incompatible」で十数個無効化されるため、本プロファイルの正しい組み合わせは alpha.2 である。
