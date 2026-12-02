---
type: Reference
title: "DSH ローディング UX: ローカル改修規模と公式追随容易性の調査"
description: "履歴・モデル・再接続・一覧タイトルのローディングをローカル修正で改善する場合の改修規模と、公式アップデートへの追随容易性を比較した調査記録"
tags:
  - dsh
  - ux
  - loading
  - maintenance
generated:
  by: dsh-harness
  at: "2026-11-24T19:22:00+09:00"
status: current
---

## 結論

**node_modules 内の公式ソースを直接書き換える方式は、追随容易性の観点から非推奨。**
理由は実測済みで、11/20 の改造は 11/21 01:05 に `lib/client.js` 単体が
元へ戻り、さらに 11/22 19:46 の同バージョン再インストールで
src と lib の両方が公式内容へ戻った（ハッシュ一致）。

公式の拡張機構（profile の `cordis.patch.yml` / bundle / Config / Client slot）
を使えば、4 要因のうち 3 つは**ソース改修なし・ビルド不要**で対応できる。

## 4 要因ごとの改修規模と追随容易性

### 1. 「履歴を読み込み中…」のフラッシュ

- 発生箇所: `dsh-client-ui-chat/src/client/chat/ChatView.tsx:247`
- 直接修正: 同ファイルに 150〜300ms の遅延表示タイマーを追加するだけ（約 12 行、Host 変更不要、tsdown 再ビルド要）。
- 効果: 高速に開くセッションのチラつきは消える。**実待ち時間は不変**。
- 実待ちを短縮する場合: `dsh-api-session-controller/src/client/sessions/session.ts` の
  `PAGE_MESSAGES` / `HISTORY_PAGE_OPTIONS` / `installWindow` に加え、
  wire 型・生成物・永続化層まで波及（約 50 行以上、Host 変更必須、追随リスク高）。
- 公式 slot での代替: `conversation.view` の shipped id `chat` を再利用して
  ビュー丸ごと置換は可能だが、マークアップと CSS を自前複製する必要がある。
  部分差し替え用の slot は存在しない。
- 評価: **フラッシュ抑制のみなら中、実短縮なら低**。

### 2. 「モデルを読み込み中…」

- 文言: `dsh-client-ui-model-selection/src/client/locales.ts:75`（8 言語で 8 行）。
- 待ち時間: `dsh-llm-deepseek/src/listing-config.ts` の
  `modelsTimeoutMs`（既定 5000ms）と `modelsMaxAgeMs`（既定 600000ms）が
  volatile Config として公開済み。profile の `cordis.patch.yml` に 4 行追加するだけ。
- 效果: ソース無改造・ビルド不要・公式更新後も生存（追随リスク低）。
- **未検証**: agentrouter プロファイルは `dsh-llm-agentrouter` を使っており、
  `dsh-llm-deepseek-api-key` の設定がこの構成で効くかは確認できていない。
  Plugins 画面で実際の提供プラグインを確認する必要がある。
- 評価: **設定ルートが高、文言変更のみなら低**。

### 3. 「再接続中…」

- 文言: `dsh-client-ui-settings-general/src/client/locales.ts:200`。
- 実処理: `dsh-client-connection/src/recovery-config.ts` の
  `backoffBaseMs` / `backoffFactor` / `backoffMaxMs` /
  `generationReadyWarnMs` / `generationReadyTimeoutMs` が Host Config で上書き可能。
- 效果: 設定のみ（約 10 行）、ビルド不要、追随リスク低。
- `connection.ts` の状態機械を直接書換えるのは wire 変更になり高リスク。
- 評価: **高**。

### 4. サイドバーが「無題」だらけ

- 原因: `dsh-experimental-session-titles-bundle` はインストール済みだが
  agentrouter プロファイルの `bundles` に無い（README では既定オフ、Plugins で切替）。
- 対処: profile の `package.json` に 1 行追加、または Plugins UI でトグル。
  ソース改修・ビルド不要、追随リスク低。
- 副作用: タイトル生成の LLM 呼び出しが増える（既定 timeoutMs 60000、料金は未確認）。
- 評価: **最高**。

## 方式別の追随容易性

| 方式 | 初回作業 | 再インストール耐性 | 公式更新時 | 評価 |
| --- | --- | --- | --- | --- |
| node_modules 直接修正 | 小〜中 | なし（実測で消滅） | 毎回再適用、生成物との不整合リスク | 非推奨 |
| 自動再適用スクリプト | 中 | 中（タイミング依存） | GUI 活性化失敗の実績あり | 移行期のみ |
| profile 設定（patch 等） | 小 | あり（別ルート） | upgrade-guide で id を追うだけ | 推奨 |
| Client slot plugin（独自 id） | 中 | あり | `inject` 先 API の互換確認のみ | 推奨 |
| フル fork | 大 | あり | 上流マージコストが高い | 最終手段 |

## 公式機構の制約（調査で判明）

- `cordis.patch.yml` は Loader 行メタデータ（`config` / `disabled` / `inject` 等）のみを
  上書きし、Client コンポーネント内部や locale 辞書は直接書き換えられない。
  `config` は deep-merge せず丸ごと置換なので既存フィールドの再記述が必要。
