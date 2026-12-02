---
type: design-record
title: DSH セッション切替コストの削減設計（2026-12-02）
description: セッション切替 415〜595ms の内訳を4区間で計測し、削減手段を優先順位付きで整理する
tags: [dsh, client, performance, design]
---

## 背景

DSH Web GUI でセッションを切り替えると 415〜595ms かかり、体感が重い。
過去の計測ではメインスレッド占有 616ms、`longtask` 0、「履歴を読み込み中…」は非表示だった。

原因として「Host 側の履歴読み込み」を疑ったが、計測の結果**クライアント側の再マウント**が
主因と判明している。本稿は swarm（R1 分析3担当 / R2 設計1担当）の結果を統合し、
削減手段を測定根拠に紐づけて優先順位付けしたものである。

対象リポジトリ: `.scratch/dsh-source`（fork `session-list-delta`）

## 確定した事実（R1）

| 事実 | 根拠 |
| --- | --- |
| 再マウント境界は `SlotErrorBoundary` の世代 key | `scoped-slots.tsx:1121` |
| key は `binding.ctx` ごとの採番で、sessionId ではない | `scoped-slots.tsx:409-419` |
| `ctx` は materialize ごとに新規生成（同一 id でも別世代） | `sessions/service.ts:635-653` |
| 購読は binding 同一性で張り替わる（**再マウントは不要**） | `input/hub.ts:152-238` |
| store は sessionId 単位でインスタンス化される | `registry.ts:626-650` |
| スクロール位置と下書きは復元経路がある | `ui-chat/apply.ts:161` |
| 失われるのは展開状態・選択・ローカル view state | `ui-chat/use-disclosure.ts:11` |
| `recentViews` により切替先は warm（`loading` を経由しない） | `recent-views.ts:16` |

### この key は外せない

`packages/client/AGENTS.md` 規則9「`key` は identity を表す」に加え、世代 key は次の2つを担う。

1. クラッシュした `SlotErrorBoundary` の再試行（境界インスタンスの作り直しでのみ `failed` が戻る）
2. セッション固有 state の破棄

key を撤去すると、前セッションで落ちた entry が黒塗りのまま残り、
ローカル state がセッション間で混線する。したがって**再マウントという判断自体は維持する**。

### 再マウントは2段構え

内側の世代 key だけを外しても切替時の再マウントは止まらない。

1. `main.conversation` は session-maybe で、binding が変わると `useMaybeIncarnation` の
   epoch が進み、配下全体が再マウントする（`scoped-slots.tsx:776-833`）
2. その内側の strict session slot が世代 key で再マウントする（`scoped-slots.tsx:1102-1137`）

したがって削減は「どちらかの key を消す」ではなく、**セッション単位のボディを
生かしたまま切り替える**方向で設計する。

## 現状計測で足りない情報

415〜595ms と 616ms だけでは、どこを削るべきか決められない。

- 4区間の内訳がない（retain 同期 / fold / React commit / 初回 paint）
- 分布がない（n と p50/p95。180ms の幅がばらつきか規模差か不明）
- 規模がない（event 数、chat node 数、DOM ノード数）
- warm / cold の内訳がない
- 入力遅延と LoAF が未計測（体感は「入力が詰まる時間」で決まる）
- `longtask` 0 は 50ms 閾値のため「軽い」根拠にならない

## 採用方針: 測定を先行させる（2026-12-02 訂正）

公式手順 `.agents/skills/dsh-speed-up-perf/SKILL.md` は、実装前に measurement card を
記録することを要求している。本件もこれに従い、**まず計測を入れてから**削減手段を選ぶ。

### 初案の誤り: production に performance.mark を置く

当初は `navigation.ts` / `assembly.ts` に `performance.mark` を置く案だったが、
R1 の調査で次が判明し撤回した。

- `performance.mark` / `measure` の production 使用は**リポジトリ全体で0件**
  （唯一の src ヒットは webworker-runtime の node:perf_hooks スタブ）
