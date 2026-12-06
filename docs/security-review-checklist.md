---
type: Reference
title: "月次セキュリティレビュー チェックリスト"
description: "Cloudflare・HA・memory MCP・GitHub・Google Cloud・端末を月次で確認するための読み取り専用チェックリスト。"
tags:
  - security
  - review
  - checklist
  - operations
generated: 2026-12-04T10:10:00+09:00
status: approved
---

## 使い方

- 月 1 回、60 分を目安に実施する。
- 先に週次レポートを読み、`WARN` / `FAIL` の差分だけを重点的に見る。
- 新規公開・MCP 追加・認証変更・インシデントがあれば、月次を待たず随時実施する。
- コマンドは読み取り専用。秘密値は表示しない。

```bash
cd /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway
python3 scripts/security-review-weekly.py
systemctl --user list-timers --all | grep -E 'dsh-|security-review'
```

## 1. Cloudflare

- [ ] `min_tls_version` が 1.2 以上
- [ ] SSL モードが意図どおり（Tunnel のみなら `full` で可）
- [ ] WAF の Managed Ruleset が想定モード（Log / Block）
- [ ] WAF のカスタムルール（BIC 例外）が有効
- [ ] Access アプリの対象・ポリシー・サービス トークンが増えていない
- [ ] Tunnel ingress に不要なホストがない
- [ ] DNS レコードに不要な公開ホストがない
- [ ] DNSSEC / HSTS の状態が意図どおり

```bash
./scripts/cf-api.sh zones
./scripts/cf-api.sh dns
./scripts/cf-api.sh access
```

## 2. Workers / MCP

- [ ] `mcp` / `memory-gw` / `memory-mcp` / `jarvis-gw` の認証方式が想定どおり
- [ ] Bearer トークンの寿命とローテーション日を確認
- [ ] レート制限が有効（memory-mcp は 120 req / 10 秒）
- [ ] 公開ホストが増えていない
- [ ] BIC 例外の対象ホストが最新
- [ ] Worker の `/` が 404、未認証の `/mcp` が 401/403

```bash
curl -s -o /dev/null -w '%{http_code}\n' -A '' https://memory-mcp.serpent.pp.ua/
curl -s -o /dev/null -w '%{http_code}\n' -A '' -X POST \
  -H 'Content-Type: application/json' -d '{}' https://memory-mcp.serpent.pp.ua/mcp
```

## 3. Home Assistant

- [ ] HA API が Access ＋ HA トークンの二層
- [ ] 書き込み許可ツールが 5 つから増えていない
- [ ] 設定変更・entity 削除・任意アクションが拒否される
- [ ] 公開 entity・カレンダー・カメラの範囲が想定どおり
- [ ] 長期トークンの発行状況と失効

## 4. memory MCP

- [ ] `read_graph` が 200
- [ ] entity / relation 数が想定範囲
- [ ] 保存内容に秘密情報・第三者の機微情報がない
- [ ] Bearer トークンが公開リポジトリ・ログにない
- [ ] Gemini 側は OAuth、ハーネス側は Bearer の分離が維持されている

## 5. GitHub

- [ ] 2FA が有効
- [ ] Actions の権限が最小
- [ ] Secrets に不要なものが残っていない
- [ ] Dependabot / 脆弱性アラートが未処理で滞留していない
- [ ] ブランチ保護と force push 制限
- [ ] 公開リポジトリに個人情報・内部ホスト名がない

```bash
gh auth status
gh repo list Seduce0068 --limit 100 --json name,visibility,isPrivate
```

## 6. Google Cloud

- [ ] OAuth クライアントが Personal mode / 想定プロジェクト
- [ ] 不要な API キー・サービス アカウントがない
- [ ] IAM のオーナー・編集者が増えていない
- [ ] Calendar API の有効化プロジェクトが正しい
- [ ] gcalcli のカレンダー読み取りが想定どおり

```bash
gcloud auth list
gcloud projects list
~/.local/bin/gcalcli list
```

## 7. 端末

### PC（Kubuntu）

- [ ] OS / カーネル / ブラウザの更新
- [ ] ディスク暗号化とバックアップ
- [ ] UFW の有効化と許可ルール
- [ ] SSH の公開範囲と鍵
- [ ] sudo の対話認証
- [ ] ブラウザ拡張の権限と不要拡張
- [ ] ローカル秘密のパーミッション（600 / 700）

### Android

- [ ] OS / セキュリティ パッチ
- [ ] ブラウザ（Edge）と拡張の権限
- [ ] アプリ権限（位置情報・マイク・カメラ・通知）
- [ ] パスキーと画面ロック
- [ ] 紛失時の回復手段

## 8. 共通

- [ ] パスキーの登録端末とバックアップ
- [ ] 回復コード・非常用メール
- [ ] サブスクの更新日と支払い方法
- [ ] 証明書の期限（30 日以内なら更新）
- [ ] オフサイト バックアップの最終成功
- [ ] インシデント後の再発防止が反映済み

## 9. 記録

- 指摘は `ID / 重大度 / 根拠 / 対応 / 期限 / 状態` で残す
- 高: 72 時間、中: 2 週間、低: 次回レビュー
- 月次サマリは `docs/security-review-YYYY-MM.md` に置く
- 秘密値は書かず、パス名だけを示す
