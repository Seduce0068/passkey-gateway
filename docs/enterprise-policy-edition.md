---
type: Playbook
title: "AI 環境のエンタープライズポリシー版（新設案）"
description: "個人環境の設定・スキル・MCP・RAG・監査を、組織に持ち込める形へ分離・サニタイズ・統制するための設計。"
tags:
  - enterprise
  - policy
  - governance
  - security
  - ai-environment
generated: 2026-12-04T16:00:00+09:00
status: draft
---

## 目的

個人の AI 環境を、組織の IdP・秘密管理・SIEM・DLP・調達に合わせて
**持ち込める形**にする。個人の資格情報・データ・ホーム基盤・無料枠を
そのまま持ち込まない。

これは「設定のコピー」ではなく、**ポリシー・アダプタ・証跡のパッケージ**である。
組織の法務・セキュリティ・調達の承認を前提とする。

## 原則

1. **個人と組織を分離**する。アカウント、秘密、ドメイン、データ、ホーム基盤を混ぜない。
2. **Policy as Code**。指示・チェックリスト・CI ゲートを版管理する。
3. **最小権限**。SSO / RBAC / 短命トークン / 常時管理者なし。
4. **データ分類**。Public / Internal / Confidential / Regulated でモデル・ツールを分ける。
5. **承認済みモデル・ツールだけ**を使う。無料枠・消費者向けアプリ・キャンペーン枠を
   機密データに使わない。
6. **シャドー AI を禁止**。MCP・プラグイン・スキルは allowlist 制。
7. **監査可能**。プロンプト / 応答 / ツール呼び出し / 承認 / モデル版を記録する。
8. **人間の承認**を高リスク操作に入れる。
9. **可逆性**。ロールバック、キルスイッチ、エクスポートを用意する。
10. **可搬性**。ベンダー中立の core と、組織固有の adapter を分ける。

## エディション

| エディション | 用途 | 含むもの |
| --- | --- | --- |
| **Personal** | 現在の個人環境 | 個人アカウント、無料枠、ホーム基盤、個人ナレッジ |
| **Enterprise Core** | 組織の共通基盤 | ポリシー、テンプレート、スキル、MCP アダプタ、CI、監査 |
| **Enterprise Adapters** | 組織固有 | IdP、秘密管理、SIEM、DLP、プロキシ、モデルゲートウェイ |
| **Regulated Profile** | 規制・機密 | ローカル / 専用テナント、外部 egress なし、監査強化 |
| **Evaluation Profile** | 検証 | 公開データのみ、サンドボックス、本番アクセスなし |

## 持ち込めるもの

- `AGENTS.md` の共通部分（言語・正確性・安全・Git・検証・MCP 原則）
- ベンダー中立のスキル（ライセンス確認済み・固定版）
- レビュー方針・チェックリスト（統合・セキュリティ・プラグイン・可搬性）
- 能力ベースのモデルルーティング（planner / worker / reviewer / retrieval）
- CI テンプレート（public の `workflows`）
- 読み取り専用の監査スクリプト（GCP / inventory / signals）
- プロンプトプロキシ設計（UI のみのサービス向け人間中継）
- RAG のアーキテクチャ（コレクション分離、ACL、評価）
- 文書・ADR の形式

## 持ち込まないもの

- 個人の API キー、OAuth トークン、Cookie、SSH 鍵、パスキー
- 個人の GCP プロジェクト、Cloudflare ゾーン、ドメイン、Tailscale、
  自宅サーバ、Pocket ID
- 個人のナレッジ / RAG コーパス（Policy メモ、雑談、日記）
- 個人向けの無料枠・キャンペーン枠・消費者向けアプリ
  （Gemini アプリ、Muse、Antigravity の個人利用）
- 個人の自動化タイマー・通知・ホーム連携
- 未承認の MCP / プラグイン / スキル / スクレイピング
- ライセンス不明のコード・データ・画像・モデル
- 個人の意見・未公開の議論・契約情報

