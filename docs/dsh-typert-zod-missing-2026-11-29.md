---
type: Incident
title: "DSH Web の typert 定義欠落: dsh-web の zod 未宣言と hoist 漏れ"
description: "0.2.3-alpha.3 への全体更新で zod が解決できなくなり、typert contributor の登録が失敗して session/modelCatalog と session/follow の
strict definition が撤回された事象"
tags:
  - dsh
  - incident
  - typert
  - zod
  - npm
generated:
  by: opencode-agent
  at: "2026-11-29T16:20:50+09:00"
verified:
  by: opencode-agent
  at: "2026-11-29T16:42:17+09:00"
status: stable
---

## 症状

DSH Web GUI で次の2つのエラーが表示された。

```text
モデル操作に失敗しました: gateway/definition-unavailable:
typert gateway: session/modelCatalog: its strict definition was
withdrawn and SRC fallback is forbidden

履歴の読み込みに失敗しました:
typert gateway: session/follow: its strict definition was
withdrawn and SRC fallback is forbidden (gateway/definition-unavailable)
```

## 原因

`dsh-web@0.2.3-alpha.3` の `package.json` は `zod` を依存宣言していない。
しかし `lib/typert.host.js` は次の import を行う。

```js
import { z } from 'zod'
```

2026-11-29 の α.3 全体更新により、α.2 ツリーで hoist されていた
`zod@4.6.7` が失われた。他パッケージは各自の `node_modules` に
`zod@4.6.6` を持つが、グローバル prefix には hoist されていない。

結果として typert contributor の登録が失敗し、
`session/modelCatalog` と `session/follow` の strict definition が
提供されない。SRC fallback が禁止されているため、UI は
`gateway/definition-unavailable` を返した。

## 切り分け

journal に決定的な痕跡があった。

```text
11月 29 16:08:42 typert-loader: 1 typert contributor(s) failed to register:
  - @deepseek-ai/dsh-web exports "./typert" but importing
    .../dsh-web/lib/typert.host.js failed:
    Error [ERR_MODULE_NOT_FOUND]: Cannot find package 'zod'
```

- `package.json` の dependencies / devDependencies / peerDependencies /
  optionalDependencies のいずれにも `zod` は無い。
- `require.resolve('zod', { paths: [.../dsh-web/lib] })` は `MODULE_NOT_FOUND`。
- 直接 ESM import は `ERR_MODULE_NOT_FOUND`。
- zod 分布: 稼働ツリー 183 件が `4.6.6`、α.2 退避ツリー 1 件が `4.6.7`。
- `npm ls -g @deepseek-ai/dsh` は `invalid` なし（バージョンドリフトではない）。

## 復旧

```bash
npm install -g zod@4.6.6 --no-fund --no-audit
```

稼働中サービスの応答を切らさないため、再起動は予約した。

```bash
systemd-run --user --on-active=120s \
  --unit=restart-dsh-web-after-zod-20261129 \
  /usr/bin/systemctl --user restart dsh-web dsh-web-agentrouter
```

## 検証

- `require.resolve('zod')` → `~/.npm-global/lib/node_modules/zod/index.cjs`
- `typert.host.js` の直接 ESM import → `OK`
- `npm ls -g @deepseek-ai/dsh` → α.3 で整合、`invalid` なし
- 予約ジョブ → `Result=success` / `ExecMainStatus=0`
- 再起動後 journal → typert 登録失敗・pending・`failed to import` は消滅
- boot issues（`did not activate` 等）→ なし
- zod の hoist バージョン → `4.6.6`

## 残課題

`subagent-codex` と `subagent-claude-code` が α.2 製のままなので、
α.3 ランタイムで incompatible として無効化されている。
今回の typert 定義欠落とは無関係で、恒久対応はプラグイン側の更新待ち。
`node_modules` の直接パッチは行わない。

ユーザー判断（2026-11-29）: 公式プラグインをとりあえず導入したものなので
現状維持でよい。この非互換警告が出ても対応しない。

## 後続事象: sessionController のサービス停止

zod 復旧後、新規セッション作成が次のエラーで失敗した。

```text
gateway/service-unavailable: typert gateway: session/create:
active Service "sessionController" is unavailable
```

journal 16:20:40 に原因があった。

```text
session-controller (@deepseek-ai/dsh-api-session-controller):
Error: cannot get property "storageDomain" without inject
  at ApiSessionList.initialize (.../lib/index.js:2948:33)
```

`ApiSessionList` は `this.ctx.storageDomain.open(...)` を参照するが
`inject` 宣言が無い。`@deepseek-ai/cordis@4.2.0-alpha.2` が未宣言の
プロパティアクセスを拒否するため、サービス自体が起動しなかった。
α.2 版には `storageDomain` 参照が存在しない。registry の最新版は
`0.2.3-alpha.3` で、修正版は未公開だった。

### 誤った試行と修正

`npm install -g @deepseek-ai/dsh@0.2.3-alpha.2` は本体だけを α.2 に下げ、
各プラグインは α.3 のまま残り、混在状態になった（`npm ls` が `invalid`）。
退避済みの `dsh.bak-full-alpha2-20261129-155927` を丸ごと `dsh` へ
復元して解消した。

```bash
BASE=~/.npm-global/lib/node_modules/@deepseek-ai
mv "$BASE/dsh" "$BASE/dsh.bak-mixed-$(date +%Y%m%d-%H%M%S)"
mv "$BASE/dsh.bak-full-alpha2-20261129-155927" "$BASE/dsh"
```

### 復旧後の検証

- `dsh` / `dsh-api-session-controller` ともに `0.2.3-alpha.2`
- `storageDomain` 参照数 → `0`
- 直接 ESM import → `OK`
- 予約再起動 → `Result=success` / `ExecMainStatus=0`
- 再起動後 journal → session-controller エラー・pending・typert 失敗なし

### 残る不整合

トップレベルの `@deepseek-ai/dsh-sdk-client@alpha.3` が α.2 を要求し
`npm ls` は `invalid` を報告するが、Web 起動には影響しない。
subagent プラグインは α.3 のまま incompatible だが、ユーザー判断で
対応不要。α.3 ツリーは `dsh.bak-alpha3-20261129-163739` に退避済み。

## 再発防止

- α.3 系へ更新したら `dsh-web` の typert contributor が import できるか
  直接 ESM import で確認する。
- `zod` がグローバル prefix に hoist されていない場合は
  `npm install -g zod@4.6.6` を更新手順に含める。
- グローバルツリーへ単一の `@deepseek-ai/*` だけを差し替えない
  （既存の事故記録を参照）。
