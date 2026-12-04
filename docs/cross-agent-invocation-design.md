---
type: Playbook
title: "エージェント相互呼び出しの設計（ACP・CLI・プロンプトプロキシ）"
description: "opencode / DSH / Muse / Antigravity / Gemini アプリなどの相互呼び出しを、ネイティブ経路から人間中継までのはしごで整理する。"
tags:
  - agents
  - integration
  - acp
  - mcp
  - relay
  - terms
generated: 2026-12-04T13:20:00+09:00
status: approved
---

## 目的

opencode、DSH、Muse、Antigravity、Gemini アプリなどを**相互に呼び出す**必要がある。
ただし、すべてに API があるわけではなく、規約・認証・クォータの壁もある。
「どこまで自動化し、どこから人間に渡すか」を固定する。

## 原則

1. **公式 API / SDK を最優先**する。次に CLI、MCP、ACP、ファイル受け渡し。
2. **UI しかないサービスをスクレイピングで自動化しない**。
3. 規約・クォータ・地域制限を回避しない。
4. 資格情報を代理サービスに預けない。認証の境界は人間に残す。
5. 自動化できない部分は、**ユーザーに明確な指示を出す**（プロンプトプロキシ）。
6. 人間にブラウザ操作を依頼するときは、**先に最新 UI を web grounding する**。
7. どの経路でも、タスク ID・入力・出力・失敗を監査できるようにする。

## 全体像

```text
opencode（対話の親）
  ├─ CLI  → dsh --profile headless
  ├─ MCP  → ツール / memory / gateway
  └─ 依頼 → プロンプトプロキシ

DSH（ワーカー / 並列の親）
  ├─ ACP  → opencode acp
  ├─ subagent → Claude Code / Codex
  ├─ API  → Gemini API
  └─ 依頼 → プロンプトプロキシ

プロンプトプロキシ（人間中継）
  ├─ Muse
  ├─ Antigravity
  └─ Gemini アプリ
```

- **opencode** は対話と最終判断に向く。重い並列作業は DSH に渡す。
- **DSH** は ACP / subagent / MCP のハブに向く。
- **Gemini API** はモデル呼び出し。**Gemini アプリ**とは別物として扱う。
- **Muse / Antigravity / Gemini アプリ**は、まずプロンプトプロキシで人間中継する。

## 呼び出しのはしご

| 層 | 方式 | 使う場面 | 例 |
| --- | --- | --- | --- |
| L0 | 公式 API / SDK | API がある | Gemini API、opencode server、DSH SDK |
| L1 | CLI / サブプロセス | ローカルで完結する | `opencode run`、`dsh --profile headless` |
| L2 | MCP / ACP | ツールとして公開する | opencode ACP、DSH `subagent-acp`、MCP ツール |
| L3 | ファイル / キュー | 非同期・疎結合 | `.agent-bridge`、共有ワークスペース |
| L4 | ブラウザ自動化 | UI のみ。**明示承認時だけ** | Playwright / Firefox MCP |
| L5 | 人間中継（プロンプトプロキシ） | 規約・認証・UI の壁が高い | Muse、Antigravity、Gemini アプリ |

**L4 は最後の手段**。ログイン・資格情報・決済・送信を自動化しない。
L4 を使う場合も、ユーザーの明示的な同意とレート制限を必須にする。

## 現状の相互呼び出し経路

| From → To | 方式 | 状態 | 根拠 / 次の行動 |
| --- | --- | --- | --- |
| DSH → opencode | ACP（`subagent-acp` → `opencode acp`） | UNKNOWN | 両方 ACP を持つ。セッション作成・prompt・cancel を実測 |
| opencode → DSH | CLI（`dsh --profile headless`） | WATCH | `dsh headless` は stdout に結果。`--json` でイベント |
| opencode → DSH | MCP / ACP | UNKNOWN | DSH を MCP サーバ化する経路は未確認 |
| DSH → Claude Code | `dsh-subagent-claude-code` | WATCH | 0.2.3-alpha.2 依存が 0.2.3-alpha.3 で無効化中 |
| DSH → Codex | `dsh-subagent-codex` | WATCH | 同上 |
| opencode → Claude Code | CLI | WATCH | `claude` CLI の非対話モードを確認 |
| opencode → Codex | CLI | WATCH | `codex` CLI の非対話モードを確認 |
| DSH → Gemini API | LLM provider / MCP | UNKNOWN | Gemini アプリではなく API。キーと quota を確認 |
| opencode → Gemini API | LLM provider | WATCH | provider 設定と quota を確認 |
| 任意 → Gemini アプリ | プロンプトプロキシ | UNKNOWN | アプリ API は未確認。人間中継が既定 |
| 任意 → Muse | プロンプトプロキシ / `muse-relay` | UNKNOWN | 公開 API は未確認。relay の用途・認証を確認 |
| 任意 → Antigravity | プロンプトプロキシ | UNKNOWN | UI/IDE。quota が厳しく自動化しない |

