---
type: Playbook
title: "セキュリティ設定レビューの定期運用"
description: "全体・各サービス・端末のセキュリティ設定レビューを、継続監視・定期レビュー・イベント駆動の3層で運用する。"
tags:
  - security
  - review
  - operations
  - cadence
generated: 2026-12-04T10:10:00+09:00
status: approved
---

## 目的

設定のドリフト、権限の増加、資格情報の劣化、公開面の増加を、事故になる前に検出する。
一度に全部を見直すのではなく、頻度を分けて継続的に回す。

## 3層

| 層 | 頻度 | 目的 |
| --- | --- | --- |
| 継続監視 | 常時 | WAF・認証失敗・証明書・バックアップの異常 |
| 定期レビュー | 週次・月次・四半期・年次 | 設定のドリフト、権限、資格情報、公開面 |
| イベント駆動 | 随時 | 新規公開、MCP 追加、認証変更、CVE、インシデント後 |

## 頻度

| 頻度 | 対象 | 目安 | 実施 |
| --- | --- | --- | --- |
| 週次 | 証明書・TLS、WAF イベント、バックアップ、死活、BIC 例外 | 15 分 | 自動 |
| 月次 | Cloudflare / Workers / Access、HA、memory MCP、GitHub、Google Cloud、gcalcli | 60 分 | 半自動 |
| 四半期 | 上記＋端末（PC / Android）、アカウント回復、パスキー、供給網 | 半日 | 手動 |
| 年次 | OS / 端末ライフサイクル、アーキテクチャ、保存データ | 1 日 | 手動 |
| 随時 | 新規公開、MCP 追加・認証変更、CVE、インシデント | 都度 | 手動 |

## 対象

| 領域 | 主な確認項目 |
| --- | --- |
| Cloudflare | TLS 最低版本、SSL モード、WAF（Log/Block）、Access、Tunnel ingress、DNS、DNSSEC、HSTS |
| Workers / MCP | 認証方式、トークン寿命、レート制限、公開ホスト、BIC 例外、ログ |
| Home Assistant | 公開 API、Access、HA トークン、書き込み許可ツール、entity 露出 |
| memory MCP | Bearer / OAuth、トークン ローテーション、レート制限、保存データ |
| GitHub | 2FA、Actions 権限、Secrets、Dependabot、ブランチ保護、公開範囲 |
| Google Cloud | OAuth クライアント、API キー、IAM、Calendar API、Personal mode |
| PC（Kubuntu） | OS 更新、ディスク暗号化、UFW、SSH、sudo、ブラウザ拡張、ローカル秘密 |
| Android | OS 更新、アプリ権限、ブラウザ、パスキー、紛失時の回復 |
| 共通 | パスキー、回復コード、バックアップ、証明書、サブスク、退会・失効 |

## 既存の自動チェック

| unit | 時刻 | 内容 |
| --- | --- | --- |
| `dsh-health-report.timer` | 毎日 08:03 | ゲート・入口・トンネル・証明書の死活 |
| `dsh-config-audit.timer` | 毎日 08:32 | 設定の横断監査（読み取り専用） |
| `dsh-backup-offsite.timer` | 毎日 04:03 | 外部ディスクへのバックアップ |
| `security-review-weekly.timer` | 毎週月曜 09:00 | 上記の集約＋TLS/WAF/BIC の週次レビュー |

## 週次レポート

- 実装: `scripts/security-review-weekly.py`
- 出力: `~/.local/share/security-review/weekly/YYYY-MM-DD.md`
- 内容: 日次ヘルス、設定監査、バックアップ鮮度、証明書、TLS 1.1 拒否、
  WAF イベント、BIC 例外、主要サービスの HTTP ステータス
- 終了コード: `FAIL` があれば 1、`WARN` のみなら 0
- 失敗時は `dsh-notify@%N.service` で通知する

## 月次レビュー

- チェックリスト: `docs/security-review-checklist.md`
- 週次レポートを先に読み、`WARN` / `FAIL` の差分を確認する
- 新規公開・MCP 追加・認証変更があれば、月次を待たず随時実施する
- 指摘は次の列で記録する: ID / 重大度 / 根拠 / 対応 / 期限 / 状態

## 四半期・年次

- 四半期: 端末、アカウント回復、パスキー、供給網、公開面の棚卸し
- 年次: OS / 端末のライフサイクル、アーキテクチャ、保存データの範囲
- 四半期ごとに「レビュー自体」を見直し、重い項目を削る

## 記録と SLA

- 月次サマリ: `docs/security-review-YYYY-MM.md`
- 週次 raw: `~/.local/share/security-review/weekly/`
- SLA 案: 高 72 時間、中 2 週間、低 次回レビュー
- 秘密: 読み取り専用トークンを使い、レポートには値を書かずパス名だけを示す
- 未確認と baseline 失敗を区別する

## 見直し

- 四半期ごとに、検出された指摘と運用負荷を確認する
- 3 か月連続で `WARN` のままの項目は、自動化するか廃止する
- 新しいサービスは、公開と同じコミットで `docs/security-review-checklist.md` に追加する