- 規約は計測値を `recordTimings` 経由に閉じ、production export を増やさないとしている
- jsdom 29.1.1 に `performance.mark` が無く、skeleton 系 spec が落ちる
- `conversation-registry.client.spec.ts:398-419` が rAF 呼び出し回数を厳密に数えており、
  fold 経路に rAF を足すと即座に壊れる

### 採用: benchmarks 側の外部計測

`benchmarks/session-switch-browser/` を新設し、production を変更せずに計測する。

| 計測 | 手段 | 扱い |
| --- | --- | --- |
| 切替 e2e | trusted click → 二重 rAF | budget |
| React commit | MutationObserver | 診断値 |
| paint | 二重 rAF | 診断値 |
| conversation fold | 既存 conversation-fold の Node worker | 別レーン |

二重 rAF の前例は `apps/web/tests/complex-history.perf.ts:669,676-677`。
commit を callback ref で取る前例は `ConversationContent.tsx:53-56`。

### 区間の実測位置（計測設計の根拠）

| 区間 | 位置 |
| --- | --- |
| 切替起点 | `navigation.ts:559-560`（`replaceMain` の retain 直前） |
| retain 完了 | `navigation.ts:560` 直後 |
| 旧参照解放 | `navigation.ts:583` 直後 |
| fold | `assembly.ts:171-179` |
| commit | `ConversationContent.tsx:204-205`（variant `main` のみ） |

**注意**: binding が既に存在するセッションでは、retain の同期通知で fold が同一スタック内に
完了する（`service.ts:620`）。したがって「retain 区間」と「fold 区間」は外部計測では
分離できず、fold は Node 側の別レーンで測る。

## 削減手段の優先順位## 削減手段の優先順位

| 手段 | 削れる区間 | 体感 | コスト | 前提 |
| --- | --- | --- | --- | --- |
| 4区間の mark | 計測のみ | なし | S | なし |
| 切替 bench レーン新設 | 計測のみ | なし | M | mark |
| スケルトン表示（無反応時間の除去） | 知覚のみ | 高 | S | 外枠の常駐 |
| `content-visibility: auto` | paint | 中 | S | スクロール復元の検証 |
| 先読み retain（hover 時） | fold | 中〜高 | M | bufferOlder の延期 |
| bufferOlder の延期 | release 同期 | 低〜中 | S-M | ページング意味論の維持 |
| 外枠の root 常駐化 | commit（外枠） | 中〜高 | L | スロット契約の変更 |
| fold の段階化 | fold 同期時間 | 中 | M | fold 比率 > 15% |
| transcript 仮想化 | commit + paint | 高 | L | 全マウント前提の破棄 |

実施順は mark → bench → 再測定 → スケルトン → `content-visibility` →
bufferOlder 延期 → 先読み retain。commit 支配なら外枠常駐、fold 支配なら fold 段階化を選ぶ。

## 構造解: セッション別ボディの生存保持（keep-alive）

最も効果が見込めるのは、直近 N セッションの会話ボディを**アンマウントせず隠す**方式である。
key は撤去せず、セッションごとに別インスタンスとして生かす。

- 保持単位: `conversation.content` factory の occurrence（セッション1つ分のボディ）
- 隠し方: React `<Activity mode="hidden">`（`display:none`。Effects を破棄し状態を保持）
- occurrence key: sessionId / 内側 key: 既存の世代 key（2層を維持）
- 上限: Host Config `keepAliveViews`、初期値 0（＝現行と同一経路）、計測後に 2〜3
- 追い出し: 現在を除く LRU 末尾。削除・アーカイブされた id は即時 prune
- 切り戻し: `keepAliveViews=0` で 1 occurrence のみ＝現行挙動

### 前提となる capability 追加

`SessionProvider` の `session` は現在 `SessionReference` 必須で、id だけでは描画できない
（`ui-conversation/README.md:247` が明記）。`SlotScopeTargetMap['session']` を
`SessionReference | SessionId` へ広げ、id から binding を解決する source を adapter に足す。
世代交代時は absent に落とす。

### 副作用の扱い

