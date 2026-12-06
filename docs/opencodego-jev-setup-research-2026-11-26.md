---
type: Report
title: "opencodeGO で jev-1.14 を使う方法の調査レポート"
description: "OpenCode Console / Go の System One エンドポイント、MCP とスキルの違い、この環境の認証状態、設定提案を一次情報から調査"
tags:
  - jev
  - opencode-go
  - systemone
  - mcp
  - agent-skill
generated:
  by: "lead/swarm-unlimited"
  at: "2026-11-26T20:36:19+09:00"
verified:
  - by: "lead/r6-aggregation"
    at: "2026-11-26T20:36:19+09:00"
status: "stable"
---

## 結論

ユーザーの「JEV は opencodeGO で使える。エージェントモデルじゃないから MCP で使うらしい」という理解は、半分正しく半分誤っています。

「エージェントモデルではない」は TypeSafe の公式ドキュメントが明言しています。Jev は文章を生成するチャットモデルではなく、状態と型付き質問を受け取って確率付きの判断を返す System One decision model
です。コーディングエージェントのモデル ID を Jev に差し替える設定は存在しません。

一方で「opencodeGO で使える」経路は MCP ではなく HTTP API です。OpenCode は Jev を自社の Console / Go 経由で提供しており、Go キーで
`https://opencode.ai/inference/go/systemone/v1/systemone` に POST して `model: "jev-1.14"` を指定します。TypeSafe の生 API
キーは不要で、認証は `Authorization: Bearer $OPENCODE_API_KEY` です。Decision リクエストには `x-opencode-session` が不要なので、スクリプトから直接呼べます。

「MCP で使う」の最も近い実装はサードパーティの Jev 判断 MCP（`jkudish/jev-mcp` や `blakestone-x/jev-mcp` 等）です。TypeSafe 公式の Jev 判断用 MCP
は存在しません。`docs.typesafe.ai/mcp` は実在しますが、Mintlify のドキュメント検索基盤で、Jev の判断ツールではありません。OpenCode の公式 MCP はワークスペース管理用の
`opencode_console` で、推論ツールではありません。

この環境では設定ファイルを書き換えずに Jev を試せることを実証しました。TypeSafe の API キーを使わず、この環境に保存済みの OpenCode Go キーだけで `jev-1.14` を呼び出し、HTTP 200
と構造化された判定結果を確認しています。キーの値は出力していません。設定実行自体は直後の「調査して」という指示により未承認で、設定ファイルの変更は行っていません。

## 調査範囲と方法

- 情報源: OpenCode Console ドキュメント（Go / models / providers / mcp-servers / tools / skills / harnesses）、TypeSafe
  公式ドキュメント、GitHub のOpenCode リポジトリとコミュニティ実装、ローカルの opencode / DSH 設定（値は読まない）。
- 検索ツール: exa / tavily / web_fetch / GitHub search / ローカル読み取り。DeepSeek API バックエンドの `web_search` と `rustxng` は不使用。
- オーケストレーション: `swarm-unlimited` 完全無制限プロファイルの `swarm-research`。R1 で 6 観点、R2 で 3 観点、R4 で 2 観点を並列起動し、R6 で親が集約しました。R3 は R4
  に吸収しました。
- 同時起動は最大 6、深度 1、トータル起動数は制限なし、モデルは `hy4-flash-free` です。
- 取得日: 2026-11-26T20:20:40+09:00 を各エージェントの取得時刻として統一しました。実際の取得は同日 20:20〜20:36 の間です。
- 除外範囲: 認証情報の実値の画面出力、設定ファイルの変更、グローバル設定への書き込み。API の実呼び出しは「とりあえず GO で API キー無しでやって」という指示を受けて実施しました。

## 公式の呼び出し経路

### 2 つのエンドポイント

| 経路 | エンドポイント | 認証 | 課金 |
| --- | --- | --- | --- |
| Go 購読 | `https://opencode.ai/inference/go/systemone/v1/systemone` | Go キー | 購読の included usage（Jev は list price 換算） |
| Console 従量 | `https://opencode.ai/inference/systemone/v1/systemone` | Console API key | 従量課金 |

モデル ID の公式表記は `jev-1.14` です。`jev-1.14.0` は TypeSafe 側のドキュメントに現れますが、OpenCode のページでは `jev-1.14` に統一されています。入力は $0.042/1M
トークン、出力は無料です。

Go のプランは Go $10/月、Go Plus $40/月、Go Teams $20/人/月（2 名最小）で、いずれも decision models を利用できます。ただし decision と embedding には Go
割引がなく、月間上限は支払額相当（Go $10、Go Plus $40、Go Teams $15）です。5 時間上限は月間の 20%、週次上限は 50% で月曜 00:00 UTC にリセットされます。

### リクエスト例

公式ドキュメントの例をそのまま示します。値は公開例です。

