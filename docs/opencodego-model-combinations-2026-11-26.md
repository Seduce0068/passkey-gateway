---
type: Report
title: "opencodeGO モデルの組み合わせ方（2026-11-26 時点）"
description: "opencode-go で利用できる 6 モデルの特性と、親エージェントとサブエージェントのモデル組み合わせ方を一次情報から整理"
tags:
  - opencode-go
  - model-selection
  - subagent
  - swarm
generated:
  by: "lead/swarm-unlimited"
  at: "2026-11-26T22:30:00+09:00"
verified:
  - by: "lead/r6-aggregation"
    at: "2026-11-26T22:30:00+09:00"
status: "stable"
---

## 結論

この環境でサブエージェントに割り当てられる opencode-go のモデルは 6 つです。推奨の組み合わせは親を `hy4-flash-free`（無料・1M コンテキスト・画像入力対応・データ保持 0
日）にし、サブエージェントは役割ごとに無料モデルを使い分け、必要なときだけ有料モデルへ上げる形です。

| 役割 | モデル | 理由 |
| --- | --- | --- |
| 親（オーケストレーション） | `hy4-flash-free` | 無料で枠を消費せず、1,048,576 コンテキストと画像入力に対応し、ZDR で学習利用もない |
| 軽量な並列調査・要約 | `beam-free` | 無料で出力 131,072 と大きく、コーディングとエージェント作業向けの MoE 推論モデル |
| 機微データを扱う調査 | `hungerg-free` | 無料で ZDR、学習利用なし、マルチモーダル |
| 長文の読解 | `deepseek-v4.1-flash` | 1M コンテキストと最大出力 384,000 に対応（有料・Go の枠を消費） |
| 推論が難しい検討 | `glm-5.3` | 推論 effort low / high / max に対応（有料・Go の枠を消費） |
| 避けるべきモデル | `iceman-contributor-free` | 無料だが training が true で、プロンプトと回答がモデル改善に使われる |

## 前提条件

- この環境の opencode CLI は 2026-11-26 に v2.3.2 から v2.4.2 へ更新しました。`opencode models` で 6 モデルすべての存在を確認しています。
- サブエージェントに指定できるモデルは `@deepseek-ai/dsh-tool-subagent/model-selection-settings` の `allowedModels` で決まります。Web プロファイルには 6
  つが登録され、agentrouter プロファイルには `hy4-flash-free` だけが登録されています。
- 明示ルートを渡すときは `provider` と `model` の両方が必須です。`reasoning_effort` だけを渡す呼び出しは子エージェントの生成前に拒否されます。
- モデル候補は `list_subagent_models` で確認します。引数なしで認可済み provider、provider を渡すとその provider の認可済みモデル、provider と model
  を渡すとそのモデルと推論レベルを返します。

## 6 モデルの特性

| モデル ID | 種別 | コンテキスト / 出力 | 特徴 |
| --- | --- | --- | --- |
| `hy4-flash-free` | 無料（期間限定） | 1,048,576 / 65,536 | Tencent Hy4 の低コスト tier。画像入力、推論 effort none / high、ZDR、学習なし |
| `beam-free` | 無料（期間限定） | 1,048,576 / 131,072 | 23B active の sparse MoE 推論モデル。データは 30 日保持、一部地域では利用不可 |
| `hungerg-free` | 無料（期間限定） | 1,000,000 / 65,536 | 2026-11-24 公開のステルス推論モデル。学習なし、ZDR |
| `iceman-contributor-free` | 無料（期間限定） | 262,144 / 131,072 | training が true。Console の `iceman-free` とは別 ID |
| `deepseek-v4.1-flash` | 有料 | 1,000,000 / 384,000 | Go 価格は入力 $0.15、出力 $0.60。月間枠 go 100 / go-plus 200 / go-teams 105 |
| `glm-5.3` | 有料 | 1,000,000 / 131,072 | Go 価格は入力 $1.40、出力 $4.40。推論 effort low / high / max。ZDR |

無料の 4 モデルはいずれも価格が $0 で、`go.monthly_usage` が null です。Go の月間枠を消費しません。公式 Go ドキュメントには、利用制限に達しても無料モデルは使い続けられると書かれています。

## 無料モデルと有料モデルの使い分け

