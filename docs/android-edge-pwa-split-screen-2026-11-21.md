---
type: Report
title: "Android 版 Edge の PWA を分割画面のアプリ選択に出すための調査（2026-11-21）"
description: "Edge でインストールした PWA が分割画面のアプリ選択に出ない問題について、WebAPK minting と AOSP の分割画面選択実装を一次情報から整理した調査レポート"
tags:
  - android
  - pwa
  - microsoft-edge
  - webapk
  - split-screen
  - research
resource: "https://web.dev/learn/pwa/installation"
generated:
  by: "dsh-swarm-research"
  at: "2026-11-21T19:29:09+09:00"
verified:
  by: "dsh-swarm-limited"
  at: "2026-11-21T20:22:30+09:00"
status: "final"
stale_after: "2027-05-21T20:22:30+09:00"
---

## 調査範囲と除外範囲

- テーマ: Android 版 Microsoft Edge でインストールした PWA を、分割画面起動時の
  アプリ選択で選べるようにする方法。
- 情報源: web を中心に、Chromium と AOSP の一次情報、Microsoft 公式、
  コミュニティ報告を照合した。
- 方法: `swarm-research` を `swarm-limited` の制限プロファイルで実行した。
  R1 に 3、R2 に 3、R3 に 2、R4 に 1、R5 に 1 の合計 10 エージェントを起動した。
  並列数は最大 3、ネスト深度は 1、合計上限 40 を守った。
  R5 は One UI のアプリ選択一覧と 2025〜2026 年の報告を補ったが、
  新たな一次情報は得られなかった。R6 で親が集約した。
- 基準時刻: 2026-11-21T19:29:09+09:00（`date` コマンドで確認）。
- 対象端末: Galaxy S26 Ultra / Android 16 / One UI（ユーザー環境）。
- 除外: PWA 側のマニフェスト最適化そのものは、本件の直接原因ではないため
  最終的な推奨から外した。技術選定の決定記録とタスク化は行わない。

## 結論

- Edge が PWA を WebAPK ではなく shortcut としてインストールすることは、
  一次情報で確認できている。
- 2026-11 時点で WebAPK を生成できるのは、GMS 端末の Google Chrome と
  Samsung 製端末の Samsung Internet に限られる。Edge は対象外である。
- 実機比較の結果、Chrome でインストールした X（Twitter）の PWA は分割画面の
  アプリ選択に出現し、Edge でインストールした同じ PWA は出現しなかった。
  Edge Stable では、PWA を分割画面で選ぶことはできない。
- インストール種別が実機上の分かれ目であることは確認できたが、
  AOSP の照合ロジックと接続するメカニズムは推論のままである。
  Settings > Apps の一覧やインストール種別を直接見ているわけではないという
  指摘は維持する。
- ユーザーの目的は、拡張機能が使える Edge の PWA を WebAPK にして
  分割画面で選べるようにすることである。Chrome でインストールする提案は
  この目的に合わない。X（Twitter）のように公式アプリがあるサービスなら
  アプリ版を使えばよいという指摘も受けた。
- Edge は WebAPK を生成できないため、Edge Stable 単体では目的を実現できない。
- 残る道は、Edge Canary で WebAPK が生成されるかを実機で確かめること、
  Android 17 で提供予定の TWA Installer を待つこと、Edge にフィードバックを
  送ることである。

## 実機検証（ユーザー報告）

2026-11-21 にユーザーから、Google Chrome で X（Twitter）の PWA をインストール
すると分割画面でのアプリ選択に出現したとの報告を受けた。続けて、Edge で
インストールした同じ PWA は同じ手順でも出現しないとの報告を受けた。
対象端末は Galaxy S26 Ultra である。

| ブラウザ | インストール種別 | 分割画面のアプリ選択 |
| --- | --- | --- |
| Google Chrome | WebAPK | 出現した |
| Microsoft Edge | shortcut | 出現しなかった |

これは「Chrome が生成した WebAPK は分割画面のアプリ選択に出る」ことと、
「Edge の shortcut は出ない」ことの実機証拠である。
ただし、なぜ WebAPK だと出て shortcut だと出ないのかというメカニズムは
断定していない。AOSP の参照実装は Recents のタスクを
`ComponentKey` / `baseIntent` で照合するため、WebAPK が独立した
ComponentName を持つことが候補として解決される条件に関係している可能性が
あるが、ここは推論である。