- Effects は Activity により止まる。購読・effect 内タイマー・observer は無償で停止する
- callback ref が作る `ResizeObserver` は DOM が残るため切断されない。可視判定でゲートする
- portal（menu/tooltip）は `document.body` 側にあり `display:none` で隠れない。
  occurrence の active を render 時に overlay の open 条件へ AND する
- `display:none` で focus が外れる。可視化時に勝手に focus を奪わない
- 隠す瞬間の scroll イベントで保存位置を潰さない（保存してから隠す）

### クラッシュ回復

keep-alive では境界インスタンスが残るため、現行の「切替で作り直されて回復する」挙動が失われる。
host が `slots.onEntryError` の累積カウンタを持ち、occurrence の activate 時に
エラーが増えていれば外側 key に epoch を足して1回だけ再マウントする。

### 段階導入（PR1 実装済み 2026-12-02）

PR1 は fork `27b4dd3780` で実装した。

- `main.conversation` の登録親を root 常駐 `ConversationBodyHost` へ移した
- `SessionAreaProps.sessionId` を**加算的に**追加した。`SlotScopeTargetMap['session']` の
  union 化は、参照を読む既存呼び出し6ファイルと生成物を壊すため採らなかった
- id 版は `sessions.binding` の借用で、retain も寿命延長もしない。未解決 id と
  世代終了は absent に落ち、throw しない（既存 `bindingSource` の throw 契約は不変）
- `SessionProvider` に `session` と `sessionId` の同時指定を与えると組み立てエラー
- `.root` / data-phase / CSS / `ConversationMainPanel` 以下は無変更
  （skeleton 系42ケースと adoption の意味を保つため）

検証: typecheck 5ゲート、対象4パッケージ 1499 テスト、client catalog、oxlint 0 エラー。

**未了**: `mainSession` は global standard seat ではなく登録側の inject hooks で渡している。
global seat にすると手組み props fixture 30 ファイル以上と catalog の行数予算（137→138）に
影響するため。全体設計として global にすべきかは PR2 で判断する。

### 段階導入（予定）

1. PR1: host 移設 + SessionProvider の id capability + N=1（挙動不変、既存テストで回帰確認）
2. PR2: Activity + N 既定 2〜3 + 計測

## PR2 の阻害要因（2026-12-02 R1 実測）

`<Activity mode="hidden">` を会話ボディに適用するには、次の前提が揃っていない。
React 19.3.1 の実装を読んで確認した。

1. ~~`single` slot の abdication~~ — **フレームワーク側は解消**（fork `2df329e5f7`）。
   `RenderOpts.crash: 'entry' | 'occurrence'` を追加し、`occurrence` を指定した outlet では
   退役せず throw した描画位置だけが crash face になる。既定は `'entry'`（現行挙動）で
   **破壊的変更なし**。消費者側の配線（`ConversationBodyHost` が `crash: 'occurrence'` を渡す）は
   keep-alive 本体と同時に入れる
   （`scoped-slots.tsx:1451`, `ui-slots/index.ts:271`）
2. **paste の誤配送** — inline `display:none` を可視判定できず、隠れた composer に
   貼り付く（`file-intake.ts:46`）。keep-alive と独立した不具合
3. **portal の復活** — open state が reveal で戻る。隠れた部分木は再描画されないため
   `open && active` は hide 時点で効かない（`react-dom:10237`）
4. **reveal での focus 強奪** — InputBar の focus effect が再実行され、
   他セッションの focus を奪う（`InputBar.tsx:196`）
5. ~~ResizeObserver の 0 サイズ通知~~ — **2026-12-02 に解消**（fork `c416fd3ae2` / `9a1c3e3b31`）。
   非表示中は 0 を書き込まない。詳細は「解消: 0 サイズ観測のガード」を参照
6. **既存テストの前提** — 「切替＝remount」前提の refocus 検証などがある
   （`input-bar.client.spec.tsx:1729`）
7. **切替ベンチの検出条件** — `data-conversation-session` の変化を待つため、
   常駐化すると成立しない（`session-switch.bench.ts`）
