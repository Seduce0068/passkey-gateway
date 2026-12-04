---
type: handoff
title: DSH セッション引き継ぎ（2026-12-04）
description: セッション全体の要約、検証済みの状態、見るべきファイル、残タスク
tags: [dsh, keep-alive, passkey-gateway, handoff]
generated: { at: "2026-12-04T10:45:00+09:00" }
verified: { at: "2026-12-04T10:45:00+09:00" }
---

## 1. 一言で

DSH のセッション切替が重い原因を**キャッシュ**と**クライアント常駐化（keep-alive）**で
解消する作業。キャッシュ側は配備済み、keep-alive 側は fork に実装済みで**未配備**。
併せて passkey ゲートの sudo 最小化と Tailscale 脱却の検証を行った。

## 2. 完了した作業

### A. セッション履歴のキャッシュ（当初の依頼）

- 一覧は差分（`full: false` + delta）で受け、端末側に保持する方式へ変更
- 未知のものだけ取得する。**配備済み**（`0.2.3-alpha.3`、2026-12-01 23:49 ビルド）
- 関連: `.scratch/dsh-source` の `bfd07fcfb2` 以前のコミット群

### B. keep-alive（セッション常駐化）

fork ブランチ `session-list-delta` に 8 コミット。**いずれも未配備**。

| コミット | 内容 |
| --- | --- |
| `d69a09679b` | 2 セッション切替のベンチレーン新設（予算 400ms） |
| `27b4dd3780` | `ConversationBodyHost` を root 常駐化し `sessionId` を渡す |
| `3514d13837` | 非表示（inline `display:none`）の composer への paste 誤配送を修正 |
| `c416fd3ae2` | ui-conversation の 0 サイズ観測を無視（CSS 変数・折畳み・タブ予算） |
| `9a1c3e3b31` | ui-chat の 0 サイズ観測を無視（保存スクロール位置の消失を修正） |
| `fc722a8332` | JSDoc ゲートの不足 2 件を補完 |
| `2df329e5f7` | `RenderOpts.crash` に `'occurrence'`（per-occurrence 隔離） |
| `1ca986b4e1` | `keepAliveViews`（既定 1）+ LRU 所有者 + `Activity` 描画 |

### C. passkey ゲートの sudo 最小化

- sudoers を「無引数 root ヘルパー 9 種 + apt/snap ラッパー 4 種」へ縮小
- `sudo apt` / `apt-get` / `snap` の直接許可を廃止し、実行拒否を実測確認
- 監査記録: `passkey-gate-audit-2026-12-01.md`

### D. その他の確定事項

- `system_all_update` を `Seduce0068/system_all_update` へ push（`7bae9f1`）、
  `.scratch/system_all_update` のビルドを配備
- Tailscale 脱却を検証（`tailscaled` disabled、旧 tailnet 名は解決せず、
  Cloudflare Tunnel + `app.serpent.pp.ua` で稼働）
- `AGENTS.md` を新構成（公開経路 5 層、`:3080` 停止、旧ポート廃止）へ更新
- 別セッションの passkey/jarvis 作業を実測検証（`verify-gate` PASS、drift OK）

## 3. 現在の状態（検証済み）

| 対象 | 状態 | 確認日 |
| --- | --- | --- |
| DSH 配備版 | `0.2.3-alpha.3`、2026-12-01 23:49 ビルド | 12-04 |
| 配備版に keep-alive は入っていない | `ConversationBodyHost` 0 件、`crash` 0 件 | 12-04 |
| fork | local `1ca986b4e1` / remote `bfd07fcfb2`（8 未 push） | 12-04 |
| fork 作業ツリー | clean | 12-04 |
| 公開 URL | `app.serpent.pp.ua` 302（パスキーへ） | 12-04 |
| `dsh-web-agentrouter` | active | 12-04 |
| `todo.md` | open 62 / done 307 | 12-04 |

## 4. 見るべきファイル

### keep-alive（最重要）

- `.scratch/dsh-source/packages/client/ui-conversation/src/client/skeleton/ConversationBodyHost.tsx`
  — 常駐描画の本体。N=1 は無キー、N≥2 は keyed + `Activity`
- `.scratch/dsh-source/packages/client/ui-conversation/src/client/conversation/residency.ts`
  — LRU 所有者。retain / prune / dispose
- `.scratch/dsh-source/packages/client/ui-renderer/src/client/scoped-slots.tsx`
  — `guarded` の abdicate 判定（`crash` opt-in）