## 確認済みの事実

### Edge の PWA は shortcut になる

web.dev のインストール指南には、信頼できる minting server を持たない
ブラウザとして Firefox、Microsoft Edge、Opera、Brave、
Samsung Internet（Samsung 製端末以外）が挙げられ、shortcut を作成すると
明記されている。shortcut はホーム画面にブラウザのバッジ付きアイコンを置くだけで、
Launcher と Settings > Apps にアイコンが出ない。

> Because Firefox, Microsoft Edge, Opera, Brave, and Samsung Internet (on non-Samsung
> devices) don't have minting servers they trust, they'll create shortcuts.
> Don't have an icon in the Launcher or on Settings, Apps.

出典: <https://web.dev/learn/pwa/installation?hl=en>（取得 2026-11-21T19:49:30+09:00）。
英語原本と GitHub ミラーの本文で一致を確認した。

### WebAPK minting の提供範囲

Google は 2026-11-06 に、DMA Article 6(7) に基づくサードパーティブラウザ向け
WebAPK 開放要請を「Won't fix (Intended behavior)」として却下した。
代替として browser-neutral な TWA Installer を開発しており、
Android 17 の 2027 年 Q2 または Q3 のリリースで提供する予定と明記している。
現時点では Developer Option として利用できる。

> Status: Won't Fix (Intended Behavior).
> We can confirm that we are currently developing a browser-neutral system - the
> TWA Installer - which addresses the functionalities detailed in your request.
> The TWA Installer is scheduled to be released on Android 17 around mid 2027
> (via the Q2 or Q3 Android releases).

出典: <https://issuetracker.google.com/issues/543049061#comment11>
（取得 2026-11-21T19:49:51+09:00）。

WebAPK の対象は Chrome（GMS インストール端末）と Samsung Internet
（Samsung 製端末のみ）である。「Chrome 専用」と表現すると Samsung Internet の
例外を落とすため、本レポートでは採用しない。

> This method is used by Google Chrome on devices with Google Mobile Services (GMS)
> installed, and by Samsung Internet browser, but only on Samsung-manufactured devices.

出典: <https://web.dev/learn/pwa/installation?hl=en>（取得 2026-11-21T19:49:30+09:00）。

Edge チームの Alex Russell は 2026-08-12 と 2026-11-07 に同じスレッドで
不満を表明し、Android 17 依存の多年度ロールアウトでは DMA の parity 要件を
満たさないと述べている。出典は次のとおり。
<https://issuetracker.google.com/issues/543049061#comment7> および
<https://issuetracker.google.com/issues/543049061#comment13>。

### 分割画面のアプリ選択は Recents 起点

AOSP 由来の Launcher3 / Quickstep の `SplitSelectStateController` は、
RecentsModel からアクティブなタスクを探し、`ComponentKey` と
`baseIntent` で照合して第 2 アプリを選ぶ。Intent や Shortcut を指定する
経路もあるが、Settings > Apps のインストール済み一覧を列挙する処理はない。

> Given a list of task keys, searches through active Tasks in RecentsModel to
> find the last active instances of these tasks.

出典: crDroid の AOSP 由来ミラー
<https://raw.githubusercontent.com/crdroidandroid/android_packages_apps_Launcher3/ebe859765f803d87218de68ccc386efc7652faa6/quickstep/src/com/android/quickstep/split/SplitSelectStateController.java>
（取得 2026-11-21T19:51:10+09:00）。`googlesource` と `cs.android.com` は
取得できなかったため、Apache-2.0 のミラーを用いた。

Android 公式のユーザー手順も Recents 起点である。

> Open the Recents screen
> Press the app icon in the app's title bar
> Select the Split screen menu option
> Select another app from the Recents screen

出典は次のとおり。
<https://developer.android.com/develop/ui/compose/layouts/adaptive/support-multi-window-mode?hl=en#support-split>
（取得 2026-11-21T19:42:45+09:00）。

AOSP 参照実装の話であり、Galaxy の One UI にそのまま当てはまるとは限らない。
Android 公式も「Device manufacturers can override these multi-window behaviors.」
と注記している。

