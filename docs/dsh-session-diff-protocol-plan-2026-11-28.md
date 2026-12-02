---
type: Design
title: "DSH セッション一覧・履歴の差分取得 protocol 変更計画"
description: "再取得を実削減する上流 protocol 変更の設計。cursor の契約、Host/Client の変更点、互換性、テスト、PR 分割を定める"
tags:
  - dsh
  - protocol
  - session
  - cache
  - design
generated:
  by: dsh-agent
  at: "2026-11-28T18:44:00+09:00"
status: draft
---

## 目的と背景

セッションを開くたびに `session.list` と `session.follow` が全件／完全 snapshot
を取得し、一覧・会話履歴の再読込が重い。11/20 の localStorage キャッシュは
先描画ヒントに留まり、往復回数も `open()` の解決時刻も変わらなかった
（[検証記録](session-cache-verification-2026-11-22.md)）。

本計画は、**未知のセッションだけを取得し、既知分は cursor を使って差分だけを
取得する**ための上流 protocol 変更を定義する。実装・PR 提出は含まない。

## 現状の confirmed facts

- `SessionListRequest.cursor?: string`: 型・生成 catalog・d.ts に存在するが
  未使用（`src/types.ts:247-249`, `lib/typert.remote-client.js`）。
- `SessionListValue`: `items` のみ。`nextCursor` / `removed` なし
  (`src/types.ts:251-253`)。
- Host `list()`: `_request` を捨てて全件走査（`src/index.ts:282-285`）。
- `SessionFollowRequest`: cursor 引数なし。JSDoc は resume を想定
  (`src/types.ts:492-498`, `src/index.ts:602-611`)。
- `RemoteJournalStream.resumeCursor`: page/prepend の through にのみ使用
  (`dsh-api-gateway/src/client/journal-stream.ts:95,296,334`)。
- follow opening: `records` + `cursor` + `hasMore` + projections +
  assistant baseline (`src/web/controller.ts:47-58`)。
- 削除通知: `session/disposed` のみ。cold 削除は full list の脱落で回収
  (`src/index.ts:224-246`, `src/client/sessions/manager.ts:411-423`)。
- 生成物: typert の Zod/jsonSchema が `list` の cursor をインライン化
  (`lib/typert.remote-client.js:691,1745`)。

## 設計方針

### 段階分割

1. **第一段: list 差分**（本計画の主対象）。リスクが低く、効果を実測できる。
2. **第二段: follow 差分**。gap repair / assistant revision / ordinal cut と
   相互作用するため、第一段の計測結果を見てから着手する。

### cursor 案の比較と選定

| 案 | 差分 / `removed` | コスト | 評価 |
| --- | --- | --- | --- |
| A: Host storage に前回スナップショットを永続化 | 可能 | storage domain 追加・TTL/GC | **採用** |
| B: Client が既知 id+version を request へ渡す | 可能 | request が大きい・Host 状態不要 | 次善 |
| C: hash-only（no-change 最適化） | 不可（hash から前回状態を復元できない） | 最小 | 単独では不採用 |

案 C は「cursor が一致したら空を返す」だけなら有効だが、状態が一つでも
変われば full に戻る。また `removed` を生成できないため cold 削除の
ゴースト行が残る。ゆえに A を主案とし、C は A の no-change 最適化として
併用する。

採用案 A の契約:

- cursor は **opaque id**。クライアントは解釈せずそのまま送り返す。
- Host は cursor をキーに前回スナップショットを storage domain へ保存する。
  保存単位は `(principal, connectionGeneration, cursor)` とし、
  TTL と GC を付ける。DSH 既存の `session_projcache` と同じ
  identity 検証（`formatVersion` 等）を利用する。
- スナップショットのキーは **`updatedAt` + `sessionId`（tie-break 付き）**。
  `running` / `agentAvailable` / `formatStatus` は volatile なのでキーに含めず、
  行単位の changed として差分で届ける（案 C の hash は no-change 判定専用）。
- `SessionListValue` に次を追加する。

```ts
readonly nextCursor?: string
readonly removed?: readonly SessionId[]
readonly protocolVersion?: number
```

- `cursor === undefined` のときは **必ず現行の全件レスポンス＋新フィールドなし**
  を返す（後方互換）。新フィールドは差分 mode のときだけ出力する。
- 不正・stale・identity 不一致・generation 不一致の cursor は full snapshot へ
  フォールバックし、クライアント側で cursor をリセットする。誰が検出するかを
  マトリクスで定義する（下記）。

### Host 側変更

- `src/types.ts`: `SessionListValue` に `nextCursor` / `removed` /
  `protocolVersion` を追加。
- `src/index.ts`: `_request` を `request` に変更し cursor を `listState` へ。
- `src/list.ts`: cursor 指定時に差分を構築。全件パスは現状維持。
- `dsh-session-query`: watermark は新設せず controller 層で生成
  （現状 `listSessions` に cursor なし）。

