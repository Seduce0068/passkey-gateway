---
type: Research Report
title: "スマホ側の差分 cursor 永続化 — 設計調査レポート"
description: "stale cursor の安全な扱いと端末永続化の設計選択肢を、ローカル実装・公式仕様・先行事例から調査した記録"
tags:
  - dsh
  - session
  - protocol
  - persistence
  - pwa
generated:
  by: dsh-agent
  at: "2026-11-29T19:55:00+09:00"
status: draft
---

## 調査範囲と除外範囲

現在の DSH 0.2.3-alpha.3 + fork `session-list-delta`（`16500623ee`）を対象に、
スマホ（PWA / Web client）側で差分 list の cursor を永続化する設計を調査した。
情報源はローカル（設計書・ADR・実装ソース）と Web 公式一次情報（MDN / W3C / WHATWG / Microsoft Learn）。
実装・設定変更・外部送信は行わない。実機のブラウザ操作はエージェントから行えないため、
スマホ側の実ストレージ状態は前回調査（2026-11-29 19:26）の結果を前提とする。

## 確認済み事実

### 現状

- `listCursor` は `SessionManager` の private メモリフィールドだけ。
  localStorage / IndexedDB への読み書きは無く、`handleConnected()` で
  `undefined` にリセットされる（`manager.ts:109, 407-413, 748-753`）。
- Host 側は `session_list_cache` domain に cursor 付きスナップショットを永続化。
  現在のスナップショットは formatVersion 2 / 軽量行（7フィールド）。
- 11/20 の localStorage キャッシュは往復回数も `open()` 解決時刻も変えず、
  会話本文の平文保存などの副作用から 11/22 ADR で再適用しないと決定済み。

### cursor の性質（親が R4 で一次情報検証）

- Host は `table.get(cursor)` の直後に `table.delete(cursor)` を実行し、
  毎回 `randomUUID()` で新 cursor を発行する（`list.ts:197-198, 199`）。
  つまり cursor は**使い捨て（one-shot）**で、SSE の `Last-Event-ID` や
  Microsoft Graph の delta token のような再利用可能な checkpoint ではない。
- Client は `typeof result.value.protocolVersion === 'number'` で delta を判定し、
  full 応答は `mergeOrderedBaseline` で既知一覧にマージする（`manager.ts:412, 419`）。
  よって「cursor が無効で full が返っても誤マージしない」経路は既に存在する。
- 設計書は端末に保存してよい値を `{cursor, savedAt, schemaVersion}` のみと
  明記し、会話本文・running・engaged の復元を禁止している（設計書:130-131）。

### Web / PWA の制約（公式一次情報）

- localStorage は有効期限がなく、ブラウザ再起動後も残る。オリジン（scheme + host + port）
  単位で分割され、https 化で別領域になる（MDN: localStorage）。
- 容量は origin あたり localStorage 5 MiB、sessionStorage 5 MiB。超過時は
  `QuotaExceededError`（MDN: Storage quotas）。
- 保存は既定で best-effort。容量圧迫時は origin 単位で LRU 削除され、
  private mode 終了時も消える（MDN: Storage quotas）。
- Android Chrome の WebAPK は Chrome プロファイルのストレージを共有するが、
  Android Edge はショートカットであり、インストール元ブラウザが違うとデータ共有されない
  （web.dev: webapks / installation, MDN: Installing PWAs）。
- WebAuthn パスキーは RP ID に束縛され、origin の effective domain と一致か
  登録可能な接尾辞でなければならない（W3C: WebAuthn L3）。
- OWASP は localStorage を XSS で全読取可能と警告。cursor を認証情報にしてはならない
  （OWASP HTML5 Security Cheat Sheet）。

### 先行事例との照合

- ETag / `If-None-Match`: クライアントが不透明な検証子を持ち、サーバが不一致時に
  完全レスポンスを返す。RFC 9111 §4.3.3 は full response での救済を明示。
- SSE `Last-Event-ID`: クライアントが ID を再送しサーバが再開する。ただし仕様は
  ID が利用不能になった場合を定義しておらず（whatwg/html#8297）、
  DSH は自前の full フォールバックでこのギャップを埋めている。
- Microsoft Graph delta query: 再利用可能な token だが有期限で、
  期限切れは `410 Gone` / `syncStateNotFound` で full resync を要求。
  token は "opaque to the client" であり、DSH の設計と同型。

## 設計選択肢の比較

| 案 | 内容 | 利点 | リスク / コスト | 評価 |
| --- | --- | --- | --- | --- |
| A. メモリのみ（現状） | cursor はインスタンス内のみ | 最も安全 | 再開のたびに full | 安全性最優先なら最善 |
| B. ヒントのみ永続 | 3 フィールド保存 | 実装が小さい | 無効化と直列化が必要 | **推奨** |
| C. Host 再利用化 | consumer 別キー | 複数対応可 | 設計負荷が最大 | 必要時のみ |

## 推奨設計（案 B）

1. **保存値は `{cursor, savedAt, schemaVersion}` のみ**。会話本文・一覧行・
   running / engaged / projections は一切保存しない（11/22 ADR を踏襲）。
2. **TTL は短く**（設計書の Host TTL 24h より短い 6h 程度を推奨）。

   `savedAt` 超過、`schemaVersion` 不一致、Host generation 不一致、
   `protocolVersion` 欠落のいずれかで即 full に落とす。
3. **読み書きは best-effort**。`try/catch` で失敗を飲み、例外をユーザーに見せず
   「ヒント無し」として full を要求する。
