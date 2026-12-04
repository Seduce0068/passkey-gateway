---
type: Reference
title: "サービス組み合わせ行列（2026-12）"
description: "ハーネス・MCP・外部サービス・端末の組み合わせを、クリティカルパスと状態で整理した初期行列。"
tags:
  - integration
  - matrix
  - services
  - mcp
generated: 2026-12-04T12:00:00+09:00
status: draft
---

## 状態

- **OK**: 直近に end-to-end で確認した
- **WATCH**: 動くが、バージョン差・未検証・運用上の注意がある
- **UNKNOWN**: 未検証
- **FAIL**: 現在動かない、または配備差分がある

## クリティカルパス

| 組み合わせ | 構成 | 状態 | 根拠 / 次の行動 |
| --- | --- | --- | --- |
| opencode → MCP → ツール | opencode 2.4.2 + 17 MCP + memory | OK / WATCH | config parse OK、memory `read_graph` 200。opencode 2.4.4 が公開済み |
| DSH → memory | DSH 0.2.3-alpha.3 + web/agentrouter profile + Bearer | OK | 23:25 更新・再起動、両 profile が現行トークン、`read_graph` 200 |
| DSH → mobile UI | DSH + `dsh-mobile-maxxing` 1.0.20 | OK / WATCH | 0.2.3-alpha.3 で起動・通知経路を確認。モバイル実機 UI は未確認 |
| DSH keep-alive | ローカル source 8 commits + 配備版 | **FAIL（差分）** | 配備版に keep-alive が入っていない。#3/#4、再ビルド、テスト、ベンチが必要 |
| opencode fork | `Seduce0068/opencode` 2.2.5 + 上流 2.4.4 | WATCH | ローカル差分 1 コミット。上流が進んでおり、rebase か archive |
| Gemini → memory | Gemini + memory-gw OAuth + memory-mcp | WATCH | OAuth 経路は設計済み。トークン ローテーション後の実測を再確認 |
| Gemini → Skills | Gemini Skills + アプリ全体のカスタム指示 | OK / WATCH | 適用済み。自動使用は保証されない。明示 `/` 併用 |
| Gemini API → `gemini-api` | `gemini-api` 0.5.1 + `GEMINI_API_KEY` | **FAIL（キー無効）** | `API_KEY_INVALID` / exit 3。AI Studio で再発行が必要 |
| Free / Pro 対話 → `agy` | Antigravity CLI 1.5.23 | OK | `agy models` / `agy usage` が応答。認証済み |
| Enterprise → `gemini` | Gemini CLI 0.49.0 | WATCH | 最新 0.72.0。PATH 外。Enterprise Code Assist 利用時のみ |
| Muse → brief | Muse + `muse-brief.md` | UNKNOWN | 適用済みの申告のみ。実画面での追従は未確認 |
| Muse → Secure VM → browser | Muse + Secure VM + connectors | WATCH | 公式は browser / connectors。ローカル実測は未確認 |
| Muse → Gmail / Calendar | Muse connectors | WATCH | スコープ・承認・監査を確認 |
| Muse → Tailscale → home SSH | Muse VM + Tailscale + 制限ユーザー | WATCH / UNKNOWN | コミュニティ例。専用ユーザー・鍵のみ・sudo なし・ACL が必要 |
| Muse → muse-relay | Muse + 自前 relay | UNKNOWN | 用途・認証・経路を確認 |
| Muse → memory | Muse + memory | UNKNOWN | 接続経路は未確認 |
| 家庭 → HA | Gemini/Muse → MCP relay → HA | OK（読み取り） | HA 中継は読み取り 24・書き込み 5。Access + HA トークン |
| 予定 → Google | gcalcli 4.5.1 + Personal mode + Calendar API | OK | 4 カレンダー、agenda exit 0。旧 JSON は削除、新 JSON は 600 |
| 公開面 → パスキー | 利用者 → oauth2-proxy → Pocket ID | OK | app/code/ha/search は 302。TLS 1.2 以上 |
| MCP → WAF/BIC | MCP クライアント → Cloudflare → Worker | OK | machine host の BIC skip を追加。memory-mcp は UA なしで 404/401 |
| Tunnel → ローカル | cloudflared → 14443/14445/14446/14447 | OK | HTTP/2 に固定。app 302 を確認 |
| バックアップ → 復元 | timer → external disk → restore | WATCH | 日次 OK は確認。復元の実測は未確認 |
| モデル編成 | Neon + DeepSeek + Claude | UNKNOWN | 設計のみ。クオータ・品質・レイテンシは未計測 |
| ブラウザ → userscript | Firefox/Edge + Violentmonkey + userscript | OK / WATCH | AI 概要 v0.3.0、Gemini Task v0.2.0。Android Edge は未検証 |
| jarvis → MCP | jarvis + opencode + MCP gateway | UNKNOWN | `jarvis-gw` と `passkey-gateway` の MCP 中継の重複を確認 |
| GitHub → CI | workflows + Actions | OK | public の共通 Rust CI を委譲 |
| Google Cloud → OAuth | OAuth client + Calendar API + gcalcli | OK | Personal mode。`service.json` の履歴は要ローテーション |
| Google Cloud → 監査 | `gcp-readonly-audit.py` + gcloud | OK / WATCH | 7 projects / 154 assets。high 0、medium 1（API Keys API 無効で制限未監査） |

## 相互呼び出し

