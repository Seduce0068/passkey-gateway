---
type: Runbook
title: "セッション切替が遅い原因の特定（2026-12-01）"
description: "切替時にチャット全体が設計どおり再マウントされ、memo とキャッシュが無効化されることをソースで特定した記録"
tags:
  - dsh
  - performance
  - frontend
generated:
  by: dsh-agent
  at: "2026-12-01T22:00:00+09:00"
verified:
  by: dsh-agent
  at: "2026-12-01T21:58:00+09:00"
status: stable
---

## 結論

セッション切替は**設計上チャットサブツリー全体の再マウント**である。
そのため `React.memo` も要素の identity も効かず、切替のたびに
全行の生成・フック再実行・購読再登録・**Markdown のフルパース**が走る。

## 根拠（親が直接確認した箇所）

`packages/client/ui-renderer/src/client/scoped-slots.tsx:1114-1121` に、
セッションスコープのスロットをセッション世代ごとに再マウントする key がある。
コメント自体が次のように明言している。

```text
// Per-session remount rides this key; per-entry remount rides the outer
// element's entry-identity key (the outlet's guarded() call).
```

同じ機構が `session-maybe` スコープにもあり、
`useMaybeIncarnation`（同 806-838）がレンダー中 `setState` で epoch を進め、
`key={maybeEpoch}`（同 999）で会話本文を再マウントする。

対象になっているのは `main.conversation`、`conversation.content`、
`conversation.view`、`conversation.chat.flow`、`conversation.chat.node` で、
結果として `ChatView` → `ChatFlow` → 全 `ChatNodeSeat`/`ChatGroupSeat`、
スクロールポート、composer まで作り直される。

## 測定との整合

| 測定結果 | この原因との整合 |
| --- | --- |
| 切替に 415〜545 ms | 再マウント＋全行再構築の実処理時間 |
| メッセージ量にほぼ依存しない | 固定費（スコープ生成・購読再登録）が支配的で、行数依存部分は相対的に小さい |
| `longtask` が 0 件 | 単一の巨大タスクではなく、細かい同期処理の連続 |
| 5ms タイマーが 616 ms 止まる | 細かいタスクとマイクロタスクが途切れずタイマーに順番が回らない |
| 「履歴を読み込み中…」が出ない | ホスト待ちではなく、既に保持している内容の再構築 |

## 寄与している要因（推定）

1. **再マウントそのもの**（主因）。`memo` のキャッシュはインスタンス単位なので、
   再マウント後は必ずミスする
2. **Markdown の再パース**。`MarkdownText.tsx:203-212` はパース結果を
   コンポーネント内 `useMemo` にしか持たず、モジュールレベルのキャッシュが無い。
   再マウントで毎回 GFM + KaTeX を引き直す
3. **ビューポートの読み書きループ**。`use-chat-viewport.ts:135-149` の
   `ResizeObserver` → `resize` → `followTail` → `setSpacer` が
   強制レイアウトを繰り返す
4. **スクロール位置復元の全行走査**。`anchor()` が
   `querySelectorAll('[data-chat-anchor-key]…')` を線形に舐める

なお「セッション一覧の再発行でサイドバー全行が再描画される」という説も
調査で挙がったが、実際の DOM ではセッション行は 5 件しか描画されておらず、
寄与は限定的と見る（`recentViewLimit` により表示件数が絞られているため）。

## 修正の方向性

優先順位は次のとおり。1 を直せば 2 と 4 の大半は自動的に軽くなる。

1. **切替を「再マウント」から「セッションスコープのソース差し替え」へ変える。**
   チャットのビューをセッション非依存の安定したシェルにし、行データだけ差し替える
2. Markdown のパース結果をモジュールレベルの LRU に載せる
3. ビューポートの初期 `ResizeObserver` コールバックで計測とスクロール復元を行わない
4. アンカー探索を二分探索または Map 索引に変える

1 は影響範囲が広い。実際に効くか確かめるには、まず
「再マウントを止めたときに何が壊れるか」を洗い出す必要がある。

## 未確定

- 各要因の ms 配分は未計測（コンテンツプロセスのプロファイルが取れていない）
- `conversation.*` が実ブラウザで本当に再マウントされているかは
  React DevTools で未確認（ソース上のキー設計からの推論）
- 実測は production の GUI で行っており、ラボとの比較は未実施