### ACP の位置づけ

- ACP（Agent Client Protocol）は JSON-RPC over stdio。
- DSH は **サーバ**（`packages/acp`）と **クライアント**（`subagent-acp`）の両方を持つ。
- opencode は **サーバ**（`opencode acp`）を持つ。
- したがって **DSH → opencode** は ACP で接続できる可能性が高い。
- 逆方向（opencode → DSH）は、まず `dsh headless` の CLI 連携で十分か確認する。
- DSH の `subagent-acp` は **1 run = 1 プロセス**。同じ子セッションへ追加入力はできない。
  複数ターンが必要なら opencode の server API か `opencode run --session` を使う。

DSH 側の設定例（未検証）:

```yaml
- id: subagent-acp-opencode
  name: '@deepseek-ai/dsh-subagent-acp'
  config:
    providerName: opencode
    command: opencode
    args: ['acp']
    permission: reject
```

- `permission: reject` は、子の許可要求を自動承認しない。
- opencode 側の認証・モデル・作業ディレクトリは子プロセス側で解決される。
- まずは読み取りタスクで試し、書き込み・削除・送信は許可しない。

## プロンプトプロキシ（meet-proxy）

UI しかない、または規約上自動化できないサービス向けの**人間中継**。
エージェントがプロンプトを作り、ユーザーが対象アプリへ貼り付け、結果を戻す。

### 向くサービス

- Muse（アプリ / WhatsApp / Secure VM）
- Antigravity（IDE。quota が厳しい）
- Gemini アプリ（コンシューマー版。API ではない）
- その他、公開 API がない、または規約が自動化を禁じるサービス

### 向かないサービス

- 公式 API がある（Gemini API、opencode、DSH）
- CLI で完結する（Claude Code、Codex）
- 認証情報を代理で扱う必要がある
- 決済・送信・削除を自動で実行する

### エンベロープ

```json
{
  "id": "mp-20261204-0001",
  "source": "opencode",
  "target": "muse",
  "goal": "この記事の要点を 5 行でまとめる",
  "context": "URL と本文の抜粋",
  "constraints": [
    "日本語",
    "推測は推測と書く",
    "秘密情報を含めない"
  ],
  "expected": "markdown",
  "ui_grounding": {
    "service": "Muse",
    "version": "2026-12",
    "locale": "ja-JP",
    "device": "Android",
    "evidence": [
      "https://official.example/help/...",
      "https://official.example/releases/..."
    ],
    "verified_at": "2026-12-04T13:40:00+09:00",
    "confidence": "confirmed",
    "labels": ["設定", "接続", "保存"],
    "fallback": "「設定」が見えない場合は、右上のプロフィールから開く"
  },
  "ttl_seconds": 86400,
  "created_at": "2026-12-04T13:20:00+09:00"
}
```

### API（案）

| メソッド | パス | 内容 |
| --- | --- | --- |
| POST | `/v1/tasks` | タスク作成。プロンプトと手順を返す |
| GET | `/v1/tasks` | 一覧。`target` / `status` で絞る |
| GET | `/v1/tasks/{id}` | 状態・プロンプト・結果 |
| POST | `/v1/tasks/{id}/result` | ユーザーが貼り付けた結果を登録 |
| POST | `/v1/tasks/{id}/cancel` | 中止 |
| GET | `/healthz` | 死活 |

### CLI（案）

```bash
meet-proxy submit --source opencode --target muse \
  --goal "この記事の要点を 5 行でまとめる" \
  --context-file /tmp/context.md

meet-proxy next --target muse
meet-proxy result mp-20261204-0001 --file /tmp/result.md
meet-proxy list --status waiting_user
```

### UI グラウンディング

人間にブラウザ操作を依頼する前に、最新の UI を確認する。

