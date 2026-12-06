---
type: Report
title: "opencodeGO のクオータ消費計算・モデル別クオータ・キャンペーン調査"
description: "OpenCode Go の枠消費の仕組み、モデルごとの月次枠、現在の期間限定キャンペーンとこの環境の使用状況を一次情報から整理"
tags:
  - opencode-go
  - quota
  - campaign
  - usage
generated:
  by: "lead/swarm-unlimited"
  at: "2026-11-26T22:42:00+09:00"
verified:
  - by: "lead/r6-aggregation"
    at: "2026-11-26T22:42:00+09:00"
  - by: "lead/r6-aggregation-2026-11-27"
    at: "2026-11-27T00:38:00+09:00"
status: "stable"
---

## 結論

opencodeGO の有料モデルは、全モデルで共通の月次枠を消費します。消費率は「使用額 ÷
そのモデルの月次リミット」で求め、5時間枠は月次枠の20%、週次枠は50%です。現在無料の4モデルは枠を消費しませんが、いずれも期間限定です。この環境の使用状況は5時間3%、週次1%、月次0%で、いずれも制限に達していません。

## クオータ消費計算

- 5時間制限は月次枠の20%です。枠を初めて使った時点から5時間続きます。
- 週次制限は月次枠の50%です。毎週月曜 00:00 UTC（日本時間 月曜 09:00）にリセットされます。
- 月次枠は、新しい請求期間が始まったときにリセットされます。カレンダー月ではありません。
- 消費率の例は公式ドキュメントに「$1.50 of usage on a model with a $15 limit uses 10% of your monthly allowance. So does $6 on a model
  with a $60 limit.」とあります。
- 単価は1Mトークン単位で、Go・Go Plus・Go Teams で共通です。入力・キャッシュ読み取り・出力の単価がそれぞれ定義されています。
- モデルを切り替えても月次枠は共通です。Go Teams では各メンバーが個別の枠を持ちます。
- 正確な消費額は各リクエストのレスポンスに含まれる `opencode.allowance` を累積して管理します。単価・乗数・context による上乗せは参考情報であり、合計額を求める明示的な算術式は公式原文にありません。

### 乗数とcontext による上乗せ

- `deepseek-v4.1-flash` と `deepseek-v4-pro` は平日（月曜から金曜）の UTC 01:00–04:00 と 06:00–10:00 に適用される `factor: 2`
  の乗数を持ちます。日本時間では 10:00–13:00 と 15:00–19:00 です。
- `gemini-4-argon` は、`date >= 2026-12-01` で `factor: 2` の乗数を持ちます。50%割引は 2026-11-30 までと明記されています。
- `grok-4.7` は context が 200,000 を超えると、入力 $2 → $4、キャッシュ読み取り $0.5 → $1、出力 $6 → $12 に上がります。
- オフピーク時に `factor: 1` が明記されているわけではありません。この点は未確認です。

## モデルごとの月次枠

単位はリクエスト数ではなく、公式 API 価格での利用額（ドル相当）です。全27の有料モデルで `go-teams = go + 5` が成り立ちます（親が API レスポンス全件で検証）。

| 月次枠（go / go-plus / go-teams） | モデル |
| --- | --- |
| 100 / 200 / 105 | `deepseek-v4.1-flash` |
| 200 / 400 / 205 | `glm-5.3` |
| 60 / 240 / 65 | `hy3`, `hy4`, `longcat-2.5` |
| 60 / 180 / 65 | `glm-5.3-flash`, `kimi-k2.7-code`, `kimi-k3.1-pro`, `minimax-m3`, `qwen3.7-plus` |
| 60 / 120 / 65 | `mimo-v2.6-flash`, `muse-spark-1.2-contributor`, `muse-spark-1.3-contributor` |
| 30 / 120 / 35 | `gemini-4-argon`, `hy4-preview` |
| 30 / 90 / 35 | `qwen3.8-flash` |
| 20 / 80 / 25 | `minimax-m3.1-flash` |
| 15 / 60 / 20 | `deepseek-v4-pro`, `grok-4.7`, `gpt-5.6-luna`, `gpt-6-luna`, `claude-haiku-5-5`, `kimi-k3`, `mimo-v2.6-pro`, `step-5-preview`, `qwen3.8-max`, `qwen4-max` |
| なし（月次枠を消費しない） | `beam-free`, `hungerg-free`, `hy4-flash-free`, `iceman-contributor-free` |

Go プランは Go $10/月、Go Plus $40/月、Go Teams $20/メンバー/月（2名最低）です。この環境は Go プラン（$10/月）のサブスクに加入済みです（ユーザー確認、2026-11-27）。