差分構築の手順:

1. 全件を走査して現スナップショットを作る（現状の処理を再利用）。
   host の O(N) 走査自体は削減できない。削減できるのは転送量と
   クライアント側の再マージ処理であることを受け入れ条件に明記する。
2. cursor が有効なら storage から前回スナップショットを復元する。
3. no-change 判定（案 C の hash が一致）なら
   `{ items: [], removed: [], nextCursor: 同値 }` を返す。
4. 変更があれば前回との差分（added / updated / changed）と
   `removed`（前回にあって今回無い id）を構築する。
5. `removed` には **remoteAccess.allows() を通過した id のみ**載せる。
   権限集合の異なる caller へ tombstone で id を推測させない。
6. `remoteAccess` フィルタを差分・tombstone の両方へ適用する。
7. cursor が復元できない場合のみ full snapshot を返す。

### Client 側変更

- `src/client/sessions/manager.ts`: cursor 付き `list()` を呼び、
  差分用 delta-merge を新設。
- `src/client/ordered-baseline.ts`: 差分を `mergeOrderedBaseline` へ直接渡さない
  （全行削除される）。
- `src/client/sessions/notifier.ts` 付近: `api-session/removed` と
  `removed` tombstone を共通の削除ハンドラへ集約。

必須の不変条件:

- `listPhase` は `pending → ready` 単調。一度 `ready` に戻さない。
- 差分は既存 baseline に適用してから完全集合として扱う。または専用 delta-merge
  （upsert + tombstone 削除 + 順序維持）を新設する。
- `removed` に対して `pruneEngagement` と projectionStores の後始末を呼ぶ。
- `engagedSessions` / `blank` はローカルからの復元を禁止（11/20 の失敗を踏襲しない）。
- 保存するのは `{cursor, savedAt, schemaVersion}` のみ。会話本文・running・
  engaged は保存しない。ストアは localStorage の破棄可能ヒントでよい。
- `handleConnected()` と `dispose()` で cursor をリセットし、初回 pull は
  cursor なし（full）で実行する。
- 再送・順序入れ替えに備え、`s.projections` に対して kind 別マージを適用する。
  `sequenced` は higher-seq-wins、`cached` はキー補完のみ（sequenced に常に負ける）。
  `SessionSummary` 自体には行単位の `asOfSeq` が無いため、行ではなく
  projections hints の `asOfSeq` を比較する（`ProjectionValueStore` の既存契約）。

### 後方互換マトリクス

初回は cursor なしで full を取得し、response の `protocolVersion` で能力を
判定してから差分モードへ遷移する。

Runtime Proof により、旧 Host を検出したからといって cursor 送付を止める
分岐は不要と判明した（下記「codec の実測」参照）。cursor は loose / strict
の両 codec で宣言済みの optional string であり、string を送る限り拒否されない。
レスポンス側の新フィールドは旧 client の loose result codec が strip する
だけで、エラーにならない。

| ケース | 検出主体 | 応答 | cursor リセット | テスト |
| --- | --- | --- | --- | --- |
| 旧 Client + 新 Host | Host（cursor 省略） | 全件・新フィールドなし | なし | 既存 `list({})` spec |
| 新 Client + 旧 Host | Client（version 欠落） | 全件 | 差分モード終了 | mock Remote |
| 新 Client + 新 Host | 両方 | 差分 | 次 cursor を保存 | cursor spec |
| generation 変更 | Client（connected） | 初回 full | reset | reconnect spec |
| principal 変更 | Host（cursor 紐付け不一致） | full | Host が cursor 無効化 | 権限切替 spec |
| stale / 不正 cursor | Host（復元失敗） | full | Client がリセット | stale cursor spec |
| identity / schema 不一致 | Host（formatVersion 等） | full | 両方 | migration spec |
| `protocolVersion` 不一致 | Client | full＋案内 | Client | capability spec |
| strict codec 経路 | 不要（cursor は既知フィールド） | 差分 | なし | codec spec |

## テスト計画

- インストール済みパッケージの scripts は bundle/watch のみで
  テストは実行不能。ただし workspace 内に上流 checkout
  `passkey-gateway/.scratch/dsh-source` が実在し、
  `packages/api/session-controller/tests/` に 50 件以上の spec がある。
  検証は同 checkout で `pnpm test` / `vitest run <spec path>` を使う。
- 追加 spec:
  - `tests/session-list-cursor.host.spec.ts`: cursor 省略／一致／不一致／stale
  - `tests/session-list-cursor.client.spec.ts`: delta-merge と tombstone
  - `tests/remote/` のモック Remote で cursor あり／なしを parametrise