- 公式ヘルプ、リリースノート、公式スクリーンショット、公開ページの実ブラウザ確認を使う。
- 版・プラン・言語・端末を特定する。
- 2 つ以上の証拠を突き合わせる。一致しなければ「未確認」とする。
- 確認日と証拠 URL を `ui_grounding` に残す。
- `confidence` が `unverified` 以下なら、手順を出さず「現在の画面を確認」から始める。
- 30 日以上経過した手順は再確認する。
- 詳細: `docs/ui-grounding-for-human-instructions.md`

### ユーザーへの指示

`submit` は次のような文を出す。ユーザーはこれを読んで、対象アプリへ貼る。
手順には、確認日・版・分岐・停止条件を含める。

```text
[Muse への依頼]
この手順は 2026-12-04 時点の UI を確認済みです（Android / ja-JP）。
1. 下のプロンプトを Muse アプリに貼り付けてください。
2. 結果をコピーし、`meet-proxy result mp-20261204-0001 --file result.md` で戻してください。
3. 秘密情報は貼らないでください。送信・決済・削除は Muse 側の承認に従ってください。

[画面が違う場合]
- 「設定」が見えない場合は、右上のプロフィールから開いてください。
- 手順と違う画面が出たら、操作を止めて、表示されている文言を共有してください。

--- prompt ---
あなたは Muse として振る舞ってください。...
--- end ---
```

### セキュリティ

- **localhost バインド**（`127.0.0.1`）とローカル Bearer トークン。
- トークンは `~/.config/meet-proxy/token`（0600）。リポジトリに置かない。
- プロンプト生成前に秘密パターンを検査し、検出時は拒否またはマスクする。
- 監査ログはタスク ID、source、target、状態遷移、時刻、本文のハッシュだけ。
  本文を既定で保存しない。
- TTL と最大プロンプト長を設定する。無期限のキューを作らない。
- ログイン・Cookie・パスワードを預からない。ブラウザを自動操作しない。
- 送信・購入・削除・設定変更は、プロキシではなく対象サービス側の承認に委ねる。

### 規約の確認

- 対象サービスの利用規約で、自動化・代理操作・スクレイピングが禁止されていないか。
- API があるのに UI 自動化を使わない。
- クォータ・課金・地域制限を回避しない。
- 不明な場合は「人間中継のみ」に倒す。

## 導入フェーズ

| フェーズ | 内容 | 完了条件 |
| --- | --- | --- |
| 0 | エンベロープと手順を文書化 | この文書 |
| 1 | CLI + SQLite。サーバなし | `submit` / `next` / `result` / `list` が動く。`ui_grounding` 必須 |
| 2 | ローカル HTTP + 最小 Web UI | ブラウザでキューを処理できる |
| 3 | MCP ツール化 | opencode / DSH から直接 `meet-proxy` を呼べる |
| 4 | アダプタと評価 | Muse / Gemini アプリ / Antigravity で 1 週間試す |

**Phase 1 はサーバを作らない**。ファイルと CLI で十分に検証できる。
HTTP サーバは、複数クライアント・複数端末が必要になってから作る。

## 評価指標

- 1 タスクあたりのユーザー操作回数
- 依頼から結果までの時間
- 失敗・差し戻し率
- 秘密パターンの検出・マスク件数
- 規約上の懸念が出た件数
- API 経由と比べたコスト・品質

API がある経路をプロキシで置き換えない。
プロキシは「API がない / 規約が許さない」場合だけ。

## アンチパターン

- コンシューマーアプリをスクレイピングして自動操作する
- Cookie やパスワードをプロキシに保存する
- ユーザーの確認なしに送信・購入・削除を実行する
- API があるのに UI 自動化を使う
- タスク ID なしで結果だけをやり取りする
- プロンプトに秘密情報を入れる
- キューを無期限に貯める
- 規約を読まずに「便利だから」で接続する
- 古い記憶やスクリーンショットでブラウザ操作を指示する
- 確認日・版・言語を書かずに手順を出す
- 画面が違うのに「おそらくこう」で進める

## 関連

- `docs/integration-review-design.md`
- `docs/service-combination-matrix.md`
- `docs/muse-capabilities-and-review.md`
- `docs/ui-grounding-for-human-instructions.md`
- `docs/ai-info-collection-method.md`
- `docs/security-review-2026-12-03.md`

## 参照

- [Agent Client Protocol](https://agentclientprotocol.com/)
- [opencode](https://opencode.ai/)
- [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness)
