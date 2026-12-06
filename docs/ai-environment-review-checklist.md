---
type: Reference
title: "AI 環境レビュー チェックリスト"
description: "月次インベントリと四半期の観点レビューを、読み取り専用のコマンドと判断基準で実施する。"
tags:
  - ai-environment
  - review
  - checklist
  - operations
generated: 2026-12-04T10:15:00+09:00
status: approved
---

## 使い方

- 月次: 30 分。インベントリを実行し、差分と警告だけを見る。
- 四半期: 2〜3 時間。事前調査で選んだ観点をスコアリングし、改善を 3〜5 件に絞る。
- 新規プラグイン・MCP・モデル・スキル・大型アップデートがあれば随時。
- 個人リポジトリの棚卸しは `docs/personal-repos-review.md` で**別レビュー**として実施する。

```bash
cd /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway
python3 scripts/ai-env-inventory.py
```

レポート: `~/.local/share/ai-env-review/YYYY-MM.md`

## 0. 観点の事前調査（四半期の最初）

四半期レビューの前に、30〜60 分で今回の観点を決める。11 観点はスターターセットで、固定ではない。

- [ ] 公式 changelog / docs を読む（opencode / DSH / MCP / Agent Skills / モデル提供元）
- [ ] コミュニティの最近の議論を 3〜5 件確認（GitHub Issues / Discussions / Releases / ブログ）
- [ ] 内部の不満・失敗・インシデントを列挙
- [ ] フレームワークと照合（ISO/IEC 25010 / OWASP ASVS / WCAG / Nielsen / SRE Golden Signals）
- [ ] アンチパターン集を確認（MCP / プロンプト / エージェント設計 / セキュリティ）
- [ ] 前回の観点を残す / 削る / 追加する
- [ ] 8〜12 個に絞り、理由・根拠・重みを書く
- 例: `docs/ai-environment-review-2026-Q4-dimensions.md`

### Dimension Brief

| 観点 | 選んだ理由 | 根拠 | 重み |
| --- | --- | --- | --- |
|  |  |  |  |

## 週次（30〜45 分）

- [ ] 公式 changelog / release notes（opencode / DSH / MCP / Agent Skills / モデル提供元）
- [ ] GitHub Issues / Discussions / Releases
- [ ] コミュニティの新パターン（一次情報で裏取り）
- [ ] シグナルを 0〜3 件に絞り、`docs/ai-env-improvement-log.md` に 1 行で記録
- [ ] `watch` / `test` の期限切れを処理
- [ ] 採用は月次に回す（週次では決めない）

```bash
python3 scripts/ai-env-signal-scan.py
gh release list -R sst/opencode --limit 5
gh release list -R deepseek-ai/deepseek-harness --limit 5
gh release list -R modelcontextprotocol/modelcontextprotocol --limit 5
```

## 月次（30 分）

- [ ] インベントリの `WARN` を確認
- [ ] 週次シグナルと改善ログの未処理（watch / test）を確認
- [ ] 前月との差分（スキル数、MCP 数、AGENTS.md サイズ、プラグイン）
- [ ] 新しいプラグイン・スキル・MCP・モデルの有無
- [ ] Claude / Neon / DeepSeek のクオータ消費と high-value 比率
- [ ] opencode / DSH / MCP / モデル提供元の changelog を確認
- [ ] 今月感じた不便（起動、応答、操作、表示、通知）
- [ ] 改善を 1〜3 件だけ選ぶ
- [ ] 選んだ改善を TODO か issue に置く

## 四半期（2〜3 時間）

### 1. スコアリング

各観点を 1〜5 で評価し、根拠を 1 行で書く。前回比（↑ / → / ↓）も付ける。
以下はスターターセット。Step 0 の Dimension Brief で選んだ観点に置き換える。

- [ ] 快適さ
- [ ] 美しさ
- [ ] 整頓性
- [ ] 効率性
- [ ] 機能性
- [ ] プラグイン
- [ ] 設定
- [ ] 品質
- [ ] 公式ベストプラクティス
- [ ] コミュニティ
- [ ] 乖離 / アンチパターン

### 2. 整頓性

