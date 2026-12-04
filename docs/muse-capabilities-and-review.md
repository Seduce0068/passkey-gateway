---
type: Report
title: "Muse の能力・VM・コミュニティ活用とレビュー設計"
description: "Meta Muse の公式能力、Muse Secure VM、コミュニティの活用例、リスクと統合レビューの観点を整理する。"
tags:
  - muse
  - agent
  - vm
  - security
  - community
generated: 2026-12-04T12:20:00+09:00
status: draft
---

## 公式の能力（Meta 発表）

- Muse は Meta の個人向け AI エージェント。質問応答ではなく、タスクを実行する。
- **Muse Secure VM**: エージェントとデータを置く専用のクラウド VM。ブラウザを持ち、
  ユーザーの代わりに Web を操作できる。
- **Sentinel**: 同じ VM 上で Muse と分離して動く監視エージェント。外部通信を承認し、
  必要ならユーザーに許可を求める。
- **Muse Spark**: Muse 用のモデル。実世界の agentic 作業向け。
- アプリ / WhatsApp から利用。アプリを閉じても作業を継続し、変更や承認が必要なときに戻る。
- メール送信・購入などの前に承認を求める。監査トレイルを表示する。
- 資格情報は secure storage に入り、Muse 自身はパスワードや支払い方法を見られない。
- 連携アプリと権限はユーザーが選ぶ。会話や VM のデータを広告システムと共有しない。
- 学習利用のオプトアウト、記憶の「忘れる」に対応。

## コミュニティの活用例

r/MuseAgent などの報告（**コミュニティ情報**。公式保証ではない）:

- Muse VM を Tailscale に参加させ、自宅 Ubuntu サーバの制限ユーザーへ SSH。
  ブラウザ自動化を自前ハードウェア経由で実行。
- Muse Code をデスクトップ / ラップトップ / Windows に導入。
- Apple Watch → Shortcuts → SSH で Muse に依頼するブリッジ。
- デュアルブートの切替、ログイン / ログアウトを音声で実行。
- ChatGPT / Claude / Grok の履歴を Muse に移行し、ファイル単位で照合。
- Steam Link のホスト設定など、デスクトップ操作の自動化。

> これらは便利な反面、VM の外へ権限を広げる操作である。導入前に最小権限と監査を設計する。

## ポイ活への利用

コミュニティでは、Muse をポイ活の「管理」に使う例と、ポイントサイトの「申込の入口」まで
代行させる例が報告されている。詳細は `docs/muse-point-activities-research.md`。

- **比較的安全**: キャンペーンの棚卸し、分類、期限監視、進捗集計、通知。
- **リスクが高い**: Muse の VM ブラウザでポイントサイトのリンクを開き、申込フォームの
  入口まで進む。追跡 Cookie・VM の IP・本人確認・ポイントサイトの規約が壁になる。
- **避ける**: 申込の完全自動化、CAPTCHA 回避、複数アカウント、本人確認の代行、
  決済・口座開設・カード発行の自動化。
- Meta の Muse 規約は、第三者の規約・アクセス制御・CAPTCHA の回避、自動化の隠蔽、
  人間の承認なしの state-changing action を禁じている。

## リスク

| リスク | 内容 | 制御 |
| --- | --- | --- |
| VM 外への権限拡大 | Tailscale / SSH で自宅サーバへ到達 | 専用ユーザー、鍵のみ、sudo なし、allowlist、Tailscale ACL |
| 資格情報 | 連携アプリのトークン、パスワード | secure storage、最小スコープ、定期的な見直し |
| ブラウザ操作 | フィッシング、プロンプトインジェクション、誤購入 | 承認、監査、送信/決済前の確認 |
| バックグラウンド実行 | 意図しない継続、重複実行 | タスク一覧、停止、監査トレイル |
| データ利用 | 学習利用、地域・プラン差 | オプトアウト、設定確認、公式規約の確認 |
| 経路の未確認 | MCP / memory / 自前 relay の対応 | 実測するまで「未確認」とする |

## この環境での推奨用途

- **向く**: メール / カレンダー / 予約 / サブスク / 買い物 / フォーム入力 /
  ブラウザでの調査と操作 / 端末の定型操作。
- **向かない**: リポジトリのコード変更、秘密の管理、本番管理、法務・契約の最終判断。
  これらは opencode / DSH / 人間が担う。
- **自宅サーバ連携**: 専用の低権限ユーザー、鍵認証、sudo なし、許可コマンドのみ、
  Tailscale ACL で宛先を限定。Muse 用の鍵は他と共有しない。
- **承認**: 送信・決済・削除・設定変更は Muse の承認に任せきらず、必要なら人間が確認する。
- **監査**: 実行タスク、承認、失敗、接続先を月次で確認する。

## 統合レビューの観点

- Muse → Secure VM → ブラウザ / 連携アプリ
- Muse → Gmail / Google Calendar
- Muse → Tailscale → 自宅サーバ SSH
- Muse → `muse-relay` → 既存サービス（経路は未確認）
- Muse → memory（経路は未確認）
- Muse Code → 端末 / Windows
- Muse の承認・監査・学習オプトアウト

## 未確認

- 日本での提供状況 / プラン / 利用制限
- MCP 対応の有無（公式 / コミュニティ）
- `muse-relay.serpent.pp.ua` の実際の用途と認証
- memory への接続経路
- Muse Code の公式サポート範囲

## 参照

- [Introducing Muse（Meta）](https://about.fb.com/news/2026/09/introducing-muse-personal-ai-agent/)
- [How people use Muse（Profound）](https://www.tryprofound.com/blog/how-people-use-muse)
- [r/MuseAgent（コミュニティ）](https://www.reddit.com/r/MuseAgent/)