### Android 側の分割画面判定

`resizeableActivity` は API 24 以上で未指定なら既定値が `true` である。
API 31 以上の小画面（sw < 600dp）では `false` なら分割画面不可となる。
API 36 では sw >= 600dp の画面で画面の向き、アスペクト比、
リサイズ可能性の制限が無視されるが、スマートフォンの多くはこの例外に該当しない。

出典は次のとおり。
<https://developer.android.com/guide/topics/manifest/activity-element?hl=en#resizeableActivity>
（取得 2026-11-21T19:38:20+09:00）。

Chromium の WebAPK shell APK テンプレートには `android:screenOrientation` と
`android:launchMode="singleTask"` があるが、`resizeableActivity` のトークンはない。
ただし `{{{raw_manifest_tags}}}` の差し込み口があり、最終 APK の属性は
実機で確認するまで未確認である。出典は次のとおり。
<https://chromium.googlesource.com/chromium/src/+/main/chrome/android/webapk/shell_apk/AndroidManifest.xml>
（取得 2026-11-21T19:36:28+09:00）。

## 却下した因果

「Edge は WebAPK を生成しない。だから分割画面のアプリ選択に出ない」という
直接因果は却下した。一次情報で確認できるのは次の 3 点までである。

1. Edge が shortcut を生成すること。
2. shortcut は Launcher と Settings > Apps に出ないこと。
3. 分割画面の選択は Recents のタスクと `ComponentKey` / `baseIntent` を
   照合すること。

Chromium Issue 41424846「Verify that WebAPKs support for Android split screen」は
2019 年に再現できず差し戻されたままで、検証完了記録がない。
起票者自身の「SDK 24+ なら暗黙的に分割画面対応のはず」という記述も推測である。
出典: <https://issues.chromium.org/issues/41424846>
（取得 2026-11-21T19:51:38+09:00）。

実機比較の結果、WebAPK では出て shortcut では出なかったことから、
インストール種別が分かれ目であることは確認できた。ただしこれは実機上の
相関であり、AOSP の照合ロジックと接続するメカニズムを一次情報で
裏付けたものではない。上記の直接因果の却下は維持する。

## 未確認事項

- Edge の shortcut が起動後に Recents のタスクとして登録されるかどうか。
  2020 年のコミュニティ報告では recent app switchers に出るとされているが、
  原文を取得できていない。
- Galaxy S26 Ultra の One UI が、AOSP 参照実装と同じく Recents 起点かどうか。
  Samsung 公式の一次情報は取得できず、R5 でも未確認のままである。
  アプリドロワーから直接分割する経路の公式記述も見つからなかった。
- 2025〜2026 年に Edge でインストールした PWA が分割画面の候補に出たという報告。
  Stack Exchange API、GitHub issues、コミュニティを検索したが見つからなかった。
  これは「報告が存在しない」ことを意味せず、今回の調査範囲では見つからなかった
  ことを意味する。
- 2026-11 時点で Edge Canary が WebAPK を生成するかどうか。
  2024-11 の承認回答に「Canary では PWA インストールが期待どおり動作した」
  とあるが、WebAPK の生成やアプリ一覧への出現までは書かれていない。
- Edge Canary の PWA 機能が Stable にマージされた公式の根拠。
- WebAPK の最終 APK に `resizeableActivity` が入るかどうか。

## 推奨される次の一手

### 目的の確認と提案の修正

当初、Chrome で同じ PWA をインストールする提案をしたが、
拡張機能が使える Edge の PWA を WebAPK にしたいという目的には合わなかった。
Chrome や Samsung Internet では拡張機能をほぼ入れられず、
そもそも公式アプリがあるサービスならアプリ版を使えばよいという指摘を受けた。
この提案は取り下げる。

Edge は信頼できる minting server を持たず、2026-11 時点でも WebAPK を
生成できない。Edge Stable で PWA を WebAPK にする設定は存在しない。

### 残る道

Edge Canary で PWA インストールが期待どおり動作したという 2024-11 の報告は
あるが、WebAPK の生成まで書かれていない。実機で Canary にインストールし、
Settings > Apps と分割画面の候補に出るかを確かめる価値はある。
Canary はサポート対象外で、公式が他チャネルとの併用を推奨している。