- 受け入れ基準（機能）:
  - 既存テスト `remote.list({})` がそのまま通る
  - delta-merge が partial items で `mergeOrderedBaseline` を呼ばないことを
    spy / spec で検証する（直接渡すと全行削除されるため、呼ばないことを確認）
  - `s.projections` の kind 別マージ（sequenced は higher-seq-wins、
    cached はキー補完のみ）を検証する
  - tombstone で cold 削除が UI から消える
  - 同一 cursor の再送で状態が変わらない（冪等）
- 受け入れ基準（効果の実測・PR2/PR3 のゲート）:
  - 同一 cursor の連続取得で `items` が空になる
  - `session.list` の呼出回数は同値だが、転送バイト数とクライアント側の
    再マージ回数が before/after で削減される
  - 計測は spec 内の Remote モックが返す `result.value` を
    `TextEncoder().encode(JSON.stringify(v)).length` でバイト数比較し、
    閾値を「full の 50% 以下」とする（ベースラインは cursor 省略時の full）。
    50% は no-change 専用の保守的な回帰ゲートであり SLA ではない。
    部分変更は `items.length === 変更行数` で別ケース検証する。
  - `session.list` の呼出回数は減らない（2 回 refresh でちょうど 2 回）。
    `mergeOrderedBaseline` は `vi.hoisted` + `vi.mock` の委譲ラッパーで数え、
    before 1 回 → after 0 回をゲートにする。
  - 計測結果は `DIFF_MEASURE_JSON` 付き 1 行 JSON を stdout に出し、
    `passkey-gateway/docs/evidence/dsh-session-diff-transfer-2026-11-28.jsonl`
    へ追記する。spec 自身はファイルを書かない。

## スナップショット storage domain spec（案 A の具体化）

DSH の `defineDomain` は名前を `/^[a-z][a-z0-9_]*$/` で検証する。
先頭ハイフンは module load 時に throw するため、domain 名は
`session_list_cache`（ハイフンなし）とする。

- name: `session_list_cache`（`dsh-storage/src/backend.ts:9-10`）
- version: 1、`compatibleVersions` 省略
  （`session-projection-cache/src/spec.ts:77-106`）
- layout: `per-record`（接続ごとに 1 レコード・個別廃棄可能）
- invalidRecords: `backup-and-skip`（schema 不正のみ、
  `storage-domain/src/spec.ts:58-67`）
- table: `snapshots`、key = `sha256(principal+NUL+generation).hex` の先頭 32 文字

record 型（zod で宣言し `z.infer` で導出）:

- `identity`: `{ principal: string, connectionGeneration: int,
  formatVersion: int, savedAt: epoch ms }`
- `rows`: `record<sessionId, { updatedAt, running, agentAvailable,
  formatStatus?, blank, parentSessionId?, origin?, cwd? }>`
  （`SessionSummary` と同一フィールド。`projections` は揮発ヒントなので除外）
- `nextCursor`: opaque string（base64url JSON）

identity 検証は read path が担う。4 フィールドの完全一致と
`savedAt` の鮮度チェックを行い、不一致なら cold path（全件再計算＋put、
fail-soft）へ流す。schema 不正のみ domain の `backup-and-skip` に任せる。

retention は DSH の既存慣例（DAY_MS 単位の時間窓＋件数キャップ、
write-path prune＋起動時 one-shot sweep）に合わせる:

- `TTL_MS = 86_400_000`（24h）
- `MAX_RECORDS = 1000`
- `SWEEP_INTERVAL_MS = 3_600_000`（1h）

cursor は `randomUUID` と hash の併用が DSH の定石
（`dsh-session-query-sqlite/src/index.ts:975-1009`）。
lookup key は `sha256(principal + NUL + generation)` の先頭 32 文字とし、
`nextCursor` には `{ v, key, generation, formatVersion, savedAt,
instance: randomUUID(), scopeFingerprint }` を base64url 化して入れる。
受け取り側は decode → key/get → identity 検証の順。

## codec の実測（strict codec 懸念の解消）

インストール済み生成物
`lib/typert.remote-client.js` を node で import し、
`TYPERT_REMOTE.methods['session/list']` の codec を的直接 `safeParse` した結果:

| 入力 | loose | strict |
| --- | --- | --- |
| `{cursor:"abc"}` | PASS | PASS |
| `{cursor:123}` / `{cursor:null}` | FAIL (invalid_type) | FAIL (invalid_type) |
| `{unknownField:1}` | PASS（strip） | FAIL (unrecognized_keys) |

また result codec は `strictCodec` を持たない loose `z.object` で、
`{items:[], nextCursor:"n", removed:[], protocolVersion:2}` を渡すと
`success:true` で `{items:[]}` に strip される。

結論:

- cursor は loose / strict の両方で宣言済みの optional string であり、
  string を送る限り strict 経路でも拒否されない。