## 推奨リポジトリ構成

```text
enterprise-ai-env/
  README.md
  POLICY.md                 # 全体方針
  AGENTS.md                 # 組織の共通指示
  profiles/
    minimal/
    regulated/
    evaluation/
  skills/                   # 承認済み・固定版
  mcp/
    allowlist.yaml
    templates/
  models/
    routing.yaml
    approval.md
  rag/
    architecture.md
    acl.md
    eval.md
  ci/
    workflows/
  audit/
    inventory/
    gcp/
  templates/
    data-classification.md
    model-approval.md
    mcp-approval.md
    exception.md
    risk-acceptance.md
    incident.md
  adapters/
    idp/
    secrets/
    siem/
    dlp/
    proxy/
```

- `core/` はベンダー中立。`adapters/` は組織固有。
- 秘密は置かない。プレースホルダのみ。
- `profiles/` で規制・検証・最小構成を切り替える。

## データ分類と許可

| データ分類 | モデル | ツール | ログ | 承認 |
| --- | --- | --- | --- | --- |
| **Public** | 承認済みクラウドモデル | allowlist | 標準 | 不要 |
| **Internal** | DPA 締結済みクラウドモデル | allowlist + DLP | プロンプト / 応答 | チームリード |
| **Confidential** | 専用テナント / 学習利用なし / リージョン固定 | 私設エンドポイントのみ。外部 MCP 禁止 | 全文監査・マスキング | セキュリティ |
| **Regulated** | ローカル / 専用環境、外部 egress なし | エアギャップ | 改ざん防止・長期保持 | コンプライアンス |

- 無料枠・消費者向け・キャンペーン枠は **Public 以外に使わない**。
- 迷ったら 1 段階上（より厳しい分類）で扱う。

## モデル承認チェック

| 項目 | 確認すること |
| --- | --- |
| 提供者 | 法人契約、DPA、subprocessor、監査報告 |
| モデル | 版、リージョン、context、tool 対応 |
| データ | 学習利用、保持、ZDR、削除、エクスポート |
| セキュリティ | 認証、暗号化、テナント分離、脆弱性対応 |
| 制限 | レート、クォータ、利用可能地域、禁止用途 |
| コスト | 単価、上限、予算、アラート |
| 運用 | 廃止予定、移行先、フォールバック |
| 証跡 | 承認日、承認者、評価結果、期限 |

- 版を固定する。`latest` を本番で使わない。
- パイロットは Evaluation Profile で、公開データだけを使う。

## MCP / プラグイン / スキル承認

- 出所、ライセンス、メンテナ、最終更新、既知の CVE。
- 権限（fs / shell / network / secrets）、egress 先、sandbox。
- 実行時の `npx` / `uvx` / `curl | bash` を禁止し、固定版を使う。
- allowlist に載っていないものは実行しない。
- 書き込み・実行・外部送信を持つものは、人間の承認を必須にする。
- 監査用に SBOM / provenance / ハッシュを残す。

## アイデンティティと秘密

- SSO / SAML / SCIM、RBAC、最小権限。
- 管理者は常設にせず、必要時の昇格（break-glass）と監査。
- 秘密は組織の secret manager。個人キーを持ち込まない。
- 短命トークン / OIDC workload identity を優先。
- ローテーション、失効、インシデント時の一括無効化を用意する。
- 秘密をプロンプト・リポジトリ・ログに出さない。DLP で検出する。

## ネットワークとサンドボックス

- egress は allowlist。外部 MCP / API / モデルを明示的に許可する。
- 個人のトンネル（Tailscale など）や自宅サーバを持ち込まない。
- 実行はコンテナ / サンドボックス。ホスト mount、docker socket、
  無制限 network を避ける。
- TLS、プロキシ、CASB / SWG の既存統制に合わせる。

## ログと監査

