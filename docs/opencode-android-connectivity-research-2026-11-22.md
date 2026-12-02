---
type: Reference
title: "OpenCode Mobile（Android）を現環境の opencode に接続する方法"
description: "Anomaly 製 Android アプリから Kubuntu 上の opencode v2.2.6 を使う経路（Browse / OpenTunnel / Hex）の調査結果。"
tags:
  - opencode
  - android
  - opentunnel
  - hex
  - research
generated:
  by: DeepSeek Harness
  at: "2026-11-22T13:31:49+09:00"
verified:
  - by: "dsh-agent"
    at: "2026-11-22T13:31:49+09:00"
status: stable
---

## 調査範囲と結論

Anomaly（anoma.ly）が提供する Android アプリ OpenCode Mobile を、
Kubuntu 上の既存 opencode に接続して使う方法を調査しました。
対象はご指定の 3 経路（hex / opencode ブラウザ / opentunnel）です。
実機操作は行わず、公式一次情報、GitHub、ローカル実行結果を照合しました。

結論は次のとおりです。

- Android アプリは補助アプリであり、PC 上の OpenCode V2 が必須です。
- ご指定の「opencode ブラウザ」はブラウザ拡張機能 Browse です。Edge でも使えます。
- 接続の公式ルートは `opencode pair` と `opencode pair --remote` の 2 つです。
- OpenTunnel は `--remote` の内側で使われるトンネル基盤です。
- Hex は音声入力ツールであり、接続手順そのものではありません。
- `opencode pair` の Web UI は Browse とは別の接続先です。
- 現環境は既定で localhost バインドのため、このままでは Android から届きません。

## 現環境の Runtime Proof

| 項目 | 確認結果 |
| --- | --- |
| opencode バージョン | `opencode v2.2.6` |
| 実行ファイル | `/home/<user>/.local/bin/opencode` |
| 背景サーバー | `http://127.0.0.1:49374`（`opencode service status`） |
| リスニング | `127.0.0.1:49374` と `127.0.0.1:49375` のみ |
| サービス設定 | `opencode service get` は `{"hostname":"127.0.0.1"}` のみ |
| 利用可能なサブコマンド | `pair` / `serve` / `service` / `api` / `acp` / `session` ほか |
| `pair` のフラグ | `--url` / `--remote` / `--yes` |
| LAN アドレス | `192.168.128.111/24` |
| Tailscale アドレス | `100.117.19.54`（PC）、`100.88.177.25`（Galaxy S26 Ultra、idle） |

`service get` に `remote` や `password` のキーが無いのは機能未対応ではなく、
未設定の状態です。v2.2.6 の `pair.ts` は初回 `--remote` のときに
`service set remote true` を実行してキーを作ります。

## 3 つの経路の正体

### opencode ブラウザ（Browse）

ご指定の「opencode ブラウザ」は、opencode のブラウザ拡張機能 Browse を指します。
初回調査では Web UI と区別せずに記載しましたが、
ユーザーからの訂正により Browse を対象として確定しました。