- `ctx.locale.register()` は namespace と locale の単一所有者方式で、
  shipped namespace（`chat` 等）の再登録は throw される。
  文言を変えるなら独自 namespace を使う自前コンポーネントが必要。
- Client slot は shipped id の再利用で置換可能（`conversation.view` の `chat` 等）。
  Client モジュールは `window.__ModuleLoader__.load()` 形式で、
  `@deepseek-ai/dsh-client-ui-*` を require してはならない。
- 既存のローカル link プラグイン（dsh-ntfy-notify / dsh-resilient-retry /
  dsh-goal-bulk-resume 等）は profile 配下にあり、
  11/22 の本体再インストール後も生存している（シンボリックリンク mtime 確認）。

## 実施結果（2026-11-24 夜）

ユーザーの指示で上流 PR は行わず、公式ローカル機構のみで対応した。

### 適用したもの

- session titles bundle を有効化:
  `plugin_manager set_bundle` の target に
  `@deepseek-ai/dsh-experimental-session-titles-bundle`、
  enabled true を指定 → `application: applied`。
- `~/.dsh-agentrouter/profiles/agentrouter/package.json` の bundles に反映を確認。
- 同期先 `dsh-config-export/dsh/dsh-agentrouter/profiles/agentrouter/package.json`
  へコピーし、`check-config.sh` 通過、コミット `b065751` を push。
- サービス再起動（20:06:53 JST）、エラーなし。

### 適用しなかったもの（理由）

- **モデル一覧 Config**: `modelsMaxAgeMs` / `modelsTimeoutMs` は
  DeepSeek 系ルート専用で、agentrouter は pi-ai ルートのため無効（agent-12 確認）。
- **再接続 Config**: 提示された recovery 値は既存の既定値そのもので
  改善効果なし。`trustedHosts` の再掲が必要なぶんリスクのみ生じるため見送り。
- **履歴フラッシュ suppression（後日実装、下記「履歴フラッシュ抑制の実装」参照）**:
  - 当初は `shell.overlay` 案（位置保証なし）、`conversation.view` id `chat`
    再利用（約 1200 行）、locale 上書き（二重登録で throw）を検討し却下した。
  - 最終的に、ビルド済み `dsh-client-ui-chat/lib/client.js` の
    CSS Modules マッピングからヒントの静的トークン `EvIC1a_hint` を
    取得し、self-contained CSS 1行で非表示にする方式を採用した。

### 効果の見え方

- 既存セッションは次の human prompt か明示 refresh でタイトルが生成される。
  過去メッセージだけでの遡及生成はない（bundle README）。
- 手動 rename した pinned title は自動更新されない。
- 会話ターンごとに補助 LLM 呼び出しが1件発生する（コスト額は未確認）。

## 履歴フラッシュ抑制の実装（2026-11-24 22:38 JST）

### 方式

`dsh-mobile-maxxing` のインストール済みクライアント
（`~/.dsh-agentrouter/profiles/agentrouter/node_modules/dsh-mobile-maxxing/
packages/dsh-mobile-maxxing/client.js`）の `CSS_PHONE` 定数に1行追加:

```css
html[data-rdsh-device-mode="mobile"] .EvIC1a_hint { display: none !important; }
```

- セレクタ `EvIC1a_hint` はビルド済み `dsh-client-ui-chat/lib/client.js` の
  CSS Modules マッピングから静的に取得。実行時 DOM や他プラグインの
  stylesheet は読んでいない（`ui-plugin.md` の禁止事項に非該当）。
- `EvIC1a_hint` は loading ヒント1箇所だけに使われており、
  他の表示に影響しないことをビルド済み JS で確認済み。

### 再インストール耐性（Runtime Proof）

1. インストール済みコピーにルール追加 → `node --check` OK
2. tgz 本体
   (`~/.dsh/plugins/artifacts/dsh-mobile-maxxing-1.0.9-local2.tgz`)
   をバックアップ取得後、展開→同じルール追加→再パック
3. `pnpm install` 実行 → ルール残存を確認（grep count = 1）
4. `pnpm install --force` で完全再展開 → ルール残存を確認（count = 1）
5. サービス再起動（22:38:22 JST）、エラーなし

→ DSH 本体の npm 再インストール（別ルート）でも、
profile の pnpm 再インストールでもルールは消えない。

### バックアップ

- client.js: `work/dsh-session-cache/backups/mobile-maxxing-20261124-204837.js`
- tgz: `work/dsh-session-cache/backups/dsh-mobile-maxxing-1.0.9-local2.tgz.bak-20261124-223606`

## 未検証

- セッションタイトル有効化後の実機でのタイトル生成確認（ブラウザ操作が必要）。
- タイトル生成の LLM コスト額。
- 履歴フラッシュ非表示の実機での体感確認（ブラウザ操作が必要）。
- `EvIC1a_hint` のハッシュは ui-chat のビルドに依存するため、
  DSH 更新時にトークンが変わった場合はルールの更新が必要。