| From → To | 方式 | 状態 | 根拠 / 次の行動 |
| --- | --- | --- | --- |
| DSH → opencode | ACP（`subagent-acp` → `opencode acp`） | UNKNOWN | 両方 ACP を持つ。セッション作成・prompt・cancel を実測 |
| opencode → DSH | CLI（`dsh --profile headless`） | WATCH | `dsh headless` は stdout に結果。`--json` でイベント |
| DSH → Claude Code | `dsh-subagent-claude-code` | WATCH | 0.2.3-alpha.2 依存が 0.2.3-alpha.3 で無効化中 |
| DSH → Codex | `dsh-subagent-codex` | WATCH | 同上 |
| DSH → Gemini API | LLM provider / MCP | UNKNOWN | Gemini アプリではなく API。キーと quota を確認 |
| opencode → Gemini API | LLM provider | WATCH | provider 設定と quota を確認 |
| 任意 → Gemini アプリ | プロンプトプロキシ | UNKNOWN | アプリ API は未確認。人間中継が既定 |
| Gemini アプリ → opencode / DSH | プロンプトプロキシ / Skill → memory-gw | UNKNOWN | 結果のコピペか memory 経由。自動呼び出しは未確認 |
| 任意 → Muse | プロンプトプロキシ / `muse-relay` | UNKNOWN | 公開 API は未確認。relay の用途・認証を確認 |
| Muse → opencode / DSH | プロンプトプロキシ / `muse-relay` | UNKNOWN | 逆方向も人間中継が既定 |
| 任意 → Antigravity | プロンプトプロキシ | UNKNOWN | UI/IDE。quota が厳しく自動化しない |
| Antigravity → opencode / DSH | プロンプトプロキシ | UNKNOWN | 生成物の受け渡しはファイル経由 |

- 詳細: `docs/cross-agent-invocation-design.md`
- API / CLI / ACP / MCP を優先し、UI 自動化は最後の手段。
- Muse / Antigravity / Gemini アプリは、まずプロンプトプロキシで人間中継する。

## AI 環境資産

| 組み合わせ | 構成 | 状態 | 根拠 / 次の行動 |
| --- | --- | --- | --- |
| 知識 → RAG | `knowledge` + `rag-poc` + Qdrant | WATCH | `knowledge_concepts` 56 points / 768 dims。qrels あり。`refs_full` 432k / 8 dims は検証用 |
| 政策 → RAG | `Policy_discussion_casualconversation` + `rag-poc` | UNKNOWN | 58 文書。ローカル埋め込み・別コレクション。秘密検査が必要 |
| 設定 → opencode | `grobalOpencodeSettings` → `~/.config/opencode` | WATCH | ミラー。正本との同期方向と秘密の扱いを固定 |
| 設定 → DSH | `dsh-config` → `~/.dsh` | WATCH | サニタイズ済み復元資料。実行時設定ではない |
| 保守 → ホスト | `system_all_update` → apt / snap / flatpak / rustup | WATCH | 更新前バックアップ、更新後 smoke、ロールバック |
| 品質 → CI | `workflows` → 各リポジトリ | OK | public 化済み。共有参照を復旧 |
| Jev → 判断 | Jev API → リスク分類 / 承認判定 | UNKNOWN | 外部送信・課金・バイアス・閾値。低リスクのみ |
| Lean → ゲート | Lean モデル → ゲート判定の証明 | UNKNOWN | 対象を小さく切る。`lake build --wfail` / `#print axioms` |

- 詳細: `docs/ai-environment-assets.md`
- RAG はコレクションを public / private / sensitive に分ける。
- Jev / Lean は全体の代替ではなく、判断補助と重要ロジックの検証に限定する。

## 高リスクの組み合わせ

| 組み合わせ | リスク | 次に試すこと |
| --- | --- | --- |
| OAuth + Bearer + Access + HA トークン | どの層で 401/403 になったか分からない | 各層を 1 つずつ無効化して切り分け |
| DSH alpha + plugin + MCP | バージョン差で plugin が壊れる | `dsh-mobile-maxxing` を 0.2.3 で smoke |
| memory token + 各 profile | ローテーション後に片方だけ古い | `mcp.json` / profile / 起動時刻を突き合わせる |
| WAF/BIC + MCP UA | 正常な機械通信が 403 | UA なし・ありの両方で確認 |
| Claude 枠 + Orchestrator | 一瞬でクオータが消える | 1 タスク 1〜2 回、medium/high 中心 |
| Gemini Skill + カスタム指示 | 指示の衝突 | 新規チャットで環境・文体を確認 |
| userscript + ブラウザ更新 | DOM 変更で壊れる | v0.3.0 の live test を再実行 |
| Muse VM + Tailscale/SSH | VM 外への権限拡大 | 専用ユーザー、鍵のみ、ACL、sudo なし |
| backup + 秘密 + restore | 復元時に秘密が欠ける | 復元テストと秘密の復号を確認 |

## 次のアクション

1. DSH → opencode の ACP 連携を実測する（セッション作成・prompt・cancel）。
2. opencode → DSH の `dsh headless` 連携を実測する。
3. `dsh-mobile-maxxing` 1.0.20 のモバイル実機 UI を確認する。
4. keep-alive の #3/#4 を修正し、配備差分を解消。
5. `opencode` fork を 2.4.4 と比較し、archive か rebase。
6. Gemini → memory-gw の OAuth 経路を再実測。
7. バックアップの復元テストを 1 回実施。
8. `jarvis` と `passkey-gateway` の MCP 中継の重複を整理。
9. モデル編成（Neon/DeepSeek/Claude）のクオータと品質を 1 週間計測。
10. Muse の VM / connectors / Tailscale / SSH を実測し、専用ユーザーと ACL を設計する。
11. プロンプトプロキシ Phase 1（CLI + SQLite）を試作する。

## 参照

- `docs/integration-review-design.md`
- `docs/plugin-review-policy.md`
- `docs/plugin-candidates.md`
- `docs/security-review-2026-12-03.md`