- [ ] `~/.agents/skills` が正本になっている
- [ ] `~/.config/opencode/skills` などの旧パスに複製が残っていない
- [ ] Antigravity の symlink が壊れていない
- [ ] 重複スキル ID がない
- [ ] バックアップ・一時ファイルが放置されていない
- [ ] 命名が一貫している（kebab-case、日付、接頭辞）
- [ ] 生成物と手動ファイルが分離されている

```bash
find ~/.config/opencode/skills ~/.claude/skills -maxdepth 2 -name SKILL.md 2>/dev/null
find ~/.gemini/config/skills -maxdepth 1 -type l ! -exec test -e {} \; -print 2>/dev/null
find ~/.agents ~/.config/opencode ~/.dsh ~/.dsh-agentrouter -name '*.bak*' 2>/dev/null | wc -l
```

### 3. 効率性

- [ ] `~/.agents/AGENTS.md` が 200 行 / 15 KB 以内
- [ ] `~/.config/opencode/AGENTS.md` が肥大化していない
- [ ] スキル数が増えすぎていない（目安 80 以下）
- [ ] MCP サーバ数が増えすぎていない（目安 25 以下）
- [ ] 未使用の MCP・スキル・プラグインがない
- [ ] モデル/フォールバックが増えすぎていない
- [ ] 並列化・キャッシュ・コンテキスト圧縮が効いている

### 4. 機能性

- [ ] `opencode mcp list` が成功
- [ ] `dsh --profile web --dump-config` が成功
- [ ] 主要 MCP（memory / context7 / exa / tavily / firefox）が動く
- [ ] 主要コマンド（`/swarm`、`/cross-review` 等）が動く
- [ ] 認証切れ・タイムアウトが常態化していない

```bash
opencode mcp list
dsh --profile web --dump-config >/dev/null; echo "dsh rc=$?"
```

### 5. プラグイン・スキル・設定

- [ ] プラグインの用途・保守状況・権限を確認
- [ ] 各サービスの新着/著名プラグイン・スキル・コマンド・エージェント・MCP を候補に出した
- [ ] 不要な候補を理由付きで却下した
- [ ] スキルが既存と重複せず、旧パスの複製で正本を上書きしていない
- [ ] スキルの `description` trigger を新規セッションで試した
- [ ] OSS プラグイン/スキルの上流追従・固定・パッチを確認した
- [ ] ベースツールの fork が最小パッチで、配備差分を記録している
- [ ] バージョンが固定されている（`@latest` を避ける）
- [ ] 競合・重複したプラグインがない
- [ ] 設定が正本（`~/.agents` / `mcp.json`）と一致
- [ ] 秘密情報が設定・ログ・履歴にない
- [ ] `mcp-sync --check` / `--check-dsh` の差分が説明済み

```bash
grep -rn '@latest' ~/.config/opencode/opencode.jsonc ~/.dsh/profiles/web/cordis.patch.yml ~/.agents/mcp.json
rust-script ~/.agents/bin/mcp-sync.rs --check-dsh
```

参照: `docs/plugin-review-policy.md` / `docs/plugin-candidates.md`

### 6. 快適さ・美しさ

- [ ] 起動・応答が遅くない
- [ ] TUI のキーバインド・通知・エラー表示が分かりやすい
- [ ] テーマ・ステータスライン・出力の整形が一貫
- [ ] プロンプト・ドキュメントの見た目が読みやすい
- [ ] 集中を切る不要な通知・確認がない

### 7. モデル編成とクオータ

- [ ] オーケストレーターは Neon（high 既定、xhigh は難所だけ）
- [ ] ワーカーは DSH + DeepSeek V4.1 Flash（high 既定、max は難所/失敗後だけ）
- [ ] ワーカーの `reasoningEffort` が high になっている
- [ ] Claude は高リスク用途だけ（1 タスク 1〜2 回、medium/high 中心）
- [ ] Claude の残量を確認（Pro の独立枠。トライアル不可）
- [ ] AI credits の自動消費が `Never`（意図しない限り）
- [ ] Antigravity の Orchestrator 設定（planner / executor）を確認
- [ ] DeepSeek のピーク時間と ZDR を確認
- [ ] モデル名・バージョン・thinking level をレビュー記録に残す
- [ ] 規約・データ利用（Google / Anthropic / DeepSeek）を確認
- [ ] モデルキャンペーンの追跡と終了日を確認（`docs/model-campaign-tracker.md`）

