---
type: Reference
title: "DSH sessionQuery バージョン不整合によるセッション作成失敗 (2026-11-28)"
description: "旧プラグインが session-query-sqlite 0.2.1-alpha.2 を引き込み、sessionController が待機状態になった障害の記録"
tags:
  - dsh
  - session-controller
  - plugin-version
---

## 症候

DSH Web GUI (`:8445`) で新しいセッションを作成すると、次のエラーが出る。

```text
gateway/service-unavailable: typert gateway: session/create:
active Service "sessionController" is unavailable
```

`dsh-web-agentrouter.service` は `active (running)` だが、起動ログに
`dsh: warning: 6 entries did not activate` が出力されていた。

## 原因

`sessionController` 自体の破損ではなく、依存サービス `sessionQuery` が
未提供だった。活性化ログの連鎖は次のとおり。

```text
session-controller (@deepseek-ai/dsh-api-session-controller):
  pending (waiting for service: sessionQuery)
ui-deliverables: pending (waiting for services: sessionQuery, sessionController)
cot-translation: pending (waiting for service: sessionController)
```

時刻線（2026-11-28 JST）:

1. 16:17 `dsh-mobile-maxxing-1.0.9-local2.tgz` が plugins/artifacts へ配置。
2. 16:18 `profiles/web/pnpm-lock.yaml` が更新され、
   `@deepseek-ai/dsh-experimental-session-search@0.2.1-alpha.2` と
   `@deepseek-ai/dsh-session-query-sqlite@0.2.1-alpha.2` が混入。
3. 16:25:31 `dsh-web-agentrouter.service` が再起動。
4. dsh 0.2.2-rc.5 が上記プラグインを非互換として無効化
   (`Exact-version exemption: not active`) → `sessionQuery` 消失 →
   `sessionController` pending → `session/create` が service-unavailable。

`pnpm why @deepseek-ai/dsh-session-query-sqlite` の実行結果:

```text
@deepseek-ai/dsh-session-query-sqlite@0.2.1-alpha.2
└─┬ @deepseek-ai/dsh-experimental-session-search@0.2.1-alpha.2
  └── dsh-profile-web (dependencies)
```

## 対処

`package.json` と `pnpm-lock.yaml` を
`*.bak-sessionquery-20261128-164837` へ退避した上で、依存を揃えた。

```bash
dsh plugin --profile web add \
  @deepseek-ai/dsh-experimental-session-search@0.2.2-rc.5
```

`dsh plugin add <pkg> --profile web` の順序では
`error: required option '--profile <name>' not specified` になる。
`--profile` は `add` より前に置くこと。

## 検証

| 項目 | 結果 |
| --- | --- |
| `pnpm why @deepseek-ai/dsh-session-query-sqlite` | 0.2.2-rc.5 |
| `pnpm peers check` | session 系の conflicting peer なし（他プラグインの既存警告は残る） |
| `DSH_HOME=~/.dsh dsh --profile web --dump-config` | `did not activate` / `incompatible` 警告なし |

再起動はこのセッションの応答を切らないため、
`systemd-run --user --on-active=120s` で 16:51:05 JST に予約した。

## 注意

- `dsh-session-query-sqlite` の 0.2.1-alpha.2 は
  `@deepseek-ai/dsh-session` 等を 0.2.1-alpha.2 として要求する。
  dsh 本体が 0.2.2-rc.5 のときは 0.2.2-rc.5 系へ揃えること。
- `dsh plugin allow-version` による例外付与は
  `crashes or data loss` の警告があるため避けた。
- `[deepseek-account] request failed ... 403` は認証 API 側の別系統で、
  本障害とは無関係。
- 旧 terminal 系プラグイン (0.2.1-alpha.2) の peer 競合は既存事象で、
  今回の修正範囲外。ただし 16:53 に追加対応済み（下記）。

## peer 競合の追加対応 (2026-11-28 16:54 JST)

起動時に `warning: 2 entries did not activate` が出ていた原因は、
`@deepseek-ai/dsh-experimental-terminal-bundle@0.2.1-alpha.2` が
terminal 系一式を 0.2.1-alpha.2 で引き込んでいたため。
`package.json` / `pnpm-lock.yaml` を
`*.bak-peers-20261128-165340` へ退避した上で更新した。

```bash
dsh plugin --profile web add \
  @deepseek-ai/dsh-experimental-terminal-bundle@0.2.2-rc.5
```