```bash
curl https://opencode.ai/inference/go/systemone/v1/systemone \
  -H "Authorization: Bearer $OPENCODE_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "jev-1.14",
    "state": "My payments have failed for three days and I am losing sales.",
    "questions": {
      "is_urgent": {
        "type": "noul",
        "instructions": "Does this request require urgent attention?"
      }
    }
  }'
```

`state` は判断対象、`questions` は質問 ID をキーにしたマップです。質問型は `noul`（yes/no）、`choice`（選択肢）、`score`（順序付きレベル）が公式ページで確認できます。`choice` は
`criteria` に選択肢 ID と説明のオブジェクト、`score` は文字列配列を指定します。複数質問は並列に評価され、各質問 ID の下に回答が返る構造です。

公式ページにはレスポンス JSON の実例がなく、フィールド名の詳細は TypeSafe ドキュメントに委譲されています。Box 質問型は OpenCode のページには現れません。

### 実呼び出しの結果

2026-11-26 に、この環境に保存済みの OpenCode Go キーのみを使って実際に呼び出しました。TypeSafe の API キーは使っていません。キーの値は画面に出していません。

```text
認証なし: HTTP 401 {"error":{"type":"authentication_error","message":"OpenCode Go requires an API key"}}
Go キーのみ: HTTP 200
```

応答の構造は次のとおりです。`noul` は `noul` 値、`choice` は選択値と `confidence` と `probabilities` を返します。

```json
{
  "model": "jev-1.14",
  "answers": {
    "is_test": { "type": "noul", "noul": 0.96 },
    "length": {
      "type": "choice",
      "choice": "short",
      "confidence": 0.98,
      "probabilities": { "short": 0.99, "medium": 0.01, "long": 0 }
    }
  },
  "usage": {
    "input_tokens": 361,
    "output_tokens": 55,
    "cost": 0,
    "opencode": {
      "billing_source": "go",
      "list_cost": 1.516e-05,
      "allowance": 9.097e-05
    }
  }
}
```

`billing_source` が `go` で、消費は Go の allowance からの list price 換算でした。TypeSafe 側の請求は発生していません。

この環境では IPv4 経由の TLS 接続で `wrong version number` が出たため、`curl -6` で IPv6 を強制すると通りました。同じ条件のリクエストで、認証なしは 401、Go キーありは 200 です。

## MCP と Agent Skill の違い

opencode の公式ドキュメントは両者を明確に区別しています。MCP サーバは各接続サーバから来るツール名と入力を追加します。スキルは実行可能なツールではなく、再利用可能な指示を追加するものです。スキルは
`.opencode/skills/<skill-id>/SKILL.md` に置き、`description` に起動条件を書きます。

TypeSafe の公式 Agent Skill は `typesafe-ai/skills` にあり、エージェントに API の質問型・設計パターン・リクエスト構築の指針を与えます。これは MCP ツール名の定義ではありません。MCP
設定は `mcp.servers` 配下にサーバ名を置く V2 形式で、`enabled` ではなく `disabled` で無効化します。

MCP で Jev の判断をツール化した例はコミュニティにあります。`jkudish/jev-mcp` は型付き判断をそのまま MCP ツールとして公開し、`blakestone-x/jev-mcp` は classify / score
/ check / match / screen を公開します。いずれも `TYPESAFE_API_KEY` を環境変数で要求し、公式ではありません。ツール名は実装ごとに異なり統一されていません。

オーケストレーション用途のプラグインも確認しました。`nitoba/opencode-jev-router` は OpenCode 2 のツール選択を Jev に補助させるプラグインで、`TYPESAFE_API_KEY` または
`AI_GATEWAY_API_KEY` を要求します。`Loule95450/jev-free-router` は Go のモデルカタログを候補に使いますが、Jev の判断自体には `JEV_API_KEY` /
`TYPESAFE_API_KEY` が必須です。`aaronshaf/opencode-jev-orchestrator` は実在しますが archived です。第三者プラグインが Go
の認証・エンドポイントに対応しているとは限らないため、Go キーだけでの利用を前提にする場合は直接 API 呼び出しを選ぶのが確実な形です。

`jev-for-all` の `jev_delegate_light` は Jev への判断リクエストではなく、Jev が選んだ軽量チャットモデルで `opencode run` を実行する委譲ツールです。「MCP で Jev
を使う」例として引用するのは誤りです。

## この環境の状態

### opencode の設定

`~/.config/opencode/opencode.jsonc` の `mcp.servers` には 13 サーバが定義されています。`agentrouter-capabilities` は `disabled: true`
で、URL は `https://mcp.agentrouter.to`、Authorization ヘッダは `{env:AGENTIC_API_KEY}` 参照です。設定コメントには「email/phone
等のツールのみ必要時に有効化」とあります。

現行の AgentRouter の手順書は、旧 `AGENTIC_API_KEY` bearer ヘッダの接続を削除するよう指示しています。新しいホスト型 MCP は `https://mcp.agentrouter.to/`
にサインインし、`whoami` で確認します。CLI や CI では `AGENTROUTER_API_KEY` を使う形です。つまりこのエントリは旧方式の可能性が高く、そのまま有効化すべきではありません。