Android 17 の TWA Installer は 2027 年 Q2 または Q3 の提供予定で、
最終的に Chrome の WebAPK minting を置き換える方針である。
Android 16 の端末では当面利用できない。Edge 側の改善を求めるなら、
Edge の「Help and feedback」からフィードバックを送る経路がある。

### 実機での切り分け手順

ユーザー自身の Galaxy S26 Ultra で次の順に確認する。エージェントからは操作できない。

1. Edge で当該 PWA をインストールし、Settings > Apps に出るかを見る。
   出なければ shortcut である。
2. ホーム画面のアイコン右下に Edge のロゴが付くかを見る。付けば shortcut である。
3. 当該 PWA を起動した直後に Recents を開き、タスクとして出るかを見る。
4. Recents のアプリアイコンから Split screen を選び、第 2 画面の候補を確認する。
5. 同じ PWA を Chrome でインストールし、3 と 4 を繰り返して比較する。

この比較は既に実施され、Chrome 版は出現し Edge 版は出現しないという結果が
得られている。

### 中長期の見通し

TWA Installer は Android 17 の 2027 年 Q2 または Q3 に提供予定で、
最終的に Chrome の WebAPK minting を置き換える方針である。
Android 16 の端末では当面利用できない。
Edge 側の改善を求めるなら、Edge の「Help and feedback」から
フィードバックを送るのが公式案内されている経路である。

## 出典

- web.dev, Learn PWA / Installation: <https://web.dev/learn/pwa/installation?hl=en>
- Google Issue Tracker 543049061（DMA 要請と却下、TWA Installer）: <https://issuetracker.google.com/issues/543049061#comment11>
- Chromium Issue 40195497（WebAPK minting の制限）: <https://issues.chromium.org/issues/40195497>
- Chromium Issue 41424846（WebAPK の分割画面検証）: <https://issues.chromium.org/issues/41424846>
- Chromium, WebAPK architecture:
  <https://chromium.googlesource.com/chromium/src/+/main/components/webapps/docs/android_architecture.md>
- Chromium, WebAPK shell APK manifest:
  <https://chromium.googlesource.com/chromium/src/+/main/chrome/android/webapk/shell_apk/AndroidManifest.xml>
- Android Developers, Support multi-window mode:
  <https://developer.android.com/develop/ui/compose/layouts/adaptive/support-multi-window-mode>
- Android Developers, activity 要素: <https://developer.android.com/guide/topics/manifest/activity-element?hl=en>
- Microsoft Edge, Stable channel release notes:
  <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>
- Microsoft Tech Community, Edge Android does not truly install PWA:
  <https://techcommunity.microsoft.com/discussions/edgeinsiderdiscussions/edge-android-does-not-truly-install-pwa/4108248>

## 実行記録

- 使用モデル: サブエージェントのデフォルト（個別指定なし）。
- 起動数: 10 / 40。R1 が 3、R2 が 3、R3 が 2、R4 が 1、R5 が 1。
- 並列数: 最大 3。ネスト深度: 1。
- 停止理由: 上限到達ではなく、R5 で新たな一次情報が得られず、残るギャップが
  実機確認のみになったため R6 に進んだ。
- R5 の結果: One UI の公式記述と 2025〜2026 年の分割画面報告は見つからず、
  未確認事項として記録した。
- 採用した指摘: R4 の敵対的検証で「Chrome 専用」を「Chrome（GMS 端末）と
  Samsung Internet（Samsung 製端末のみ）」に修正し、WebAPK minting から
  分割画面選択への直接因果を却下した。
- 事後追記: 2026-11-21 にユーザーから、Chrome でインストールした X（Twitter）
  の PWA は分割画面のアプリ選択に出現し、Edge でインストールした同じ PWA は
  出現しないとの実機比較結果を受けた。インストール種別が実機上の分かれ目
  であることを確認した。メカニズムは推論のままで、直接因果は断定していない。
- 提案の修正: ユーザーの目的は Edge の PWA を WebAPK にすることであり、
  Chrome への乗り換え提案は的外れだったと指摘を受けた。
  「今すぐ試せる回避策」と「ブラウザの使い分け」を削除し、
  目的の確認と残る道に置き換えた。Edge で拡張機能を使っていることも
  前提として記録する。