## 現在のキャンペーン

- 無料の4モデルはいずれも dev ブランチの `go-models.ts` で `requests: Infinity`、`allowance: Infinity`、`limitedTime: true` です。UI
  では上限なしを「∞」で表示し、バーは最大位置で描画します。
- 公式ドキュメントの表現は「Free for a limited time」です。終了日は明示されておらず、永続保障もありません。モデル一覧や利用制限は変更され得ると明記されています。
- `fresh: true` は「New／新着」バッジ、`featured: true` はグラフの既定表示対象を制御します。New バッジは無料・有料の別を示すものではありません。デプロイ済みページと dev の定義で New
  対象に差があるため、単一の真値として扱いません。
- 割引には明示期限があるものもあります。Gemini 4 Carbon と Gemini 4 Argon の50%割引は 2026-11-30 まで、Gemini 3.8／3.7／3.6 Flash の50%割引は 2026-12-31
  までです。
- 直近の退役モデルはLongCat-2.0（2026-11-22）、GLM 5.2（2026-11-19）、Gemini 3.1 Pro（2026-11-17）、DeepSeek V4 Flash（2026-10-26）です。DSH
  設定に残っていた `glm-5.2` と `longcat-2.0` は現行 API に存在しません。
- DeepSeek 公式は 2026-09-10 に V4 Flash 系の退役を表明し、2026-10-17 に V4.1-Flash-1017 へ更新しました。OpenCode 側の Deprecation 日と DeepSeek
  側の退役表明は別事象です。
- データの扱いはモデルごとに異なります。Hy4 flash Free は保持0日、HungerG Free は学習なし、Beam Free は30日保持、Iceman Contributor Free は Not ZDR
  でプロンプトと回答が改善利用されます。

## この環境の使用状況

保存済みの `OPENCODE_GO_API_KEY` を Bearer ヘッダに設定し、`GET https://opencode.ai/inference/go/v1/usage` を `curl -6`
で実呼び出ししました。キーの値は画面に出していません。最新の取得は 2026-11-27T01:11:27+09:00 です。

| メーター | status | percent | resetsAt（UTC） |
| --- | --- | --- | --- |
| rolling（5時間） | ok | 0% | 2026-11-26T19:51:44.000Z |
| weekly | ok | 1% | 2026-11-30T00:00:00.000Z |
| monthly | ok | 0% | 2026-12-24T14:40:38.000Z |

いずれも `rate-limited` ではなく、余裕があります。usage エンドポイントは使用率パーセントのみを返し、残額や credits 残高は含みません。無効キーは HTTP 401、Go の対象外キーは HTTP
403（EntitlementError）です。このメーターは Go プラン（$10/月）のサブスク枠の使用状況です（プランはユーザー確認、2026-11-27）。

## 推奨される次の一手

- 無料キャンペーンは終了し得るため、本番の固定利用は有料モデルを前提にします。期限が明示されている割引は、境界日をまたぐ前にモデル一覧を再確認します。
- 消費管理は `opencode.allowance` の累積を根拠にします。ピーク時間帯と context 閾値による上乗せがあるモデルは、測定時点を記録します。
- 機微データを扱う場合は、HungerG Free と Hy4 flash Free を選びます。Beam Free と Iceman Contributor Free は避けます。

## 調査方法と出典

- オーケストレーションは `swarm-unlimited` の完全無制限プロファイルで実行しました。R2 で4観点を並列起動し、R4 で親が一次情報を反証し、R6
  で集約しました。同時起動は4、深度1、トータル起動数に制限はありません。使用モデルは `hy4-flash-free` です。