`opencode mcp list` は DSH workspace をカレントディレクトリにすると 13 サーバを表示します。別のディレクトリでは「No MCP servers
configured」を返すことがあり、同一ディレクトリでも実行タイミングで結果が変わります。設定ファイル自体は正常な JSONC で、V2 形式です。挙動の非決定性の原因は未確認です。

### 認証情報

`opencode auth list` は実行可能で、OpenCode Console と `opencode_console` が `stored` と表示されます。値はマスクされています。このシェルでは
`OPENCODE_API_KEY` / `OPENCODE_GO_API_KEY` / `AGENTIC_API_KEY` / `AGENTROUTER_API_KEY` / `TYPESAFE_API_KEY` はすべて `not
set` です。

`OPENCODE_GO_API_KEY` は `~/.dsh/.env` と複数プロファイルの `apiKeyEnv` から参照され、`dsh-config-export/` にもミラーされています。DSH のプロバイダ定義本体は
`OPENCODE_CONSOLE_TOKEN` を使います。`dsh-config-export/.env.example` は空値のプレースホルダ形式です。

ただし、認証情報が保存されていることは呼び出し権限を保証しません。無効キーは 401、Go 購読がない場合は 403 の `EntitlementError` が返ります。利用可否はプラン、allowance、credits が支配します。

## 推奨される組み込み方

第一選択は Agent Skill とコードからの呼び出しです。TypeSafe のスキルでエージェントに API の知識を与え、実際の判断はコードから System One エンドポイントを呼び出します。opencode の
`@opencode/ai` には決定モデル用の API と System One ルートが用意されており、`baseURL` の差し替えもコード側で可能です。

MCP ラッパーは既存の MCP クライアントから Jev の判断をツールとして呼びたい場合の任意の選択です。その場合はサードパーティ実装であることと、ツール名が統一されていないことを前提にします。

設定ファイルを書き換えずに試す手順は次のとおりです。この環境では `~/.dsh/.env` に保存済みの Go キーを読み込んで curl に渡す形で実証済みです。値は画面に出しません。

```bash
set -a
. "$HOME/.dsh/.env"
set +a
curl -6 --fail-with-body -sS \
  https://opencode.ai/inference/go/systemone/v1/systemone \
  -H "Authorization: Bearer ${OPENCODE_GO_API_KEY}" \
  -H "Content-Type: application/json" \
  -d '{"model":"jev-1.14","state":"...","questions":{"is_urgent":{"type":"noul","instructions":"..."}}}'
```

`curl -6` は、この環境で IPv4 の TLS 接続が失敗したためです。IPv6 が使える環境では不要です。

グローバル設定や `~/.dsh*` を変更する場合は事前承認が必要です。変更した場合は `dsh-config-export/` への同期とコミットまで行います。今回は呼び出しのみで、設定変更は行っていません。

## 確認できたことと未確認のこと

確認できたこと

- Jev はチャットモデルではなく System One decision model で、モデル ID は `jev-1.14`。
- Go と Console の 2 つのエンドポイント、認証ヘッダ、リクエスト形式、価格、レート制限。
- Jev 判断用の公式 MCP は存在しない。OpenCode の公式 MCP はワークスペース管理用。
- `docs.typesafe.ai/mcp` は Mintlify のドキュメント検索基盤で、Jev 判断ツールではない。
- この環境の opencode / DSH 設定構造と、認証情報の参照名。
- 設定を書き換えずに curl で試せることと、TypeSafe キー無しでの実呼び出し（HTTP 200）。
- レスポンス JSON の実構造（`noul` / `choice` / `confidence` / `probabilities` / `usage.opencode`）。
- 認証なしでは 401 になること。

未確認のこと

- この環境の Go 購読状態、allowance、credits の残量。実呼び出し時点の list_cost と allowance は確認済みです。
- サードパーティ MCP の具体的なツール名の統一仕様。
- `mcp list` の挙動が不安定な原因。
- DSH の `llm-pi-ai` が `systemone` 相当の api 値をサポートするか。
- `score` と `box` のレスポンスフィールド（今回は `noul` と `choice` のみ実証）。

## 参照

- [OpenCode Console: Go](https://opencode.ai/docs/console/go/)
- [OpenCode Console: Models（Jev）](https://opencode.ai/docs/console/models/)
- [OpenCode Docs: Providers](https://opencode.ai/docs/providers/)
- [OpenCode Docs: MCP servers](https://opencode.ai/docs/mcp-servers/)
- [OpenCode Docs: Tools / Skills](https://opencode.ai/docs/tools)
- [TypeSafe: Coding agents](https://docs.typesafe.ai/introduction/coding-agents.md)
- [TypeSafe: Agent skill](https://docs.typesafe.ai/agent-skill.md)
- [Mintlify docs MCP](https://www.mintlify.com/docs/mcp)
