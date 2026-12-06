---
type: Reference
title: DSH クライアント gpui 化 技術調査レポート（2026-11-16）
description: DSH Web GUI クライアント（apps/web + dsh-client-ui-* 62パッケージ）を Zed の GPUI へ全面移行する可否・費用・代替案の調査結果
tags: [dsh, gpui, zed, rust, ui, migration, survey]
status: draft
generated: 2026-11-16T22:45:00+09:00
verified:
  - by: "dsh-agent"
    at: "2026-11-16T22:45:00+09:00"
---

## 0. 結論（要約）

**「DSH クライアント全体を GPUI 化」は推奨しない。** 理由は以下の4点。

1. **拡張モデルが根本的に異なる**: DSH の Client UI はブラウザ上で動く React + CSS（テーマトークン `--dsw-alias-*`）+
   スロット機構（`ctx.slots.inject/register`）で成り立つ。サードパーティの UI プラグインがこの前提の上に構築されており、GPUI に置き換えるとプラグインエコシステム全体が動かなくなる。
2. **接続モデルがブラウザ前提**: DSH の RPC・認証は `client-connection` パッケージがブラウザの Cookie/loopback トークンモデルに強く依存する（`/api/remote.mux`
   WebSocket、`browser-auth.ts`、`authorizeIndex` のトークン→Cookie 交換など）。GPUI ネイティブアプリではこのレイヤ全体を Rust で再実装する必要がある。
3. **移行コストが桁違い**: クライアント側 UI パッケージは62個、`lib/`+`src/` の実装ファイルは約3,471本。React コンポーネント → GPUI Entity/Render/Element
   への1対1変換は存在しない（フレームワークのパラダイムが違う）。
4. **GPUI 自体の成熟度**: gpui crate は v0.2.2（pre-1.0、breaking changes が頻発すると README に明記）。Zed 本体に強く結合した crate 群（`gpui-util`
   等）が分離されず、 crates.io では非公式フォーク（`*-gpui-unofficial`）が乱立している。

**現実的な代替案**:

- **案A（推奨）**: 既存 Web GUI を維持し、必要に応じて特定のタスク（例: タスクマネージャ、ファイルエクスプローラ）を GPUI 製の独立ツールとして実装する。既存の `work/gpui-task-manager`
  はこの方向。
- **案B**: `dsh-web-frontend`（apps/web）を Vite + React のまま残し、特定パネルだけを GPUI の wasm
  ビルド（`gpui-pre-web`）で置き換える。技術的には可能だが、テーマ統合・キーボード操作・アクセシビリティの再設計が必要で費用対効果が低い。
- **案C**: DSH とは別に、GPUI ベースの LLM チャットクライアントを新規構築する（既存の `AprilNEA/ChatGPUI` が参考になる）。DSH の Agent 機能を Rust SDK 経由で呼ぶ構成。

---

## 1. 現状の DSH クライアント構成（実測）

### 1.1 パッケージ構成

| 層 | パッケージ | 役割 |
| --- | --- | --- |
| エントリ | `@deepseek-ai/dsh-web-frontend`（apps/web） | Vite ビルド。`src/main.ts` が `#root` に `AppWebEntry` を mount |
| シェル | `@deepseek-ai/dsh-client-web` | `AppWebEntry`, `applyIndexInjections` 提供 |
| モジュール | `@deepseek-ai/dsh-client-modules` | ブラウザ側 lazy-CJS モジュールテーブル。`dsh.client` フィールドを解釈 |
| UI 機能 | `@deepseek-ai/dsh-client-ui-*`（**62パッケージ**） | chat / settings / sidebar / plugin-manager 等、各機能の React コンポーネント |
| 接続 | `@deepseek-ai/dsh-client-connection` | browser-auth, connect-protocol, rpc, http-bridge |
| ホスト | `@deepseek-ai/dsh-web-app`（web-app plugin） | 静的配信、ブラウザ起動、`DSH_WEB_URL` 発行 |

### 1.2 UI 実装の性格（practices.md / ui-plugin.md より）

- UI は**React コンポーネント + CSS module**。テーマは CSS 変数（`--dsw-alias-*`）で制御。
- プラグインは `ctx.slots.inject(ownerKey, ...)` でスロットに React コンポーネントを登録する。
- `conversation.chat.node` スロットへイベント定義 + レンダラ登録でチャット行を追加する。
- iframe 埋め込みは禁止され、ホストのテーマ・locale を継承する設計。

### 1.3 規模（実測）