- 通常作業は `hy4-flash-free` を既定にします。1M コンテキストと画像入力が無料で使え、データ保持も学習利用もありません。
- 並列数を増やして調査や要約を回すときは `beam-free` か `hungerg-free` をサブエージェントに割り当てます。どちらも枠を消費しません。
- 機微データを扱うなら `hungerg-free` か `hy4-flash-free` を選びます。`iceman-contributor-free` は学習利用を許可するモデルなので避けます。
- 資料が長く、384K の出力や DeepSeek の推論能力が必要なときは `deepseek-v4.1-flash` に上げます。月間枠を消費するため、常時の利用はおすすめしません。
- 難しい推論を複数の観点で検討させるときは `glm-5.3` を使います。こちらも有料です。

## 設定と呼び出し

1. モデル候補を確認します。`list_subagent_models({})` で provider を出し、`list_subagent_models({provider: "opencode-go"})` で 6 モデルを出します。
2. 必要なら推論レベルを確認します。`list_subagent_models({provider: "opencode-go", model: "opencode-go/hy4-flash-free"})`
   のように呼びます。`hy4-flash-free` は推論レベルが非 advertised です。
3. サブエージェントを起動するときは `provider` と `model` を渡します。例は `provider: "opencode-go"`、`model: "opencode-go/hy4-flash-free"`
   です。推論レベルを指定する場合は、同じ呼び出しで provider と model も渡します。
4. 別のモデルを許可リストに加えるときは、`~/.dsh/cordis.patch.yml` の `subagent-model-selection-settings` を編集します。変更したら `dsh-config-export/`
   の対応ファイルへ同期し、検証してからコミットします。

## 注意点

- 無料モデルは期間限定です。`limitedTime: true` が公式の Go ページの実装にあり、公式文書の表現も Free for a limited time です。恒久の無制限保障ではありません。
- DeepSeek 公式 API のモデル名は `deepseek-flash` です。`deepseek-v4.1-flash` は OpenCode 側の ID で、DeepSeek 公式 API にそのまま渡す ID
  ではありません。旧 `deepseek-v4-flash` は提供終了し、V4.1 Flash へルーティングされます。
- `hy4-flash-free` は DeepSeek の無料版ではなく、Tencent Hy4 ファミリの別 tier です。
- Console の `iceman-free` と Go の `iceman-contributor-free` は別 ID です。設定では Go 側の ID を使います。
- CLI アップデート後も `nvidia/deepseek-ai/deepseek-v4.1-flash` は `opencode models` に存在しません。`opencode.jsonc` の agents.general
  に残っているこの指定は実効性が未確認です。

## 調査方法と出典

- オーケストレーションは `swarm-unlimited` の完全無制限プロファイルで実行しました。R1 で観点を分け、R2 で 5 観点を並列起動し、R4 で出典を反証し、R6 で親が集約しました。同時起動は 5、深度
  1、トータル起動数に制限はありません。使用モデルは `hy4-flash-free` です。
- 検索は exa、tavily、web_fetch、GitHub 検索、Context7 を使いました。DeepSeek API バックエンドの `web_search` と `mcp__rustxng` は使っていません。
- ローカルの根拠は
  `dsh-config-export/dsh/dsh/profiles/web/cordis.patch.yml:601-617`、`dsh-config-export/dsh/dsh/profiles/headless/cordis.patch.yml:8-24`、`/home/<user>/.dsh/cordis.patch.yml:556-562`
  です。
- 公式の根拠は [OpenCode Console: Models](https://opencode.ai/docs/console/models/)、[OpenCode Console:
  Go](https://opencode.ai/docs/console/go/)、[OpenCode Go models
  API](https://opencode.ai/inference/go/v1/models)、[OpenCode Console models
  API](https://opencode.ai/inference/v1/models)、[DeepSeek
  Pricing](https://api-docs.deepseek.com/quick_start/pricing/)、[DeepSeek
  Updates](https://api-docs.deepseek.com/updates/) です。

## 未確認の事項

- `glm-5.3-flash-free` は現行の公式一覧と非推奨表のいずれにも載っていません。利用は前提にできません。
- `glm-5.3-flash` は CLI の一覧とローカルのモデル定義に存在しますが、この調査の `allowedModels` には登録されていません。
- この環境の Go 購読状態、allowance、credits の残量は確認していません。
- 無料モデルの提供終了日は公式に明記されていません。
- CLI の自動リロード設定は設定のコメントに記載がありますが、今回の実行では実動作を検証していません。