- 新 Host がレスポンスに新フィールドを追加しても旧 client は拒否せず無視する。
- したがって「旧 Host 検出時は cursor を送らない」という分岐は codec 上不要。
  初回 full の `protocolVersion` 判定に一本化する。
- リクエスト側に未宣言キーを追加すると strict 経路で拒否されるため、
  新フィールドは cursor だけに留める。

## PR 分割と依存順

| PR | 内容 | 依存 |
| --- | --- | --- |
| 1 | `src/types.ts` + typert 生成物再生成 + upgrade guide | なし |
| 2 | Host 実装（list で cursor を消費、omission 互換） | PR1 |
| 3 | Client 送信と delta-merge、cursor 永続化 | PR2 |
| 4 | follow 差分（cursor/throughSeq、gap repair、assistant） | PR3 の実測後 |

生成物は Host FaceModel から作られ wire スキーマをインライン化するため、
**型だけの PR を作らない**。wire スキーマを変える PR1/PR2/PR4 の各ゲートで
typert 再生成と `git diff --exit-code` による生成物整合チェックを必須化する
（手編集禁止）。また PR1 で upgrade guide
（`docs/upgrade-guide/v0.2.2-rc.5/` と README）を追加する。

## 第二段（follow 差分）の注意点

- list cursor は opaque 文字列、follow の seq cursor は別型
  （`SessionSeqCursor = number`、`-1` は空）として定義する。両者を混同しない。
  `afterSeq` にするなら exclusive であることを型名と JSDoc に明記する。
- `repairRequest()` は `maxMessages` / `turnWindow` しか返さないため、
  cursor を `follow()` と `repair()` の両方へ届ける経路を追加する。
- `resumeCursor` を `listener.setCursor` と同じ値で握手させ、gap repair の
  `replaceThrough` が required cursor まで到達することを維持する。
  notification は replace の後に publish する既存順序を守る。
- `assistantStream` baseline は現 revision で必ず送る（省略は即 `gateway/internal`）。
  baseline 取得と `setOrdinalCut(ordinal)` は同じ同期点で行う。
  差分で assistant 行が無い場合のクライアント側 revision 保持規則を明記する。
- `projections` baseline も follow snapshot 専用。差分化しても `asOfSeq` 付きで
  送るか、クライアント保持 baseline を再利用する明示パスを設ける。
- `restart()` は `initialRequest` を再利用するため、再接続前に最新 seq cursor を
  注入する導線が必要。ただし connection generation 変更時は cursor をリセットし
  初回 full を取得する（クライアント側 full パスと競合しないよう切り分ける）。

## スマホ PWA への配慮

service worker は assets を cache-first で配信し、BUILD ハッシュが変わらないと
更新バナーが出ない。protocol 変更は後方互換にすることで、旧 client が差分
protocol を叩いても表示が壊れないようにする。`protocolVersion` 不一致時は
full 取得＋更新案内へ誘導し、SW バナーだけを配信保証に依存しない。

## 対応済み事項と残る実測

- 前回スナップショットの storage domain spec・TTL/GC・cursor 生成は
  上記セクションで具体化した。
- strict codec の挙動は Runtime Proof で解消し、
  「旧 Host 検出時は cursor を送らない」分岐は削除した。
- 転送量計測の spec 骨格・閾値・レポート形式はテスト計画に反映した。

残る実測（上流 checkout の PR2/PR3 ゲートで実施）:

- 差分 list の転送バイト比と `mergeOrderedBaseline` 呼出回数の before/after
  （実装後の spec で計測。下記の見積もりは設計値）
- 前回スナップショットの storage 書き込みコスト

### 今この環境で追加した Runtime Proof

- 上流 checkout は workspace 直下の `.scratch/dsh-source` に実在。
  `git status` はクリーン、51 件の spec、`node_modules/.bin/vitest` あり。
  既存 spec `session-list-blank.host.spec.ts` を実行し、
  **5 tests passed**（20:06:44 JST）を確認。テスト基盤は実行可能。
- 転送バイト比の見積もりを node で計算:
  20 行の full が 4,164 B、no-change が 239 B、**比 5.7%**。
  設計書の 50% 閾値は保守的で妥当（1 行あたり約 200 B の想定）。
  これは実 wire ではなく spec 内 `result.value` の JSON 長による設計値。
- DeepSeek アカウント API の 403 の影響範囲をコードで確認:
  `/auth-api/v0/users/current` は **profile 取得専用**
  （`dsh-deepseek-account/src/details.ts:52`）。403 は
  `AccountUnauthorizedError`（401/40003）ではないため
  `{status:'failed'}` に graceful degradation し（同 :74-78）、
  認証・セッション・履歴の取得には影響しない。残高は別 path
  `/api/v0/users/get_user_summary` を使う（同 :57）。