- 検索は exa、tavily、web_fetch、GitHub 検索、Context7 を使いました。DeepSeek API バックエンドの `web_search` と `mcp__rustxng` は使っていません。
- 主な出典は [OpenCode Console: Go](https://opencode.ai/docs/console/go/)、[OpenCode Go models
  API](https://opencode.ai/inference/go/v1/models)、[OpenCode Go usage
  API](https://opencode.ai/inference/go/v1/usage)、[OpenCode Console:
  Models](https://opencode.ai/docs/console/models/)、[go-models.ts](https://raw.githubusercontent.com/anomalyco/opencode/dev/services/site/src/component/go-models.ts)、[limits-graph.tsx](https://raw.githubusercontent.com/anomalyco/opencode/dev/services/site/src/component/limits-graph.tsx)、[DeepSeek
  Updates](https://api-docs.deepseek.com/updates/) です。
- 取得日時は 2026-11-26T22:36:43+09:00 を起点とし、各子の取得時刻は 2026-11-26T13:37:36Z から 22:40:14+09:00 の範囲です。

## 未確認の事項

- この環境の Go プラン（$10/月）の allowance 実額と credits 残高。プラン自体は Go と確認済みです（2026-11-27）。
- 無料4モデルの終了日、およびオフピーク時の `factor: 1` の明記。
- 合計額を求める明示的な算術式。公式原文にはなく、レスポンスの `opencode.allowance` を累積する方法が推奨されています。
- デプロイ済みページの Included models 表は途中で切り詰められ、全32行の New バッジ対象を確認できていません。

## 2026-11-27 追記: MCP 経由の確認と補足

### MCP 経由の利用量（Runtime Proof）

OpenCode Console MCP の `get_usage` を直接呼び出して確認しました。

- 全期間: 309,430 requests、cost_usd 51.00795485 ドル。
- 直近30日: 299,256 requests、cost_usd 45.86181099 ドル。
- 全期間のモデル別コスト上位は `deepseek-v4.1-flash` 42.14 ドル、
  `glm-5.3` 6.82 ドル、`deepseek-v4-pro` 1.65 ドルです。
- `budgets` は空配列です。公式 Budgets 文書は
  「Without any budget, spend is unlimited.」と明記しており、
  ワークスペースに支出上限が未設定であることを示します。
- ただし Go プランの allowance は Budget とは別枠です。MCP の
  `get_usage` が返す `subscription: false` は Go 加入の有無を
  示すものではなく、この値から従量払いと推測したのは誤りでした。
  ユーザー確認により、この環境は Go プラン（$10/月）のサブスクに
  加入済みです（2026-11-27）。このフィールドの正確な意味は未確認です。

### MCP `list_models` の制約

OpenCode built-in プロバイダ（109 モデル）の `list_models` は
`model_id` / `name` / `enabled` / `available` のみを返します。
cost tiers、limits、capabilities はレスポンスに含まれません。
各モデルのクオータ数値は MCP 経由では取得できず、公式の
`/console/go#limits` と `/docs/console/models/` が一次情報です。

### 公式 free モデルは12件

`/docs/console/models#free-models` には12件が掲載されています。
前文の「無料の4モデル」は Go ページの Included models で上限 ∞ と
表示される4モデルを指します。両者は範囲が異なるため区別します。

- 掲載12件: Hy4 flash Free、DeepSeek V4.1 Flash Free、
  MiMo-V2.6-Flash Free、Nemotron 3.5 Lightning Free、
  Nemotron 3.5 Super VL Free、Big Pickle、Tidepool Alpha Free、
  Seaglass Alpha Free、Iceman Free、Beam Free、Flint 40B Free、
  Jev 1.13 Free。
- いずれも公式は「free on OpenCode for a limited time」と記載し、
  終了日は明記していません。
- MCP の一覧では、Hy4 flash Free と DeepSeek V4.1 Flash Free を
  含む10件が `enabled=true` / `available=true` でした。
  `unlimited` という ID のモデルは一覧に存在しません。

### 価格と割引の再確認

R4 の別エージェントが公式ページを再取得しました。

- `deepseek-v4.1-flash` は60%割引で入力 0.12、出力 0.48、
  キャッシュ読み取り 0.0024 ドル（1M tokens 単位、定価は
  0.30 / 1.20 / 0.006 ドル）。
- `glm-5.3` は60%割引で 0.56 / 1.76 / 0.104 ドル。
  `glm-5.3-flash` は割引なしの 0.15 / 0.50 / 0.03 ドル。
- `deepseek-v4-pro` は 1.74 / 3.48 / 0.145 ドル。
- `gpt-6-luna` は context 272K tokens を境に二段階です。
  272K 以下は 0.10 / 0.50 / 0.01 / 0.125 ドル、
  超過は 0.20 / 0.75 / 0.02 / 0.25 ドルです。
- DeepSeek と GLM の60%割引の期限は本文に記載がなく未確認です。
  期限が明記されているのは Gemini 系のみです。

### 相反情報の整理

- R4 の子エージェントは `Kimi K3.1 Pro` の上限を 15 / 60 ドルと
  報告しましたが、直接引用がありません。前文の API 全件検証では
  60 / 180 ドルであり、そちらを維持します。
- 同じ子は `GLM-5.2` も現行モデルとして挙げましたが、前文のとおり
  退役済み（2026-11-19）で現行 API には存在しません。
- 公式の $15 / $60 は計算例であり特定モデルの上限ではありません。
  上限値は `/console/go#limits` の表を優先します。

### 取得日時と方法

- 取得日時は 2026-11-27T00:32:32+09:00 から
  2026-11-27T00:37:30+09:00 の範囲です。
- オーケストレーションは `swarm-unlimited` の完全無制限プロファイル
  （同時起動4、深度1、トータル制限なし）で実施しました。
- 出典: [OpenCode Console: Go](https://opencode.ai/docs/console/go/)、
  [Go limits](https://opencode.ai/console/go#limits)、
  [OpenCode Console: Models](https://opencode.ai/docs/console/models/)、
  [Budgets](https://opencode.ai/docs/console/budgets/)、
  [Models](https://opencode.ai/docs/models/)。

## 2026-11-27 追記2: 「$30 表示なのに月間100%」の矛盾調査

### 矛盾調査の結論

矛盾は課金バグではなく、**表示される「利用額」と Go クオータの
「重み付け消費」が別の量**だったことが原因です。公式メンバーが
GitHub issue #42985 で「metering bug ではなく仕様」と明言しています。

- Go は全有料モデルで **1 つの allowance を共有**します。
- 各モデルは **月額上限で定義された重み付け係数**で消費します。
  公式例では $15 上限モデルは $60 上限モデルの **4 倍速**です。
- 旧 Console の利用額グラフは **重み付け前の生ドル成本**を
  表示していました。このため「$30 表示 vs 100%」が矛盾して見えます。

### 「$30 → 100%」の具体的な説明

ユーザー報告は「先月はほぼ deepseek-v4.1-flash のみ、Console 表示は
$30、月間クオータは 100%」。公式の計算例は単純比
（$1.50 / $15 = 10%、$6 / $60 = 10%）です。

- 現在の deepseek-v4.1-flash の上限は $100（Go）です。
  $30 の生コストなら単純比では 30% であり 100% になりません。
- **当時の上限が $15 だった**なら係数 4 で $30 × 4 = $120 となり、
  $60 プランの上限を超えて 100% に達します。
- 2026-10-30 に $100/$200/$105 と $80/$160/$85 の間で
  往復した履歴（commit 34aaa90 / ca68fde / 4fdea64）があり、
  上限変更が重み付けを変えた可能性があります。
- **「$30 ÷ 0.6 × factor 2」のような具体的換算式は
  公開 docs にもソースにも存在せず未確認**です。割引・乗数
  の詳細はサーバ側の実装で公開されていません。

### $60 / $500 の出所

- **$60**: 公式 docs の計算例（$6 / $60 = 10%）と、他モデルの
  月額上限（GLM-5.2 / GLM-5.3-Flash / Hy4 など）に現れる数値
  です。deepseek-v4.1-flash の上限ではありません。
  2026-11-21 に GLM 5.3 と DeepSeek V4.1 Flash へ
  60% 割引が適用された（commit cd5752f）ため、
  「割引率 60%」との混同も考えられます。
- **$500**: git history にも現在値にも現れません。
  GLM-5.3 の旧上限は $15 / $120 / $20（commit fb67e33 で
  $100 / $200 / $105 へ引き上げ）で、$500 は確認できませんでした。
  Go Teams は常に Go より $5 高く、$500 とはなりません。

### 本番 API と docs の価格の違い

- `GET /inference/go/v1/models` の deepseek-v4.1-flash は
  input $0.15 / output $0.6 / cache read $0.003 で、
  平日 UTC 01–04 / 06–10 に `factor: 2` の乗数が付きます。
- これは catalog の `opencode-go` エントリの値で、
  Console 従量課金の 60% off 後価格（$0.12 / $0.48 /
  $0.0024）とは **別プロバイダの別データ**です。
- 割引はコードで計算されず、catalog の cost 値として
  格納されています。
- 乗数 `factor: 2` は `packages/core/src/models-dev.ts` では
  `service_tier` / `date` のみに適用され、時間帯指定の
  `utc_days` / `utc_hours` はローカル計算では無視されます。
  実際の課金・allowance への反映はサーバ側で未確認です。

### 矛盾調査で未確認の事項

- 実際の `opencode.allowance` / `list_cost` と
  `/zen/go/v1/usage` の `percent` を同一リクエストで
  突き合わせる実測。クオータを消費するため未実施です。
- 「$30 → 100%」の正確な換算式（サーバ側実装非公開）。
- 旧 Console グラフが表示していた値が
  `cost` か `list_cost` か。`cost` は Go 上限内では $0 です。
- 表示スコープの違い（personal keys のみ vs workspace 全体）
  が影響した可能性（issue #42985 のコメント）。

### 訂正

- 前文 :165–167 の `kimi-k3.1-pro` = 60 / 180 ドルは誤りです。
  本番 API では **60 / 120 / 65** でした。
- 前文 :49 の `glm-5.3` = 200 / 400 / 205 は Go Plus の値です。
  Go は **100**、Go Plus 200、Go Teams 105 が正です
  （dev `go-models.ts` と一致）。

### 出典

- [issue #42985（公式メンバーの説明）](https://github.com/anomalyco/opencode/issues/42985#issuecomment-6315013778)
- [go.mdx: usage
  limits](https://github.com/anomalyco/opencode/blob/6c26549955966e333ae15764477c2e549776d85e/services/site/src/docs/content/console/go.mdx#L129-L130)
- [inference.mdx: cost / allowance /
  list_cost](https://github.com/anomalyco/opencode/blob/6c26549955966e333ae15764477c2e549776d85e/services/site/src/docs/content/console/api/inference.mdx#L170)
- [go-models.ts](https://raw.githubusercontent.com/anomalyco/opencode/dev/services/site/src/component/go-models.ts)
- [models-dev.ts: multiplier
  処理](https://github.com/anomalyco/opencode/blob/6c26549955966e333ae15764477c2e549776d85e/packages/core/src/models-dev.ts#L520)
- 取得日時: 2026-11-27T01:38:43+09:00 から 2026-11-27T01:45:51+09:00
- オーケストレーション: `swarm-unlimited` 完全無制限プロファイル
  （同時起動 5、深度 1、トータル制限なし、使用モデル
  `hy4-flash-free`、追加課金操作なし）

## 2026-11-27 追記3: 実測による換算式の確定

ユーザーの承認を得て、1 回だけ inference リクエストを投げて
`opencode.allowance` / `list_cost` / `cost` を取得しました。
API キーは画面に出していません。取得時刻は
2026-11-27T08:46:14+09:00 以降です。

### 実測値

`deepseek-v4.1-flash`、`max_tokens: 1`、安定した
`x-opencode-session` ヘッダを付けて実行しました。

- `usage.cost`: **0**（Go 枠内のため残高請求なし）
- `opencode.billing_source`: **`go`**
- `opencode.list_cost`: **0.00000525 ドル**
- `opencode.allowance`: **0.00000315 ドル**
- トークン: input 31、output 1、reasoning 1、cache_read 0
- リクエスト前後のメーターは rolling 0% / weekly 1% / monthly 0% で
  変化なし（極小額のため percent 丸めで 0 のまま）。

### 換算式

`allowance / list_cost = 0.6` でした。すなわち
**`allowance = list_cost × 0.6`** です。私が追記2で
提示した「`list_cost ÷ 0.6 × factor 2`」という仮説は
**逆方向だったため却下**します。

`list_cost` は API 定価で計算されています。

- input: 31 × $0.15 / 1M = 0.00000465 ドル
- output: 1 × $0.6 / 1M = 0.0000006 ドル
- 合計: 0.00000525 ドル（実測値と一致）
- allowance: 0.00000525 × 0.6 = 0.00000315 ドル（実測値と一致）

### 「$100 と言われるが $60 という情報もある」の真の理由

Go の月額上限 $100 は**定価 $100 分**ではなく、
**定価 × 0.6 = 割引後 $60 分**の利用に対応します。
$100 は `list_cost` 建ての表示、$60 は `allowance` 建ての
実質的な消費上限です。2026-11-21 の 60% 割引
（commit cd5752f）と整合します。

追記2の「$60 は計算例と他モデルの上限」という説明は
一因にすぎませんでした。実測により、割引率 60% が
上限の実質値そのものに反映されていることが分かりました。

### ユーザー報告の説明（改訂）

Console の「$30」表示が `list_cost`（定価）だとすると、
`allowance = $30 × 0.6 = $18` で、$100 limit の 18% です。
100% にはなりません。しかし当時の上限が $15 だったなら
$18 / $15 = 120% となり 100% に達します。
2026-10-30 の上限往復履歴と、公式メンバーが
issue #42985 で説明した重み付け（$15 上限は $60 上限の
4 倍速）と整合します。

### 未確認

- `factor: 2` が適用される時間帯（平日 UTC 01–04 / 06–10）
  の実測。今回は UTC 23:46 で適用時間外でした。
- Console UI の「$30」が `list_cost` か別フィールドか。
  クライアント側でどの値を表示しているかは未確認です。