8. ~~retain source と LRU 所有者~~ — **2026-12-02 に実装**（fork `1ca986b4e1`）。
   ui-conversation に `keepAliveViews` Config（既定 1）、`keepAliveViews` retain source、
   `KeepAliveSessionViews` 所有者、`Activity` による常駐描画を追加した。
   既定 1 では無キー・Activity なしで現行 DOM と一致する

### 解消: 0 サイズ観測のガード（2026-12-02）

`display:none` 中は ResizeObserver が 0 を通知する。0 を書くとフォールバックが無効化され、
折畳み状態が飛び、**保存スクロール位置が null で消える**（0/0 を末尾と誤判定するため）。

| 箇所 | ガード |
| --- | --- |
| `ConversationContent` seat | 幅と高さの**同時 0** のときだけ書かない |
| `ConversationWidthControls` | `inlineSize <= 0` を無視。ドラッグは最後の実測幅で解決する |
| `control-row-layout` | `available > 0` でなければ属性を触る前に return |
| `ConversationSessionHeader` | `inlineSize <= 0` で state を更新しない |
| `ChatViewport` RO | 高さ 0 なら `historyHeight = 0` のみ書いて他をスキップ |
| `capturePosition` / `readVisibleTurn` / `write` | 高さ 0 なら landing を返さない |
| `probe` / `flushSample` | 高さ 0 なら publish も保存もしない |
| `useProcessScroll` | ボックスが無ければ follow と一度きりの配置を保持 |

`text-interaction` は既に祖先の `display:none` を検出していたため変更なし。

検証: typecheck 5ゲート、ui-chat + ui-conversation で **2104 テスト通過**、oxlint 0。

### 実測で確認できた良い性質

- `Activity` は DOM と state を保持し、effects のみ破棄する（再表示で再実行）
- 隠蔽は inline `display:none !important`。`visibility` でも `content-visibility` でもない
- **scrollTop は display:none を跨いで保持される**（HeadlessChrome / Firefox で実測）。
  内容が縮んだ場合のみクランプされるため、save/restore の新設は不要
- `single` slot は N 回描ける。各 outlet を別 `SessionProvider` の中に置けば衝突しない

### 対応方針

1. #2 は keep-alive と独立した不具合なので先行修正した（fork `3514d13837`）
2. #1 は「per-occurrence の失敗隔離」という新しい概念が要る。設計合意なしに実装しない
3. #3〜#5 は所有者ごとの変更で、それぞれ spec 追加が必要
4. #6・#7 はテストとベンチの期待値更新を同一変更に含める
5. #8 は ui-workspace に `keepAliveViews` source と LRU クラスを追加

**PR2 はこれらを分解して個別に着地させる。** 一括実装は回帰リスクが高い。

## 規約上の制約

- 効果で state を同期しない（`useEffect`/`useLayoutEffect` で進捗フラグを作らない）
- 業務コンポーネントに購読機構を持ち込まない（provide / inject / 宣言 store 経由）
- 性能主張には測定根拠を必須とし、budget を緩めて隠さない
- 可変値（window 件数、idle timeout、先読み上限）は Config
- `packages/client` は per-file 100% coverage ゲートの対象

## 却下した案

| 案 | 却下理由 |
| --- | --- |
| 世代 key の撤去 | クラッシュ回復と state 分離を失う（規則9 にも反する） |
| sessionId を key に戻す | 同一 id の再マテリアライズを区別できず、古い購読が残る |
| `useEffect` での遅延マウント | 「効果で state を同期しない」に反する |
| `content-visibility: hidden` で隠す | Effects が止まらず、停止機構を自作する必要がある |
| detach（document 外へ portal） | Effects が動き続け、再挿入が React 管理外になる |

## 未解決点

- 4区間の実測値（未計測。本稿の優先順位は定性判断）
- keep-alive の実測効果（未計測）
- `ResizeObserver` の可視ゲートと portal 閉鎖の実装詳細
- warm / cold の比率

## 参照

- `~/.agents/skills/dsh-speed-up-perf/SKILL.md`（測定手順）
- `packages/client/AGENTS.md`（key と購読の規約）
- `docs/subsystems/slots.md:146`（世代 key の契約）
