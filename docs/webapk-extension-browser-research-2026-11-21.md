---
type: Report
title: "WebAPK と拡張機能の両方が使える Android ブラウザの調査（2026-11-21）"
description: "WebAPK 生成とブラウザ拡張機能の両立可否を、主要 Android ブラウザ・AOSP・Chromium の一次情報から整理した調査レポート"
tags:
  - android
  - pwa
  - webapk
  - browser-extensions
  - research
resource: "https://web.dev/learn/pwa/installation"
generated:
  by: "dsh-swarm-research"
  at: "2026-11-21T20:30:49+09:00"
verified:
  by: "dsh-swarm-limited"
  at: "2026-11-21T21:04:46+09:00"
status: "final"
stale_after: "2027-05-21T21:04:46+09:00"
---

## 調査範囲と除外範囲

- テーマ: WebAPK を生成でき、かつ拡張機能が使える Android ブラウザが存在するか。
- 情報源: web を中心に、web.dev、Microsoft、Mozilla、Vivaldi、Samsung の公式情報、
  AOSP と Chromium の一次情報、GitHub issue を照合した。
- 方法: `swarm-research` を `swarm-limited` の制限プロファイルで実行した。
  R1 に 3、R2 に 3、R3 に 1、R4 に 1、R5 に 1 の合計 9 エージェントを起動した。
  並列数は最大 3、ネスト深度は 1、宣言した上限 40 を守った。
- 基準時刻: 2026-11-21T20:30:49+09:00（`date` コマンドで確認）。
- 除外: 実機操作は行わない。既知の実機結果は前回レポート
  `android-edge-pwa-split-screen-2026-11-21.md` を参照する。

## 結論

- 今回の調査範囲では、**WebAPK を生成でき、かつ汎用ブラウザ拡張機能が使える
  Android ブラウザは見つからなかった**。これは全称否定ではない。
  未検証のブラウザが残るため、「存在しない」とは書かない。
- WebAPK の生成は一般的に GMS 端末の Google Chrome と Samsung 製端末の
  Samsung Internet に限られる。拡張機能をサポートする Edge、Vivaldi、
  Firefox、Brave、Kiwi はいずれも WebAPK を生成しない。
- 原因は拡張機能側ではなく、WebAPK minting へのアクセスが限られていることにある。
  Vivaldi、Brave、Opera、Edge は 2026 年に Minting API へのアクセスを求めたが、
  Google は 2026-11-06 に「Won't fix (Intended behavior)」と回答した。
- 恒久的な解決候補は Android 17 で提供予定の TWA Installer である。
  2026-11 時点で一般ユーザーが使える状態にはない。

## 確認済みの事実

### WebAPK を生成するブラウザ

web.dev 公式は、WebAPK が GMS 端末の Google Chrome と Samsung 製端末の
Samsung Internet で使われると明記する。Firefox、Microsoft Edge、Opera、
Brave、Samsung 製以外の Samsung Internet は信頼できる minting server を
持たないため shortcut を作る。

> This method is used by Google Chrome on devices with Google Mobile Services (GMS)
> installed, and by Samsung Internet browser, but only on Samsung-manufactured devices.
> Because Firefox, Microsoft Edge, Opera, Brave, and Samsung Internet (on non-Samsung
> devices) don't have minting servers they trust, they'll create shortcuts.

出典: <https://web.dev/learn/pwa/installation?hl=en>（取得 2026-11-21T20:52:11+09:00）。
同ページは 2024-09-20 更新で、Vivaldi と Kiwi には言及していない。
両者をこのページの根拠に含めるのは過剰一般化なので避ける。

Huawei / ZTE の QuickApp は WebAPK とは別のインストール形態である。

> Some browsers on these devices, like the Huawei browser, can install PWAs that
> get packaged as QuickApp, even if you are not using the QuickApp stack.

出典: <https://web.dev/learn/pwa/installation#quickapps>（取得 2026-11-21T21:04:06+09:00）。

### 拡張機能をサポートするブラウザ

| ブラウザ | 拡張機能 | 出典の性質 |
| --- | --- | --- |
| Microsoft Edge Android | ExtensionSettings ≥135 / Forcelist ≥149 | 公式ポリシー |
| Vivaldi Android | Chrome Web Store から導入。Desktop Site の有効化が必要 | Vivaldi 公式ヘルプ |
| Firefox Android | 2023-12 に拡張エコシステムを開始、2024-05 に 1000 件超 | Mozilla 公式ブログ |
| Kiwi Browser | 拡張対応。2025-01 以降はアーカイブされメンテナンス停止 | Kiwi 公式 README |
| Brave Android | issue 7357 で PWA が WebAPK にならないことが報告された | GitHub issue |