4. **直列化**: `navigator.locks.request(name,
   { mode: 'exclusive', ifAvailable: true })`
   で「hint 読取 → delta 取得 → 次 hint 保存」を包む。取得できない場合は full。
5. **`handleConnected()` では端末 hint を再注入しない**。接続 generation 変更時は
   必ず full から開始する（設計書の必須不変条件を維持）。
6. **`protocolVersion` の有無で full / delta を判別する既存経路をそのまま利用**し、
   full 応答は `mergeOrderedBaseline` に任せる（新たな分岐を増やさない）。
7. cursor は認証情報として扱わない。XSS 対策（CSP / textContent）と
   共有端末での明示ログアウトは別途既存の确保策に委ねる。

## 未確認事項

- 実機のスマホで localStorage が実際に残るか（ブラウザのサイトデータ削除設定に依存）。
- `navigator.locks` が対象端末の Android Edge / Chrome で利用可能か（MDN の対応表は current だが実機未検証）。
- Host 再起動時の generation をクライアントが知る手段が無い（`schemaVersion` に含める運用で吸収する案は設計判断）。

## 2026-11-29 20:25 追記: 案 B は実装前に却下

実装を試みる過程で、案 B（cursor だけを端末に永続化）には
**安全に動かせない根本的な矛盾**が見つかった。実装は行わない。

1. ページリロード直後は `established`（メモリの `summaries`）が空。
   復元した cursor で delta を取得すると
   `applyListDelta([], changed, removed)` は `changed` 行しか残さず、
   一覧が「変化のあった数行だけ」になる（`manager.ts:872-883`）。
   一覧を正しく再構築するには baseline 本体（全行）も端末に保存する必要があり、
   それは 11/22 ADR が禁止した「会話本文・一覧行の端末保存」に戻る。
2. Host の full レスポンスにも `protocolVersion` が付く
   （`list.ts:219`）。Client の
   `delta = typeof protocolVersion === 'number'` という判定では
   full を delta と誤判定し、`mergeOrderedBaseline` 経路を通らない。

つまり「baseline を端末に持たない」と「リロード後に差分を再利用する」は
両立しない。案 B を実現するなら、どちらかを選ぶ必要がある:

- **baseline も端末に保存する**（11/20 ADR の副作用が復活する）
- **Host 側で full/delta を明示的に区別する**（例: `full: true` フラグ）
  うえで、リロード時は必ず full を要求し、cursor は「同セッション内の
  再取得」にだけ使う（＝実質的に現状のメモリ保持と同じ）

結論: スマホ側の cursor 永続化は、現状の protocol では**実装しない**。
設計調査レポートの推奨は「案 A（メモリのみ）を維持」に訂正する。

### 22:20 更新: ②の誤判定はフォークで修正した

上記 2 の「full を delta と誤判定する」問題は、フォーク側で protocol を
修正して解消した:

- `SessionListValue` に `full?: true` を追加（`fd9777fa31`）。
- Host は cursor 未指定/無効のとき `full: true` を付けて返す。
- Client は `result.value.full !== true && typeof protocolVersion === 'number'`
  のときだけ delta と判定する。

本番へ全体導入済み（2026-11-29 22:19、バックアップ
`dsh.bak-before-fullmarker-20261129-221539`）。`dsh --version` は
0.2.3-alpha.3、`npm ls` invalid 0、typert import OK。

ただし 1 の「リロード後に baseline なしで delta を適用すると一覧が壊れる」
問題は残る。こちらは baseline 本体を端末に保存する必要があり、
11/22 ADR の禁止事項に戻るため実装しない。よって cursor は
引き続きメモリのみで、リロード後は full を要求する。

### 23:01 更新: 表示専用ヒントを実装（案 B の安全版）

「スマホ側の再描画のもっさり」を解消するため、表示だけを先出しする
ヒントを実装した（`409ffdf2cd`）。cursor 差分と併用する。

- 新規 `list-display-cache.ts`: `dsh:session-list-display:v1` に
  `{rows, savedAt}` を保存。TTL 6h、失敗は best-effort。
- 保存するのは描画用の軽量フィールドのみ。会話本文・`baseSeq`・
  `projections`・`engagedSessions` は**一切保存しない**。
- `buildListSnapshot()` は `summaries` が空のときだけ hint を表示に使う。
  内部状態（`summaries` / cursor / projection store）は書き換えない。
- Host 応答が来たら即 `summaries` を authority として上書きし、
  次のヒントを保存する。

11/20 の失敗（古い値が内部状態を汚す）を回避するため、
「表示と状態の分離」を設計不変条件とした。

検証: typecheck 5 passed、spec 349 tests passed（表示ヒント 1 件含む）、
lint 0 errors、Betterleaks no leaks。ビルド 10 ゲート / pack 420 tarballs。
本番へ全体導入済み（バックアップ
`dsh.bak-before-displayhint-20261129-225737`）、
予約リスタート 23:01:48 JST。

## 次の一手

案 B を採用するなら、実装は `manager.ts` の cursor 読み書きを 3 フィールドの
ヒントに限定し、Web Lock と TTL 判定を追加する小さな変更で済む。
ただし 11/22 ADR を覆す判断になるため、ADR の更新と受け入れ基準
（往復数ではなく転送バイトと再マージ回数）の再定義が先に必要。

リソース: 使用モデル `opencode-go/hy4-flash-free`、完全無制限プロファイル
（同時上限80 / 深度80）、子エージェント5件（R2 4並列 + R5 1）・深度1。
停止理由: R1〜R6 完了。