詳細: `docs/model-orchestration-review-design.md`

### 7.5 人間向け UI 指示

- [ ] ブラウザ操作の指示は、最新 UI を web grounding した
- [ ] 対象サービス・版・プラン・言語・端末を特定した
- [ ] 公式ヘルプ / リリースノート / 実画面の 2 つ以上を突き合わせた
- [ ] 確認日・証拠 URL・確信度を記録した
- [ ] 画面が違う場合の分岐と停止条件を書いた
- [ ] ログイン・OTP・パスワードを自動化していない
- [ ] 30 日以上前の手順を再利用していない

詳細: `docs/ui-grounding-for-human-instructions.md`

### 7.6 ナレッジ・RAG・形式検証

- [ ] RAG コーパスに commit / date / license / sensitivity の manifest がある
- [ ] public / private / sensitive のコレクションが分離されている
- [ ] 秘密・個人情報をクラウド埋め込みへ送っていない
- [ ] 埋め込みモデルと次元が固定され、変更時に qrels を再評価した
- [ ] RAG の query API は read-only で、ローカルまたはゲート内にある
- [ ] 古い文書を引かない（`stale_after` / 再 ingest）
- [ ] Jev は低リスクの判断補助に限定し、閾値と人間レビューがある
- [ ] Lean は対象を小さく切り、`lake build --wfail` と `#print axioms` を記録した

詳細: `docs/ai-environment-assets.md`

### 8. 端末

#### PC（Kubuntu）

- [ ] OS / カーネル / ブラウザの更新
- [ ] ディスク暗号化とバックアップ
- [ ] UFW の有効化と許可ルール
- [ ] SSH の公開範囲と鍵
- [ ] sudo の対話認証
- [ ] ブラウザ拡張の権限と不要拡張
- [ ] ローカル秘密のパーミッション（600 / 700）

#### Android

- [ ] OS / セキュリティ パッチ
- [ ] ブラウザ（Edge）と拡張の権限
- [ ] アプリ権限（位置情報・マイク・カメラ・通知）
- [ ] パスキーと画面ロック
- [ ] 紛失時の回復手段

### 9. 共通

- [ ] パスキーの登録端末とバックアップ
- [ ] 回復コード・非常用メール
- [ ] サブスクの更新日と支払い方法
- [ ] 証明書の期限（30 日以内なら更新）
- [ ] オフサイト バックアップの最終成功
- [ ] インシデント後の再発防止が反映済み

### 10. 品質・公式・コミュニティ

- [ ] 主要リポジトリのテスト/チェックが通る
- [ ] AGENTS.md の参照リンクが切れていない
- [ ] 古い文書・古いバージョン表記がない
- [ ] opencode / DSH / MCP / Agent Skills の公式推奨と照合した
- [ ] モデル提供元の changelog / deprecation を確認した
- [ ] GitHub Issues / Discussions / Releases を確認した
- [ ] コミュニティの新パターンを一次情報で裏取りした
- [ ] アンチパターン（下記）に該当していない

### 11. 自己改善ループ

- [ ] 週次シグナルの未処理がない
- [ ] `watch` の期限切れがない
- [ ] `test` の実験ノートが結果まで書かれている
- [ ] 採用 / 却下 / 退役が改善ログに反映されている
- [ ] 1 四半期の採用は 3〜5 件に収まっている

### 12. 組み合わせ・統合

- [ ] クリティカルパスを 5〜10 本列挙した
- [ ] 各経路を end-to-end で 1 回通した
- [ ] 認証の許可・拒否・期限切れを確認した
- [ ] タイムアウト・429・停止時の挙動を確認した
- [ ] モデル/plugin/MCP/API のバージョン整合を確認した
- [ ] 新規・変更の組み合わせをペアワイズ/3 要素で試した
- [ ] 失敗モード（FMEA）と次アクションを記録した
- [ ] Muse の connectors / スコープ / 承認 / 監査を確認した
- [ ] Muse の Tailscale / SSH は専用ユーザー・鍵のみ・sudo なし・ACL
- [ ] Muse の memory / MCP 経路は未確認として扱った
- [ ] 証拠にバージョン・環境・結果を残した