Edge の公式ポリシー:
<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/extensionsettings>
（取得 2026-11-21T20:33:00+09:00）。
Vivaldi の公式ヘルプ:
<https://help.vivaldi.com/android/android-tools/extensions-on-android/>
（取得 2026-11-21T20:35:00+09:00）。
Firefox の復活:
<https://blog.mozilla.org/addons/2024/05/02/1000-firefox-for-android-extensions-now-available/>
（取得 2026-11-21T20:32:30+09:00）。
Kiwi のアーカイブ宣言:
<https://raw.githubusercontent.com/kiwibrowser/src.next/kiwi/README.md>
（取得 2026-11-21T20:34:30+09:00）。

Samsung Internet は Samsung 認定のサードパーティアプリに限った
content blockers をサポートするが、これは Chrome Web Store 互換の
汎用ブラウザ拡張機能ではない。Samsung 公式 FAQ:
<https://www.samsung.com/us/support/answer/ANS10002646/>
（取得 2026-11-21T21:04:06+09:00）。

### 両立しない理由

Vivaldi は 2026-08-06 に DMA Article 6(7) に基づき WebAPK Minting API
へのアクセスを要求した。Google は 2026-11-06 に
「Won't fix (Intended behavior)」と回答し、代替の browser-neutral な
TWA Installer を Android 17 の 2027 年 Q2 または Q3 で提供する予定とした。

> The shortcut-based installation mechanism currently available to Vivaldi is
> not sufficient and does not meet the “as effectively” requirement of Recital 57
> due to lower levels of integration.
> Status: Won't Fix (Intended Behavior).

出典: <https://issuetracker.google.com/issues/543049061>
（取得 2026-11-21T20:54:00+09:00）。

Brave は GitHub issue 7357 で WebAPK 化を要望しているが未実装で、
開発者は 2025-01 にストア依存であることを理由に自前対応の予定がないと述べた。
issue は 2026-08-17 時点で open である。出典:
<https://github.com/brave/brave-browser/issues/7357>
（取得 2026-11-21T20:39:39+09:00）。

Firefox Android の PWA 関連 bug 1893588 は 2026-02-04 時点で status: NEW である。
出典: <https://bugzilla.mozilla.org/rest/bug/1893588>
（取得 2026-11-21T20:39:39+09:00）。

Bubblewrap / PWABuilder が生成するのは TWA であり、サイト所有者が
Digital Asset Links を配置できる自サイトに限られる。任意の第三者の PWA を
ユーザーが WebAPK 化して配布する手段にはならない。出典:
<https://developer.chrome.com/docs/android/trusted-web-activity/quick-start?hl=en>
（取得 2026-11-21T20:32:45+09:00）。

### TWA Installer の実装状況

AOSP の `WebAppService.kt` は呼び出し元が `http:` を解決できるブラウザかを
チェックする。ただしこれはブラウザ適格性を要求するチェックであり、
要件を緩和したものではない。コミット `d9ecd008` のメッセージは
「only apps that can be set as the default browser (eligible of holding
the BROWSER role) can install Web Apps」と明記する。

出典:
<https://android.googlesource.com/platform/packages/modules/WebApp/+/d9ecd008^!/>
（取得 2026-11-21T20:54:00+09:00）。

ユーザーが利用できる状態には、複数のゲートがある。

1. OS 側: `@FlaggedApi(enable_web_app_service_v2)`、
   `Settings.Global` の `enable_webapp_minter == 1`、
   `IWebAppService` と meta-data `developer_option_visible` の発見
2. Chromium 側: `kAndroidAutoMintedTWA`（既定無効）と
   `Java_WebappsUtils_isWebAppServiceEnabled` の AND
3. embedder 側: `WebappsClient` の `InstallWebApk` 実装

出典:
<https://chromium.googlesource.com/chromium/src/+/main/components/webapps/browser/features.cc>
と
<https://chromium.googlesource.com/chromium/src/+/main/components/webapps/browser/android/webapps_utils.cc>
（取得 2026-11-21T20:55:00+09:00）、
<https://raw.githubusercontent.com/LineageOS/android_packages_apps_Settings/880d6688528d0534075501a1bcc31750765ca2a8/src/com/android/settings/development/EnableWebAppMinterPreferenceController.java>
（取得 2026-11-21T20:55:00+09:00）。

