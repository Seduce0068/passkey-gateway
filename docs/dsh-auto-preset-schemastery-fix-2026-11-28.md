---
type: incident-report
title: dsh-auto-preset プラグインが schemastery 未解決で活性化しなかった問題
description: link バンドルの依存解決漏れにより auto-preset が import 失敗した障害の調査と修正
tags: [dsh, plugin, bundle, schemastery]
status: stable
generated: 2026-11-28T20:24:00+09:00
verified:
  - at: 2026-11-28T20:24:00+09:00
    level: verified
---

## 症状

`dsh-web-agentrouter` 起動時に以下が出る。

```text
dsh: warning: 1 entry did not activate
auto-preset (@local/dsh-auto-preset): failed to import:
Error [ERR_MODULE_NOT_FOUND]: Cannot find package '@deepseek-ai/schemastery'
imported from /home/<user>/document/deepseek-harness/default-workspace/dsh-auto-preset/index.js
```

## 原因

- `~/.dsh/profiles/web/package.json` で
  `@local/dsh-auto-preset` は
  `link:/home/<user>/document/deepseek-harness/default-workspace/dsh-auto-preset`。
- `index.js` は `import z from '@deepseek-ai/schemastery'` を使う（Config スキーマ定義）。
- しかし link 先のプラグイン配下に `node_modules` が無く、
  workspace 直下にも `@deepseek-ai/schemastery` は無い。
- Node は symlink の実体パス（workspace 配下）から import を解決するため、
  profile の `node_modules`（`~/.dsh/profiles/web/node_modules/@deepseek-ai/schemastery`）は見えない。

AGENTS.md の「link バンドルは依存が解決されないことがある」の典型的なケース。

## 修正

既存の `dsh-ntfy-notify` と同じ方式で、プラグイン配下に `node_modules` の symlink を追加。

```bash
ln -s /home/<user>/.npm-global/lib/node_modules/@deepseek-ai/dsh/node_modules \
  /home/<user>/document/deepseek-harness/default-workspace/dsh-auto-preset/node_modules
```

`package.json` の `dependencies` は空のまま（`dsh-ntfy-notify` も同様）。

## 検証

| 項目 | 結果 |
| --- | --- |
| `import('@deepseek-ai/schemastery')` | OK |
| `import('./index.js')`（`inject=['agentPresets']`） | OK |
| `dsh --profile web --dump-config` | exit 0、`auto-preset` が設定に存在 |
| サービス再起動 | 20:25:23 JST に予約（`systemd-run --on-active=120s`） |

再起動後のログで `did not activate` が消えたことを確認する。

## 補足

- Config schema に schemastery を使う link バンドルは、profile 配下へ実体配置するか、
  プラグイン配下に `node_modules` symlink を置く必要がある。
- このセッションが動くサービスを即時再起動するとレスポンスが切れるため、
  `systemd-run --user --on-active=120s` で予約してから回答を出す（AGENTS.md 記載どおり）。