Browse は MCP サーバーと Chromium 拡張の構成です。
エージェントが利用者の実ブラウザを操作し、タブ・ログイン・拡張機能を共有します。
ログインや 2FA のときはタブを利用者へ返し、Continue を押すと処理を再開します。
対応ブラウザは Chrome、Edge、Brave、Arc、Helium、Vivaldi、Opera、Chromium です。
Kubuntu の Edge Stable でも利用できます。
[Browse の製品ページ](https://opencode.ai/product/browse)

Android アプリには拡張機能は入りません。
PC 側のエージェントが Browse を使い、
Android アプリからそのセッションを操作する構成です。

なお、`opencode pair` が出力するリンクを開く Web UI は別物です。
TUI と同じサーバーから配信され、既定でパスワード保護されています。
リンクは 1 回限りで 5 分で失効し、セッション Cookie は 30 日間有効です。
[Web の公式ドキュメント](https://opencode.ai/docs/cli/web.md)

### OpenTunnel

OpenTunnel は Anomaly が別リポジトリで提供するトンネル基盤です。
`opencode pair --remote` が内部で使い、`<id>.opentunnel.xyz` の
公開 HTTPS URL を発行します。
TLS は利用者のマシンで終端し、relay は平文と秘密鍵を見ません。
アクセスにはサーバーパスワードが必要です。
[OpenTunnel](https://opentunnel.xyz) /
[opencode の Web ドキュメント](https://opencode.ai/docs/cli/web.md)

`--url` と `--remote` は併用できません。
v2.2.6 の `pair.ts` が両方の指定時にエラーを返します。

### Hex

Hex は Anomaly の別製品で、どのアプリでも使えるオンデバイス音声入力です。
デスクトップ版は Mac / Windows / Linux 向けで、
Android では Hex Keyboard（IME、パッケージ名 `ly.anoma.hex`）として提供されます。
opencode のペアリング手順には登場しません。
[Mobile の公式ページ](https://opencode.ai/mobile) /
[Hex の公式サイト](https://anoma.ly/hex)

Hex から opencode への連携も確認できました。
Hex は opencode 実行ファイルを起動せず、
`service.json` に登録された既存サービスへ HTTP で接続します。
文字起こしを opencode セッションで整える「OpenCode rewrite」もあります。
[anomalyco/hex](https://github.com/anomalyco/hex)

## 推奨手順

### 共通の準備

Google Play から公式アプリを入れます。
開発元は Anomaly Innovations, Inc.、パッケージ名は
`ai.opencode.mobilecode` です。
[Mobile の公式ページ](https://opencode.ai/mobile)

公開アクセスを使う場合は、先に強いパスワードを設定します。
`opencode service set password "長い秘密"` の形で設定し、
設定変更後は `opencode service start` でサービスを再起動します。

### 方法 A: 同一 Wi-Fi または Tailscale を使う

PC 側で次を実行します。`service set` は背景サーバーを停止するため、
`service start` が必須です。

```bash
echo 'Kubuntu: リッスン先を全インターフェースへ変更'
opencode service set hostname 0.0.0.0
opencode service start
opencode service status

echo 'Kubuntu: ペアリングリンクと QR を表示'
opencode pair --url http://192.168.128.111:49374
```

Android 側で QR を読み取るか、表示されたリンクをアプリのサーバーアドレス欄へ
貼り付けます。Tailscale を使う場合は URL を
`https://<ホスト名>.<tailnet>.ts.net` に置き換えます。
これは公式手順ではなく、Tailnet 内に閉じるための応用です。

### 方法 B: OpenTunnel を使う

モバイル回線や外出先から使う公式ルートです。

```bash
echo 'Kubuntu: 初回は公開の同意確認が出る'
opencode pair --remote

echo 'タイムアウトした場合の回避策'
opencode service restart
opencode pair --remote
```

初回はサーバーをインターネットへ公開する旨の確認が出ます。
非対話環境では `--yes` が必要です。
リンクと QR は 1 回限り、5 分で失効するため、
Android で開く直前に実行します。

### 方法 C: Hex で音声入力する

Android では Hex Keyboard を IME として有効化し、
マイク権限を許可して、opencode アプリの入力欄でキーボードとして選択します。
[Hex Keyboard の配布説明](https://github.com/anomalyco/hex/blob/dev/android/play/README.md)

Kubuntu 側では `hex dictation` コマンドを
KDE のグローバルショートカットに割り当てられます。
既定のショートカットは `ctrl+alt+space` です。

### 方法 D: Browse を Edge で使う

Kubuntu の Edge Stable で Chrome Web Store から拡張機能を入れます。
公式の案内では、拡張機能を先に入れると残りのセットアップを進められるとしています。
[Browse の製品ページ](https://opencode.ai/product/browse)

CLI を直接導入する場合は次のコマンドを使います。
公式は通常不要としています。

```bash
echo 'Kubuntu: Browse CLI の直接導入（通常は不要）'
npm install -g @opencode/browse
browse install
```

Browse は MCP サーバーとして opencode から利用できます。
Android アプリから対象セッションを操作すると、
PC 側のエージェントが Browse 経由でブラウザを扱います。

## 既知の問題と注意点

- `opencode pair --remote` の初回有効化で、
  トンネルは作られるがサービスが remote 設定を読み込まず 3 分で
  タイムアウトする不具合があります。
  回避策は `opencode service restart` 後の再実行です。
  [issue #65392](https://github.com/anomalyco/opencode/issues/65392)
- この不具合は v2.3.2 で報告されましたが、
  原因コードは v2.2.6 と v2.3.2 で同一です。
  v2.2.6 も同条件で再現し得ます。
  修正 PR #65412 は未マージです。
- Android アプリが `pair --url` の QR を読み取っても、
  既存の OpenTunnel アドレスのままになる報告があります。
  アプリ側でサーバーアドレスを手動で編集すると回避できます。
  [issue #62901](https://github.com/anomalyco/opencode/issues/62901)
- CLI はペアリングリンクを直接扱えません。
  別の PC から CLI で接続する場合は URL の origin と
  `OPENCODE_PASSWORD` を手動で渡す必要があります。
  [issue #59651](https://github.com/anomalyco/opencode/issues/59651)
- 日本語版 `/ja/mobile` には「Android アプリは近日公開予定です」という
  古い記述が残ります。公開状況は英語版と Play ストアを優先します。

## 未確認事項

- Android 実機での接続成功そのものは未検証です。
- OpenTunnel の hosted relay の料金・無料枠・レート制限の実際の値は未確認です。
- Android アプリの現在の最新バージョンは未確認です。
- Android アプリが Hex の API や OpenCode rewrite を直接呼ぶかは未確認です。
- `hex` という語は 16 進表記などにも使われるため、
  Anomaly 製品 Hex との関連が確認できない情報は除外しました。

## 出典

- [OpenCode Mobile](https://opencode.ai/mobile) / [Markdown 版](https://opencode.ai/mobile.md)
- [OpenCode Web ドキュメント](https://opencode.ai/docs/cli/web.md)
- [OpenCode Network ドキュメント](https://opencode.ai/docs/network/)
- [OpenCode Product](https://opencode.ai/product) / [Browse](https://opencode.ai/product/browse)
- [Hex](https://anoma.ly/hex) / [anomalyco/hex](https://github.com/anomalyco/hex)
- [OpenTunnel](https://opentunnel.xyz) / [anomalyco/opentunnel](https://github.com/anomalyco/opentunnel)
- [Google Play の OpenCode Mobile](https://play.google.com/store/apps/details?id=ai.opencode.mobilecode)

## 調査プロトコル

`swarm-research` を制限プロファイル（同時起動上限 5、深度 1）で実行しました。
R1 で論点を 5 分割し、R2 で 4 子を並列調査、R3 で横断、
R4 で別エージェントが敵対的検証を行い、R5 で補足、
R6 で親が重複・矛盾を吸収して本レポートを確定しました。
R4 の検証により、初回 `--remote` タイムアウトが v2.2.6 に無影響という
見解を反証し、v2.2.6 も再現し得る記述へ修正しました。
提出後にユーザーから「opencode ブラウザは opencode の Chrome 拡張機能で、
Edge でも使える」との訂正があり、Browse を主役として書き直しました。