`adb shell settings put global enable_webapp_minter 1` はコード上のキーから
導けるが、実機で有効化できるかは未検証である。

## R4 で却下・修正した主張

- 「WebAPK 生成ブラウザは Chrome と Samsung Internet のみ」という
  「のみ」表現は緩めた。web.dev は Vivaldi と Kiwi に言及していない。
- 「両対応ブラウザは存在しない」という全称否定は却下し、
  「今回の調査範囲では見つからなかった」に修正した。
- 「ROLE_BROWSER 保持必須ではない」という解釈は却下した。
  commit `d9ecd008` はブラウザ適格性チェックを追加したもので、
  要件緩和ではない。
- 「二重ゲート」という表現はゲートの一部のみを指すため、
  実際の構造を列挙する形に修正した。
- Edge Canary の「Extension install by id」手順は Kiwi 開発者の README が
  出典であり、Microsoft 公式の裏付けは確認できていない。

## 未確認事項

- Samsung Internet が Samsung 製端末で拡張機能をサポートするか。
  公式情報では content blockers が確認できたが、汎用拡張機能ではない。
- Huawei QuickApp がブラウザ拡張機能をサポートするか。Huawei 公式の
  Quick App ドキュメントに extension / add-on の記載はない。
- Yandex / UC / QQ / DuckDuckGo の WebAPK 生成と拡張機能対応。
  各公式ページに記載がなく、DuckDuckGo の Android ページは HTTP 410 だった。
- サードパーティブラウザが TWA Installer を実機で使った報告。
  公開トラッカーでは見つからなかった。
- Edge Canary で WebAPK が生成されるか。2025〜2026 年の報告は見つからず、
  公式裏付けもない。

## 実用的な選択肢

- 拡張機能を維持しながら WebAPK 相当のアプリを使う手段は、
  今回の調査範囲では見つからなかった。
- X（Twitter）のように公式アプリがあるサービスは、アプリ版を使えばよい。
- 任意のサイトを拡張機能ブラウザから WebAPK 化する設定は存在しない。
- 改善を求めるなら、Google の Web App Installer component と Edge の
  「Help and feedback」からフィードバックを送る経路がある。

## 出典

- web.dev, Learn PWA / Installation: <https://web.dev/learn/pwa/installation?hl=en>
- Google Issue Tracker 543049061: <https://issuetracker.google.com/issues/543049061>
- Chromium Issue 40195497: <https://issues.chromium.org/issues/40195497>
- Microsoft Edge policies / extensionsettings:
  <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/extensionsettings>
- Vivaldi, Extensions on Android:
  <https://help.vivaldi.com/android/android-tools/extensions-on-android/>
- Mozilla Add-ons Blog:
  <https://blog.mozilla.org/addons/2024/05/02/1000-firefox-for-android-extensions-now-available/>
- Kiwi Browser README: <https://raw.githubusercontent.com/kiwibrowser/src.next/kiwi/README.md>
- Brave browser issue 7357: <https://github.com/brave/brave-browser/issues/7357>
- Mozilla Bugzilla 1893588: <https://bugzilla.mozilla.org/rest/bug/1893588>
- AOSP WebApp モジュール commit d9ecd008:
  <https://android.googlesource.com/platform/packages/modules/WebApp/+/d9ecd008^!/>
- Chromium, WebAPK browser features:
  <https://chromium.googlesource.com/chromium/src/+/main/components/webapps/browser/features.cc>

## 実行記録

- 使用モデル: サブエージェントのデフォルト（個別指定なし）。
- 起動数: 9 / 40。R1 が 3、R2 が 3、R3 が 1、R4 が 1、R5 が 1。
- 並列数: 最大 3。ネスト深度: 1。
- 停止理由: 上限到達ではなく、R4 で主要な過剰一般化を却下し、
  R5 で残候補を確認したため R6 に進んだ。
- 採用した指摘: R4 の敵対的検証で全称否定を取り下げ、
  commit `d9ecd008` の解釈を修正し、ゲート構造を列挙に改めた。
- 不採用の主張: 「Chrome 専用でも ROLE_BROWSER 保持必須でもない」は
  コミットの意味を取り違えていたため却下した。