- データ分類ごとに、プロンプト / 応答のログ可否を決める。
- PII / 秘密のマスキング、保持期間、閲覧権限。
- ツール呼び出し、承認、モデル版、トークン数、コストを記録する。
- SIEM へ転送し、異常（大量出力、外部送信、権限昇格）をアラートする。
- 監査用の evidence pack を四半期ごとに作る。

## 人間の承認

次の操作は、モデルに任せず人間の承認を必須にする。

- 認証・認可・権限変更
- 決済・購入・契約
- 公開 API・本番設定・データ削除
- 大規模移行・一括変更
- 法務・コンプライアンスの最終判断
- 外部送信・公開

## RAG の統制

- テナント / データ分類ごとにコレクションを分離する。
- ACL を反映した検索（ACL-aware retrieval）。越境検索をしない。
- 埋め込みプロバイダの承認（学習利用・保持・リージョン）。
- 文書の削除・更新をインデックスへ反映する。
- 評価（qrels / recall / nDCG）と鮮度管理。
- 個人のコーパスを持ち込まない。

## 持ち込み手順

1. **棚卸し**: 個人環境の資産を分類する（core / adapter / 個人 / 不要）。
2. **サニタイズ**: 秘密、個人データ、個人アカウント、未承認ライセンスを除く。
3. **マッピング**: 組織の IdP、secret manager、SIEM、DLP、モデルゲートウェイへ対応付ける。
4. **ポリシー検査**: チェックリストとレビュー委員会。
5. **パイロット**: Evaluation Profile、公開データのみ。
6. **段階展開**: minimal → regulated。
7. **監査**: evidence pack、例外登録、リスク受容。
8. **個人連携の撤去**: 個人トンネル、個人キー、個人タイマーを止める。

## 準備チェックリスト

- [ ] ポリシー所有者とレビュー委員会
- [ ] データ分類とデータマップ
- [ ] モデル inventory / 承認
- [ ] MCP / スキル inventory / allowlist
- [ ] SSO / RBAC / break-glass
- [ ] secret manager / ローテーション
- [ ] SIEM / DLP / ログ保持
- [ ] egress allowlist / プロキシ
- [ ] サンドボックス / ホスト分離
- [ ] RAG の ACL / テナント分離
- [ ] インシデント対応 / キルスイッチ
- [ ] バックアップ / 復元
- [ ] 教育 / 周知
- [ ] evidence pack
- [ ] パイロット結果

## 最小構成（MVEE）

最初から全部作らない。次で始める。

- `AGENTS.md` の共通部分
- 承認済みスキル 10〜15 件
- 承認済み MCP 3〜5 件
- モデルルーティング（planner / worker / reviewer）
- CI ゲート（fmt / test / secret scan / policy check）
- 読み取り専用監査（inventory / cloud）
- データ分類、モデル承認、MCP allowlist、例外登録
- Evaluation Profile でのパイロット

## アンチパターン

- 個人の設定・キー・データをそのままコピーする。
- 無料枠・消費者向けアプリ・キャンペーン枠を機密データに使う。
- 「一時的」な個人トンネルを持ち込む。
- 未承認の MCP / プラグイン / スキルを入れる。
- プロンプト / 応答をマスキングなしで保存する。
- 例外を口頭で許し、記録しない。
- ロールバック / キルスイッチがない。
- ポリシーを一度作って更新しない。

## 次の行動

1. `enterprise-ai-env` の skeleton を作る（README / POLICY / templates）。
2. 現在の `~/.agents` から **core 候補**を抽出し、個人要素を除く。
3. 架空の組織（IdP / secret manager / SIEM / DLP）を想定した tabletop を行う。
4. ライセンス・DPA・データ分類の法的確認を経る。
5. Evaluation Profile でパイロットし、evidence pack を作る。

## 関連

- `docs/portability-and-exit-design.md`
- `docs/ai-environment-assets.md`
- `docs/plugin-review-policy.md`
- `docs/integration-review-design.md`
- `docs/gcp-readonly-audit.md`
- `docs/security-review-2026-12-03.md`