- `.scratch/dsh-source/packages/client/ui-slots/src/client/index.ts`
  — `RenderOpts.crash` と `abdicated` WeakSet
- `.scratch/dsh-source/packages/client/ui-chat/src/client/chat/use-chat-viewport.ts`
  — 0 高さガード（保存位置の消失を防ぐ）

### 設計・判断の記録

- `passkey-gateway/docs/dsh-session-switch-cost-2026-12-02.md`
  — 阻害要因の一覧、却下した代替案、実測で分かった性質（279 行）
- `AGENTS.md` — 公開経路、`:3080` 停止、sudo 制約、`/tmp` の罠

### 検証・運用

- `passkey-gateway/scripts/verify-gate.sh` / `verify-all.sh`
- `passkey-gateway/scripts/gate-reload.sh` / `gate-guard.sh`（別セッションが追加）
- `passkey-gateway/docs/passkey-gate-audit-2026-12-01.md`

### ベンチ

- `.scratch/dsh-source/benchmarks/session-switch-browser/session-switch.bench.ts`
  — 予算 400ms = 期待 320ms × 1.25。ローカル中央値 281–313ms/方向

## 5. 残タスク（優先順）

1. **#3 portal の復活防止** — 非表示中に開いていたメニュー・ダイアログ・トーストが
   reveal で戻る。隠れた部分木は再描画されないため `open && active` では閉じられない。
   非表示化の**直前**に閉じるレジストリが必要
2. **#4 reveal の focus 強奪** — `InputBar` の focus effect が再実行され、
   他セッションの focus を奪う。IME 変換中なら入力が失われる
3. **#6 既存テストの remount 前提** — `input-bar.client.spec.tsx:1729` ほか
4. **#7 ベンチの検出条件** — `data-conversation-session` の変化を待つため常駐化で成立しない
5. `docs/subsystems/slots.md` への `crash` 契約追記（**中国語 + i18n の翻訳対が必要**）
6. `file-intake.ts` の `focused` が blur で消えない件（paste 修正の残り）
7. `/dev/sdb` の pending sectors 8 件（ハードウェア、使用前に退避）

## 6. このセッションで踏んだ罠

- **`/tmp` は tmpfs（32GB）**。`npm install` を `/tmp` に置くと `ENOSPC` で全停止する。
  `df -h /` は正常に見えるので原因が分かりにくい
- **sudo は sudo-rs**。sudoers に引数パターンは書けない（`:` で構文エラー、
  ワイルドカード拒否）。`sudo -l <cmd>` は許可判定に使えない
- **bind mount は inode を固定する**。トークンは同一 inode へ上書きする（rename 禁止）
- **`stat` の書式**。`%i` は inode、`%s` はサイズ。ここを取り違えて誤診した
- **abdication は entry 単位**。session は cell に含まれないため、1 件の crash が
  全 occurrence に波及する（`crash: 'occurrence'` で回避）
- **`Activity` は effects を破棄するが state は保持する**。復帰時に effect が再実行される
- **scrollTop は `display:none` を跨いで保持される**（Chromium / Firefox 実測）
- **`verify-all.sh` は稀に FAIL する**（5 回中 1 回）。失敗時の出力を残すこと

## 7. 確認コマンド

```bash
cd ~/document/deepseek-harness/default-workspace/.scratch/dsh-source

# fork の状態（remote より 8 コミット進んでいる）
git log --oneline bfd07fcfb2..HEAD
git status --short
git rev-parse HEAD; git ls-remote fork refs/heads/session-list-delta | cut -f1

# keep-alive の検証
pnpm run typecheck
pnpm exec vitest run packages/client/ui-conversation \
  packages/client/ui-chat 2>&1 | grep -E 'Test Files|Tests '
pnpm run verify-export-jsdoc
pnpm exec oxlint --config .oxlintrc.json packages/client/ui-conversation

# 配備版に keep-alive が入っていないことの確認
B=~/.npm-global/lib/node_modules/@deepseek-ai
grep -c ConversationBodyHost "$B/dsh-client-ui-conversation/lib/client.js"
node -p "require('$B/dsh/package.json').version"

# ゲートと環境
cd ~/document/deepseek-harness/default-workspace/passkey-gateway
bash scripts/verify-gate.sh
systemctl --user is-active dsh-web-agentrouter
curl -s -o /dev/null -w '%{http_code}\n' https://app.serpent.pp.ua/

# 残タスクの現在地
cd ~/document/deepseek-harness/default-workspace
grep -c '^- \[ \]' todo.md
```