更新後、`pnpm why @deepseek-ai/dsh-terminal` は
`dsh-terminal` / `dsh-tool-terminal` / `dsh-terminal-panel` の
全てが 0.2.2-rc.5 であることを示す。
`dsh --profile web --dump-config` の stderr は 1 行
(`MODULE_TYPELESS_PACKAGE_JSON` 警告) のみで、
`did not activate` / `incompatible` / `pending` は消えた。

`pnpm peers check` は 25 件を報告するが、実害はない。

| 分類 | 件数 | 内容 |
| --- | --- | --- |
| conflicting | 1 | `@deepseek-ai/cordis` の要求 range が古いサードパーティと新しい dsh 系で異なる。`^4.0.1` / `^4.0.4` は 4.1.0 を満たすため実害なし |
| missing | 24 | `dsh-session` / `dsh-llm` / `react` 等。`dsh` ランタイムが提供するサービスでプロファイルの `node_modules` には無い。pnpm がプロファイル単体で見るための報告 |

サードパーティのうち 2 件はユーザー明示のもと 17:00 に更新した
（下記）。`dsh-remote` と `@klarkxy/dsh-web-search-manager` は
既に最新版のため更新不要だった。

## サードパーティ更新 (2026-11-28 17:00 JST)

`package.json` / `pnpm-lock.yaml` を
`*.bak-thirdparty-20261128-165835` へ退避した上で実施。

| パッケージ | 更新前 | 更新後 |
| --- | --- | --- |
| `dshmarket` | 1.84.1 | 1.85.0 |
| `dsh-mnemon` | 0.5.55 | 0.5.56 |
| `dsh-remote` | 1.5.0 | 1.5.0 (最新版) |
| `@klarkxy/dsh-web-search-manager` | 0.4.1 | 0.4.1 (最新版) |

`pnpm peers check` は 25 件のままだが、これは各パッケージの
peer 要求 range が変わらなかったため（前回と同じ内訳）。
`dsh --profile web --dump-config` の stderr は
`MODULE_TYPELESS_PACKAGE_JSON` 警告 1 行のみで、
`did not activate` / `incompatible` / `pending` はなし。

`dshmarket@1.85.0` の更新時に pnpm の supply-chain ポリシーにより
`profiles/web/pnpm-workspace.yaml` の `minimumReleaseAgeExclude`
へ当該バージョンが自動追加された。これは意図的な例外登録であり、
削除すると再更新時に差し戻されるため残す。

## 自動更新の導入 (2026-11-28 17:04 JST)

ユーザー選択により、コア dsh とプラグインの**両方**を自動更新対象とした。

### コア dsh

既存の `dsh-update.timer` を有効化した。

```bash
systemctl --user enable --now dsh-update.timer
```

- 毎日 03:00 JST（`Persistent=true` / `RandomizedDelaySec=300`）
- `~/.local/bin/dsh-update.sh` が npm の latest を確認し、
  更新があればインストール後にサービス再起動
- 有効化時に `Persistent=true` で即時実行されたが、
  current=latest=0.2.2-rc.5 のため無変更

### プラグイン

`~/.local/bin/dsh-plugin-update.sh` と
`~/.config/systemd/user/dsh-plugin-update.{service,timer}` を新規作成し、
timer を有効化した。

- 毎日 03:30 JST（`Persistent=true` / `RandomizedDelaySec=300`）
- 処理順: `package.json` / `pnpm-lock.yaml` を退避 →
  `pnpm update --latest` → 差分なしなら終了 →
  `dsh --profile web --dump-config` で検証 →
  異常なら退避ファイルでロールバック →
  正常なら 120 秒後に `dsh-web-agentrouter` 再起動を予約
- 検証パターン: `did not activate` / `incompatible with dsh` /
  `pending (waiting` / `failed to import` / `SyntaxError`
- ログ: `~/.local/share/dsh-plugin-update.log`
- 退避: `~/.local/share/dsh-plugin-update-backups/<timestamp>/`

### 初回実行結果 (17:02:25〜17:02:33)

`systemctl --user start dsh-plugin-update.service` で手動実行し、
`Result=success` を確認した。

- 12 追加 / 2 削除（公式プラグインは 0.2.2-rc.5 を維持、
  0.2.3-alpha 系へは上がらなかった）
- `dsh --dump-config` の警告なし、peer 件数 25 で不変
- 再起動を 17:04:33 JST に予約

`Persistent=true` のため有効化直後に一度実行される点に注意。
再起動は常に 120 秒後の予約であり、更新スクリプト自身のプロセスは
切れない。
