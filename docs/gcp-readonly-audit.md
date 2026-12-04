---
type: Playbook
title: "Google Cloud の読み取り専用監査"
description: "gcloud でプロジェクト・IAM・API・サービスアカウント・資産・課金・監視を読み取り専用で棚卸しし、変更なしで状態を把握する。"
tags:
  - google-cloud
  - audit
  - read-only
  - iam
  - security
generated: 2026-12-04T13:45:00+09:00
status: approved
---

## 目的

Google Cloud の状態を、**変更を加えずに**把握する。
プロジェクト、IAM、API、サービスアカウント、API キー、資産、課金、ログ、監視を
1 回の実行で収集し、Markdown と JSON に残す。

## 安全原則

- **読み取り専用**。`create` / `update` / `delete` / `enable` / `disable` を呼ばない。
- API を有効化しない。無効な API は「未監査」として記録する。
- サービスアカウントキーの文字列、API キーの文字列、Secret の値を取得しない。
- 出力はローカル（`~/.local/share/gcp-audit/`、0700 / 0600）。
- 認証は既存の `gcloud auth` を使う。新しい資格情報を作らない。
- 実行スクリプトは、許可した読み取りコマンド以外を拒否する。

## 使い方

```bash
# すべてのアクセス可能なプロジェクト
python3 scripts/gcp-readonly-audit.py

# 特定のプロジェクトだけ
python3 scripts/gcp-readonly-audit.py --project adroit-weaver-516616-h1

# 出力先を指定
python3 scripts/gcp-readonly-audit.py --out /tmp/gcp-audit
```

出力:

```text
~/.local/share/gcp-audit/YYYY-MM-DD-HHMMSS/
  report.md
  summary.json
  raw/
    _global/
    <project>/
```

## 収集するもの

| 分類 | コマンド例 | 内容 |
| --- | --- | --- |
| プロジェクト | `gcloud projects list/describe` | ID、名前、番号、状態、親 |
| 組織 / フォルダ | `organizations list`、`folders list` | 組織、フォルダ、IAM |
| IAM | `projects get-iam-policy`、`organizations get-iam-policy`、`folders get-iam-policy` | 公開メンバー、owner/editor |
| API | `services list --enabled` | 有効な API |
| サービスアカウント | `iam service-accounts list` | メール、無効化、鍵メタデータ |
| SA 鍵 | `iam service-accounts keys list` | ユーザー管理鍵、90 日超 |
| SA IAM | `iam service-accounts get-iam-policy` | 公開メンバー |
| API キー | `services api-keys list` | 表示名、作成日、API ターゲット、IP、referrer |
| 資産 | `asset search-all-resources` | Cloud Asset Inventory の全資産 |
| リソース IAM | `asset search-all-iam-policies` | リソース単位の公開 IAM / 過剰権限 |
| 課金 | `billing accounts list`、`billing projects describe` | 課金アカウント、有効/無効 |
| ログ | `logging sinks list`、`logging metrics list` | sink、metric |
| 監視 | `monitoring policies list`、`uptime list-configs`、`dashboards list` | アラート、uptime、dashboard |
| Compute | `compute project-info describe`、`firewall-rules list` | クォータ、ファイアウォール |
| Storage | `storage buckets list`、`buckets get-iam-policy` | バケット、公開 IAM |
| その他 | `run`、`container`、`sql`、`pubsub`、`dns`、`artifacts`、`functions`、`secrets` | 有効な API の範囲で列挙 |

## 判定

| 重大度 | 例 |
| --- | --- |
| high | プロジェクト / バケット IAM の `allUsers`、サービスアカウントの owner/editor、0.0.0.0/0 から 22/3389/3306/5432/6379/27017 への許可、360 日超の SA 鍵 |
| medium | API キーの API ターゲット未設定、API キー制限が未監査、90 日超の SA 鍵、無効なログ sink / アラート |
| low | 課金無効、uniform bucket-level access 無効、365 日超の API キー |

## 初回監査（2026-12-04）

| 項目 | 結果 |
| --- | --- |
| アカウント | `keitaonodera0903@gmail.com` |
| プロジェクト | 7 |
| 組織 | 1（`keitaonodera0903-org`） |
| 資産 | 154 |
| high | 0 |
| medium | 1 |
| low | 5 |
| コマンドエラー | 0 |

### 主な所見

- **medium**: `mineral-brand-475004-n0` に API キーが 1 件あるが、API Keys API が
  無効のため制限を確認できない。API を有効化するのは変更なので、今回は未監査として記録。
- **low**: 5 プロジェクトで課金が無効。個人検証用なら想定内。
- API キー 2 件は `generativelanguage.googleapis.com` に限定されている。
- サービスアカウント 3 件、ユーザー管理鍵 0 件。
- 公開 IAM、公開バケット、インターネット開放ファイアウォールは検出されず。

## 制約

- アクセス可能なプロジェクトだけを対象にする。組織全体の非表示プロジェクトは含まない。
- Cloud Asset Inventory が無効なプロジェクトでは、資産の網羅性が落ちる。
- API が無効なサービスは列挙できない（例: API Keys API、Run、GKE、SQL）。
- 組織ポリシー、VPC Service Controls、Access Transparency は未収集。
- 課金額・予算・コスト配分は未収集（Billing export が必要）。
- Secret Manager の値、API キー文字列、SA 秘密鍵は取得しない。

## 次にやるなら（いずれも変更を伴う）

1. `mineral-brand-475004-n0` の API Keys API を有効化し、キー制限を監査する。
2. 組織ポリシー（`constraints/iam.allowedPolicyMemberDomains` など）を収集する。
3. 月次で自動実行し、前回との差分を取る。
4. 課金 export を BigQuery に置き、コストを監査する。
5. 公開 IAM / 公開バケット / 開放ファイアウォールのアラートを追加する。

## 関連

- `docs/security-review-2026-12-03.md`
- `docs/ai-environment-assets.md`
- `docs/portability-and-exit-design.md`
- `docs/service-combination-matrix.md`