- `dsh-client-ui-*` 配下の `src/**/*.ts|tsx|css|module.css` : **約 3,471 ファイル**。
- 主要機能は chat・conversation・settings 系（settings-account / agent-loop / general / models / plugins / session-log / shell /
  subagent / web-search など）で分割。

---

## 2. GPUI 側の現状（実測）

### 2.1 公式 crate

| 項目 | 値 |
| --- | --- |
| crate 名 | `gpui`（crates.io 公式版） |
| version | 0.2.2 |
| license | Apache-2.0 |
| repository | [zed-industries/zed](https://github.com/zed-industries/zed) |
| homepage | [gpui.rs](https://gpui.rs) |
| edition | 2024 |
| 既定 features | `font-kit`, `wayland`, `x11`, `windows-manifest` |
| 任意 features | `macos-blade`, `runtime_shaders`, `screen-capture`, `test-support`, `inspector`, `leak-detection` |

**README の注意書き**: 「GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There
will often be breaking changes between versions.」（＝破壊的変更が頻繁）

### 2.2 依存の重さ（gpui 0.2.2 / Linux Wayland+x11 既定features）

依存数: **708 packages**（`cargo add gpui@0.2.2` 時点の lock）。主なもの:

- `blade-graphics` / `blade-macros` / `blade-util`（Vulkan ベースのレンダラ）
- `cosmic-text`（テキストシェーピング）
- `wayland-client` / `wayland-protocols` / `wayland-cursor` / `calloop-wayland-source`
- `x11rb` / `xkbcommon` / `xim`（X11 input）
- `naga`（シェーダコンパイラ）
- `image` / `resvg` / `rustybuzz` / `swash`

### 2.3 本機（Kubuntu 2026.04 / GTX 1660 SUPER / Wayland）でのビルド実測

- `cargo check`：初回 1〜2 分、以降 incremental で高速。
- `cargo build --release`：**2 分 11 秒**（ホットキャッシュあり）。バイナリサイズ **24 MB**。
- リンクに必要な `libxkbcommon-x11-dev` がデフォルトで入っておらず、`apt install libxkbcommon-x11-dev` が必要（`libxkbcommon-dev` だけでは不足）。
- さらに `lld` が未導入だと `clang -fuse-ld=lld` が失敗する（`sudo apt install lld`）。
- Rust 1.99.1 / edition 2024 でビルドOK。
- **Hello world（`Application::new().run` + `open_window` + `Render`）の動作を本機で確認済み。**

参考: `gpui-standalone/gpui`（standalone mirror of zed:crates/gpui）README より

> GPUI is a hybrid immediate and retained mode, GPU accelerated, UI framework for Rust, designed to support a wide
variety of applications.

### 2.4 エコシステム

- `gpui-kit`（gpui-base + gpui-component など 75+ コンポーネント、`gpui-shell` で JS 拡張ホスト可能）— Apache-2.0 系。
- `adabraka-ui`（shadcn 風の 80+ コンポーネント）
- `gpui-rsx`（JSX 風マクロ）
- ChatGPUI（LLM チャットクライアント。AGPL-3.0 / Commercial デュアル）
- 非公式 crates.io ミラー: `gpui-util-gpui-unofficial`, `collections-gpui-unofficial`, `gpui-platform-gpui-unofficial` 等 —
  **いずれも Zed 本体から分離されたものではなく、バージョン乖離リスクが高い**。

### 2.5 WebAssembly 対応

- `gpui-pre` + `gpui-pre-platform` + `gpui-pre-web`（GPUI Kit 系）で wasm32 ビルド可能との実績あり（`work/gpui-task-manager/RESEARCH.md`
  §0.1、ヘッドレス Chrome での描画確認済み）。
- ただし**本家 `gpui` crate（0.2.2）自体の wasm サポートは未確認**（`wasm32-unknown-unknown` ターゲットでの `cargo check` は本レポート未実施）。

---

## 3. 移行難所の分析

### 3.1 機能レベルで対応が難しいもの

| DSH の現機能 | GPUI での対応 | 難易度 |
| --- | --- | --- |
| テーマトークン（`--dsw-alias-*`）による light/dark 切替 | GPUI は CSS 変数を持たない。`Theme` 構造体を自前で用意し、UI コンポーネントすべてに反映する必要 | 高 |
| CSS Module / Tailwind 風のスタイル | GPUI は fluent API（`.flex().gap_2()` 等）でスタイルを組む。全コンポーネントの書き換えが必要 | 高 |
| Markdown レンダリング（チャット本文、コードブロック、シンタックスハイライト） | GPUI に組み込みの Markdown renderer は無い。`gpui-component` の Markdown/Editor を流用するか自作 | 高 |
| キーボードショートカット（`client-shortcuts`） | GPUI は `KeyBinding` + `Action` 機構を持つが、DSH の keymap 体系とは互換がない | 中 |
| `locale/*.json` による国際化 | GPUI に i18n 機構は無い。`fluent` や `rust-i18n` 等の導入が必要 | 中 |
| アクセシビリティ（ARIA、focus 管理、Modal Escape 等） | GPUI は AccessKit を統合しているが、DSH の`role="switch"`, `aria-checked` 等の実装を移植する必要 | 中〜高 |
| ファイルドラッグ&ドロップ（`client-ui-file-drag`） | GPUI の drag & drop サポートは限定的 | 中 |
| リッチなチャット会話（ストリーミング、Tool result 折り畳み、Code block copy 等） | すべて自前実装 | 高 |
| XSS 対策済み HTML サニタイズ（`message-quotes` 等） | GPUI は text しか描けないので、Markdown→GPUI Element 変換層を自作 | 高 |

### 3.2 アーキテクチャレベルの課題

1. **スロット機構の再現**: `ctx.slots.inject` / `conversation.chat.node` 等の動的 UI 拡張点は GPUI に相当物がなく、自前で plugin → view の resolver
   を書く必要がある。
2. **`dsh.client` マニフェストと `platform: web` 前提**: package.json の `dsh.client` フィールド、`dsh.client.external` 依存、`immediately`
   / `inject` による起動順制御はブラウザ前提。GPUI 化するとこの仕組み自体を作り直す。
3. **`cordis-client-runner`**: ブラウザ上でプラグインの closure を評価する仕組み。GPUI 化するとサンドボックス化の仕組みごと再設計になる。
4. **サードパーティプラグインの互換性喪失**: 既存の Web UI プラグイン（`dsh-web-app` の bundle patch 系を含む）がすべて動かなくなる。
5. **接続・認証レイヤの再実装**: `client-connection` の browser-auth（Cookie + launch token + `/api` trust fence）を GPUI
   アプリで再現するには、loopback HTTP クライアント + トークン管理を Rust で書く必要がある。

---

## 4. 移行方針の選択肢

| 案 | 内容 | 費用感 | リスク | 判断 |
| --- | --- | --- | --- | --- |
| **A: 既存 Web 維持 + GPUI は独立ツール** | DSH の Web GUI はそのまま。GPUI で実装したい機能（タスクマネージャ、ファイルエクスプローラ等）は独立した Rust デスクトップアプリとして作る | 小〜中 | 低 | **推奨** |
| **B: 特定パネルだけ wasm 化** | Vite + React のままで、特定コンポーネントを `gpui-pre-web` の wasm モジュールに置き換え | 中〜大 | 中（統合・テーマの問題） | 条件付き |
| **C: GPUI ネイティブの新規クライアントを別に作る** | DSH の Host に RPC クライアントとして接続する GPUI ネイティブアプリを新規に作る。既存 Web は併存 | 大 | 中（RPC 再実装・認証） | 長期 |
| **D: 全置換（本件の文字通りの全面移行）** | 既存 Web クライアントを廃止し、GPUI で全面作り直す | **極大** | 高（エコシステム崩壊） | **非推奨** |

### 4.1 案A（推奨）の理由

- DSH の Web GUI はプラグインエコシステム・テーマ・locale・アクセシビリティが既に整備されており、これを壊す価値がない。
- GPUI で作りたいもの（GPU 高速描画・ネイティブ感・Rust 製の単一バイナリ配布）は、DSH と疎結合にした「ツール群」として実現できる。
- 既に `work/gpui-task-manager` で GPUI + sysinfo の試作が進んでおり、この方向と整合する。

### 4.2 案Cを将来検討する場合の技術メモ

DSH Host への接続経路は、調査の結果 **3 通り** が見つかった。

1. **ACP v1（最も現実的）**: DSH は `dsh-acp-app` プロファイル
   （`dsh --profile acp`）で ACP v1 の stdio エージェントを提供する。
   README によれば「An ACP v1 SDK client initializes `dsh --profile acp`,
   creates a session with an absolute `cwd` ... then calls `session/close`」。
   Rust 側は `agent-client-protocol = "0.11.1"` /
   `agent-client-protocol-tokio = "0.11.1"` が crates.io で利用可能（5.3.0 は tokio ヘルパーと型非互換のため 0.11.1 に統一）。
   **ブラウザ認証レイヤを通らずにエージェント機能を使える点が決め手。**
   Zed 自身が ACP クライアントを持つため、GPUI との親和性も高い。
   - 制約: ACP はエージェント操作のプロトコルであり、Web GUI の
      settings / plugin-manager / deliverables 等の UI 機能は対象外。
2. **SDK JSON-RPC**: `dsh --profile sdk`（`dsh-sdk-app` /
   `dsh-sdk-minimal`）は newline-delimited JSON-RPC を stdout に流す。
   Rust から stdio で接続可能だが、ACP と機能範囲は似る。
3. **Web RPC の再実装**: `client-connection` の `/api/remote.mux`
   WebSocket + browser-auth Cookie を再現する経路。既存 Web と同じ
   機能にアクセスできるが、実装量が最大（非推奨）。

認証は経路 1・2 なら不要（stdio プロセスという信頼境界）。経路 3 の場合のみ
`?token=...` + Cookie 交換の再実装が必要（未検証）。

### 4.3 ACP 接続の実機検証（2026-11-16 実施）

`work/dsh-gpui-client-poc` の `acp_probe` / `acp_prompt_probe` で実証した。

| 手順 | 結果 |
| --- | --- |
| `dsh --profile acp` を Rust から stdio 起動 | 成功（警告5件は preset の待機のみ、実害なし） |
| `initialize`（ProtocolVersion::V1） | 成功。`agent_info = deepseek-harness-acp 0.0.1` |
| `session/new`（cwd 指定） | 成功。UUID 形式の session_id を取得 |
| `session/prompt`（"1+1は？"） | ACP レイヤまでは成功。モデル側が `Insufficient Balance` を返却（DeepSeek API 残高問題であり接続問題ではない） |

**結論**: 案C の中核である「GPUI アプリ → ACP → DSH Agent」の経路は技術的に確立した。
残る作業は、GPUI の `Render` と ACP の Tokio 非同期セッションを統合し、
`session/update` のストリーミングを UI に反映する層の実装である。

### 4.4 依存バージョンの注意（実測）

GPUI 0.2.2 と ACP クライアントを同じ Cargo プロジェクトに同居させる場合、
最新 crate をそのまま `cargo add` すると依存衝突でビルドが壊れる。

- `tokio = "=1.48.0"`（gpui 0.2.2 の lock と同一。1.54 は mio 経由で libc 0.2.190 を要求）
- `tokio-util = "=0.7.16"`（同上）
- `libc = "=0.2.177"`（`xattr 0.2.3` が `libc::ENOATTR` を要求。0.2.191 では削除済み）
- `mio = "=1.1.0"`（libc 制約を満たすため）
- `agent-client-protocol = "0.11.1"`（tokio ヘルパー 0.11.1 と型を合わせる）

---

## 5. 未確認事項

- 本家 `gpui` crate（0.2.2）の wasm32 ビルド可否（本レポートでは `gpui-pre-web` の実績のみ確認）。
- GPUI での Markdown リッチテキストレンダリングの実装難度の定量評価（`gpui-component` の Markdown サポート範囲の精査が必要）。
- GPUI の `Render` と ACP の Tokio セッションを統合し、`session/update` をストリーミング表示する層の実装（未着手）。
- GPUI のファイルドラッグ&ドロップ、画像プレビュー、シンタックスハイライト付きコードブロックの実装難度。
- DSH の将来ロードマップ上で、ネイティブクライアント（Tauri/Electron/GPUI など）を想定しているかどうか（公式情報なし）。

---

## 6. 参照

- gpui crate（crates.io 公式版）: <https://crates.io/crates/gpui> / <[gpui.rs](https://gpui.rs)>
- gpui-standalone/gpui README（転載）: <https://github.com/gpui-standalone/gpui>
- GPUI Kit docs: <https://gpui-kit.com/versions/main/docs>
- ChatGPUI（GPUI 製 LLM チャットクライアント）: <https://github.com/AprilNEA/ChatGPUI>
- awesome-gpui: <https://github.com/edo-zhou/awesome-gpui>
- DSH クライアント実装（本機インストール済み `@deepseek-ai/dsh@0.2.2-rc.3` の `node_modules/@deepseek-ai/*`、2026-11-16 時点）
- DSH スキル `dsh-doc` の `references/ui-plugin.md` / `references/practices.md`（スロット・テーマ・iframe 禁止等の規約）
- 既存 GPUI 調査: `work/gpui-task-manager/RESEARCH.md`（sysinfo・gpui-kit・wasm 戦略の実測）