参照: `docs/integration-review-design.md` / `docs/service-combination-matrix.md`

### 13. 可搬性・脱出性

- [ ] 正本（AGENTS / skills / MCP / profile / docs）がハーネス非依存の形式にある
- [ ] 同じスキルを 2 ハーネスで実行した
- [ ] 同じ MCP サーバを 2 ハーネスで使った
- [ ] RAG を CLI / MCP で検索し、同じコレクションから引用付きで返した
- [ ] セッションをエクスポート / 復元した
- [ ] 設定をテンプレートから再生成し、差分を説明できる
- [ ] 秘密をキーリング / env から復元できる
- [ ] 旧ハーネスなしで 1 日過ごせる
- [ ] ハーネス固有機能がクリティカルパスにない
- [ ] 移行ランヘン（評価 → パイロット → カットオア → 検証 → 退役）がある
- [ ] 新環境の bootstrap を dry-run / apply で試した
- [ ] スコアカードが 10/14 以上

参照: `docs/portability-and-exit-design.md`

### 14. クラウド状態（Google Cloud）

- [ ] `gcp-readonly-audit.py` を実行した
- [ ] 対象プロジェクトと組織を確認した
- [ ] high / medium の所見を triage した
- [ ] API 無効で未監査の項目を記録した
- [ ] 監査のために API を有効化していない
- [ ] 公開 IAM / 公開バケット / 開放ファイアウォールを確認した
- [ ] サービスアカウントのユーザー管理鍵を確認した
- [ ] 課金・クォータ・監視の状態を確認した

参照: `docs/gcp-readonly-audit.md`

### 15. スクリプトの言語選択

- [ ] 所有スクリプトを Rust / Python / Shell に分類した
- [ ] Rust 化の条件（200 行以上、監査、定期実行、単一バイナリ）を満たすか確認した
- [ ] 外部 skill の同梱スクリプトを Rust 化していない
- [ ] installer / systemd / docker / caddy の glue を Shell のままにした
- [ ] Rust 化は 1 本ずつではなく、共通 CLI への統合を検討した
- [ ] 旧 Python の `--json` を fixture にした
- [ ] 並行実行で差分を確認した
- [ ] 二重実装を恒久化していない

参照: `docs/rust-conversion-assessment.md`

### 16. エンタープライズ版

- [ ] 個人アカウント・秘密・ドメイン・データを分離した
- [ ] データ分類（Public / Internal / Confidential / Regulated）を決めた
- [ ] 承認済みモデル・MCP・スキル・プラグインの allowlist がある
- [ ] 無料枠・消費者向けアプリ・キャンペーン枠を機密データに使っていない
- [ ] SSO / RBAC / 短命トークン / secret manager にマッピングした
- [ ] SIEM / DLP / ログ保持 / マスキングを決めた
- [ ] egress allowlist / プロキシ / サンドボックスを決めた
- [ ] RAG の ACL / テナント分離を決めた
- [ ] 高リスク操作の人間承認を決めた
- [ ] 例外登録・リスク受容・キルスイッチ・ロールバックがある
- [ ] Evaluation Profile でパイロットした
- [ ] evidence pack を作った

参照: `docs/enterprise-policy-edition.md`

## アンチパターン早見表

- [ ] AGENTS.md の肥大化
- [ ] スキルの重複・旧パス複製
- [ ] MCP の増殖・未使用
- [ ] `@latest` の未固定
- [ ] 秘密情報の混入
- [ ] 過剰な権限
- [ ] 観測不能な失敗
- [ ] モデルの増えすぎ
- [ ] 命名の不統一
- [ ] 古い文書・リンク切れ
- [ ] 生成物・バックアップの追跡
- [ ] 手作業の定常化

## レポート雛形

```markdown
# AI 環境レビュー YYYY-QN

## バージョン
- opencode:
- DSH:
- Node / Python:

## スコア
| 観点 | 前回 | 今回 | 根拠 |
| --- | --- | --- | --- |

## 良かった点
-

## 指摘
| ID | 観点 | 重大度 | 根拠 | 対応 | 期限 |
| --- | --- | --- | --- | --- | --- |

## 次の四半期の改善（3〜5件）
-
```
