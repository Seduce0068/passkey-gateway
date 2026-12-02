---
type: Report
title: "Windows 11 Home での筆まめ・筆ぐるめ代替無料アプリ調査"
description: "2027年用年賀状をWindows 11 Homeで作るための無料アプリとWebサービスを出典付きで比較した調査報告"
tags:
  - nengajo
  - postcard
  - windows-11
  - free-software
  - research
generated:
  by: "swarm-research / hy4-flash-free"
  at: "2026-11-22T13:45:41+09:00"
status: "draft"
stale_after: "2026-12-28T00:00:00+09:00"
---

## 調査の範囲と方法

- 目的: Windows 11 Home で 2027 年用年賀状を作るときの、筆まめ・筆ぐるめの無料代替を洗い出す。
- 実施日: 2026-11-22（JST）。全出典の取得日は同日で、`captured_at` は
  `2026-11-22T13:00:00+09:00` から `2026-11-22T13:43:00+09:00` の範囲。
- 取得手段: `web_fetch` と GitHub 検索のみを使用した。環境指示により
  `web_search` と `mcp__rustxng__*` は使っていない。
- 方法: `swarm-research` の R1〜R5 を制限プロファイル（同時起動上限 5、深度 1）で並列実行し、
  R4 で敵対的出典検証を行い、R6 で親が一次情報を再取得して集約した。
- 比較軸: 通信面と宛名面の両方を作れるか、住所録と CSV の扱い、差し込み印刷、
  PDF 出力、Windows 11 対応、2027 年素材、無料範囲の境界。

## 結論

用途別の第一候補は次のとおり。

| 候補 | 用途 | 無料範囲と制約 |
| --- | --- | --- |
| はがき作家 20 Free | 両面作成・自宅印刷 | CSV 読み込みまで。2027 素材は一部、差し込み不可 |
| デザインAC | 2027 テンプレート＋宛名 | 登録が必要。規約上有料サービスあり |
| はがきデザインキット | 公的なデザイン面 | 宛名不可。直接印刷不可。インストール版終了 |
| 年賀状.jp / 宛名てこり / あて名かんたん | 宛名 PDF | 無料・登録不要を主張。規約に差 |
| Epson Photo+ | 住所録・宛名印刷 | 2027 対応・無料性は未確認 |
| OSS（nenga-atena） | 宛名 PDF をローカル生成 | 更新停止。ライセンス不整合 |

推奨の組み合わせは三通り。

1. アプリ一つで済ませるなら、はがき作家 20 Free を使う。
2. インストールせずブラウザで済ませるなら、デザインAC を使う。
3. 公的なテンプレートを使うなら、はがきデザインキット 2027 でデザイン面を作り、
   宛名は年賀状.jp などの別ツールで作る。

## 候補の詳細

### はがき作家 20 Free

Windows 11 対応は公式に明記されている。公式ダウンロードページには
「動作環境 (OS) Windows 11/10/8.1 ※ 32bit/64bit 両方で対応」とある[^sakka-dl]。
Microsoft Store の商品情報も「10 台までの Windows 10、または Windows 11 デバイスに
インストールしてお使いいただけます」と記載する[^sakka-store]。

Free 版で通信面と宛名面を作り、自宅プリンタで印刷できる。比較表には
「印刷(はがき作家 うら)｜Professional: ○｜Free (無償): ○ 無料テンプレート、
無料テンプレートエリアを使用する場合のみ利用可」とある[^sakka-faq]。

無料範囲の境界は次のとおり。

- CSV は読み込みのみで、書き出しは Professional 版限定[^sakka-toc]。
- 差し込みデータとカスタマバーコードは Professional 版の機能として明記される[^sakka-store]。
  Free 版で「差し込み不可」と直接書いた原文は確認できていない。
- 2027 年（未年）素材は Professional 版限定。公式ページには
  「以下のテンプレートデザインは『はがき作家 20 Professional』でのみ使用できます」とある[^sakka-2027]。
  Free 版でも「一部の年賀テンプレート」は使える。
- 内蔵フォント 20 種とテンプレート 427 点は Professional 版の機能で、
  Free 版は一部の年賀テンプレートと通年テンプレートに限られる[^sakka-store]。
- アプリの画像書き出しは BMP/JPEG/PNG で、Professional 版限定[^sakka-export]。
  PDF 出力の有無は一次情報に記載がなく、未確認である。

Microsoft Store を避けたい場合は、公式サイトからデスクトップ版 Free
（`hwc2000.exe`）を直接ダウンロードできる[^sakka-dl]。

### デザインAC

2027 年（未年）の年賀状テンプレートが無料で使える。テンプレート一覧には
「2027年の干支・未年（ひつじどし）の年賀状デザインの無料テンプレートで簡単作成！」
とあり、「デザインACから宛名印刷も可能です」と記載されている[^dac-nenga]。
一覧ページには 4432 点の年賀状テンプレートが表示されていた[^dac-list]。

印刷とダウンロードには無料会員登録が必要で、トップページには
「作成したデザインを印刷・ダウンロードするには無料の会員登録が必要です」とある[^dac-top]。
利用規約は ACワークス株式会社を運営者とし、2026-08-21 に一部改訂されている。
規約上、有料サービスは別途定める規約に従うとされる[^dac-terms]。

R2 の調査ではランディングページに「※無料プランのは範囲内」という注記と、
保存形式が JPG/PNG/PDF であることが引用された。しかし親と R4、R5 が再取得した範囲では
当該注記と JPG/PNG の明記を確認できず、現時点では未確認として扱う。
PDF 保存（印刷用 350dpi）は別の公式記事で確認できた[^dac-pdf]。

### はがきデザインキット 2027

日本郵便グループの公式サービスで、2026-11-02 に 2027 年お正月版を開始した[^kit-top]。
利用料は無料だが、通信費は利用者負担と規約に明記されている[^kit-terms]。

Windows での利用はウェブ版が中心になる。推奨環境は「Edge最新版、Chrome最新版、
Safari最新版（macOS版のみ）」で、Windows 11 の Edge は対象と読めるが、
OS 名としての「Windows 11」の明記はない[^kit-env]。
PC インストール版は 2020 年度で提供が終了し、再開予定もないと公式に案内されている[^kit-guide]。
スマホアプリ版（iOS/Android）は別途存続する。

できることは三つに限られる。公式 FAQ には
「年賀状のデザインデータ作成」「自宅プリント用デザインデータ（PDF）のダウンロード」
「デザインデータのコンビニプリント」が挙げられている[^kit-guide]。
ウェブ版は直接プリンタ出力に対応せず、PDF を保存してから印刷する。
宛名面の PDF は 2022 年度の印刷注文終了に伴い提供終了している[^kit-guide]。

セブン-イレブンのマルチコピー機を使う場合、プリント代は 1 枚 80 円で
はがき代は別。宛名面は印刷できず、利用者自身がはがきをセットするセルフサービスである[^kit-store]。

### ブラウザで宛名 PDF を作る三つのツール

いずれもインストール不要で、住所録から縦書きの宛名 PDF を作るとサイトが主張する。

- 年賀状.jp: Excel（.xlsx）と CSV を読み込み、はがき実寸 100×148mm の PDF を
  全員分まとめて作れる。登録不要。規約は 2026-11-01 制定、2026-11-06 改定で、
  運営者は K2DESIGN（大阪府）。Google AdSense と Amazon アソシエイトの収益導線がある[^nengajyo]。
- 宛名てこり: CSV をドロップするだけとし、印刷は Chrome / Edge / Arc などの
  Chromium 系を推奨、スマートフォンからの印刷は非対応と明記する[^tecoli]。
  プライバシーページの運営は tecolicom で、アクセス解析・広告・Cookie は
  使わないとし、サイト全体に Content-Security-Policy を設定したと記載する[^tecoli-privacy]。
  更新日の記載は確認できなかった。
- あて名かんたん印刷: CSV・Excel・JSON を読み込み、枚数制限なし・登録なしを
  謳う。一度使うと対応ブラウザでオフラインでも使えるという[^kantan]。
  © 2026 かんたんツールズの表記とライセンス一覧ページはあるが、
  利用規約とプライバシーポリシーのページは 404 で、更新日の明記はない[^kantan-lic]。

三サイトとも「住所はサーバーへ送信されない」と記載している。今回の調査ではページ上の
記述を確認したが、実際の通信挙動は独立検証していない。機密性を重視する場合は、
サンプル住所でブラウザの開発者ツールのネットワークタブを確認してから使うこと。

### Epson Photo+（条件付き）

ダウンロードページの対応 OS に「Windows 11 / Windows 11 ARM版」が明記されている[^epson-readme]。
住所録の編集・印刷、CSV 書き出し、他社製アプリからの住所録インポート、
年賀状テンプレートによる印刷も公式に確認できた[^epson-readme]。

ただし、最新版は Ver.4.0.4.0（公開日 2025-10-31）で、変更点は 2026 年賀状コンテンツに
関するもの。2027 年版対応の明記はない。ソフトウェア種別は「添付ソフト」で、
使用条件は「対象製品をご使用になる目的においてのみ」とされ、「無料」の明記もない。
PDF 出力と他社プリンターでの利用可否も未確認である。
Canon と Brother の年賀状無料ソフトについても、公式原典では確認できなかった。

### GitHub 上の OSS

| リポジトリ | 評価 |
| --- | --- |
| inaniwaudon/nenga-atena | 縦書き・PDF/PNG・CSV。2023-11 まで更新。公開サイト生存は確認済み[^atena]。 |
| yousan/gss-hagaki | Google Cloud のサービスアカウントと PHP/composer が必須で不採用。 |
| 34j/typst-hagakiii | Typst の導入が必要、stars 1 で実績が極小。 |
| yoshinari-nomura/atenac | Ruby + TeX または Docker が必要。ライセンスが未確認。 |
| mkouhei/Genenga | Debian パッケージ前提、最終 push が 2019-04-07。 |

nenga-atena のライセンスは API と LICENSE が MIT だが、package.json は ISC で不整合である。

## 住所録の移行

筆ぐるめ 34 は住所録を「CSV(Shift-JISに限る) / Jアドレス / ContactXML 1.1a」へ
書き出せる。OS は Windows 11 / Windows 10 で、1 カード 59 項目（Unicode対応）、
人名外字対応項目 9 項目と明記されている[^fudegurume-release]。

筆まめについてはサポートページの Ver.30 情報で
「ContactXML1.1a - テキストファイル（CSV形式､TAB区切り､空白区切り） - Jアドレス -
vCard形式 - Outlook97～2019」の読み込み・書き出しが確認できた[^fudemame-7016]。
書き出し手順は「［ファイル］→［他の住所録形式で保存］→［区切り文字形式ファイル（*csv、*txt）］」である[^fudemame-7005]。
現行の Ver.37 での同等確認はできていない。

移行時の注意点は二つ。筆まめの出受記録は他ソフトや CSV へ引き継げないと公式にある[^fudemame-7324]。
人名外字は独自フォント変換で、CSV 書き出し時に外字情報が保持されるかは明記がない。
略字化のリスクに備え、書き出し前に通常漢字へ正規化した別 CSV を用意するとよい。

Windows 11 固有の書き出し手順は公式に確認できず、無料体験版での書き出し可否も未確認である。

## 印刷とコスト（2027 年）

- 2027 年用お年玉付き年賀はがきの 1 枚単価は、無地・無地（くぼみ入り）・
  インクジェット紙が 85 円、絵入り［寄付金付］の全国版・地方版が 90 円（85 円＋5 円）[^nenga-plain]。
- お手軽年賀はがきは、16 絵柄の 5 枚入りが 890 円、4 絵柄の 3 枚入りが 560 円、
  箔押し 5 枚入りが 920 円。通常の無地・絵入りの枚数別セット価格は未確認[^nenga-products]。
- はがきデザインキットのコンビニ印刷は 80 円／枚＋はがき代で、宛名は印刷できない[^kit-store]。
- ラクスルの 2027 年年賀状は、片面カラー 100 部が早割で 14,550 円（税込）。
  早割は 2026-11-30 までで、通常販売価格は 16,062 円〜。はがき代・宛名印刷代・
  投函代行費用が料金に含まれ、PDF 入稿に対応する[^raksul]。
  同ページには 12/20 の引受開始と 12/27 の最終投函日も記載されるが、
  日本郵便の公式原典ではない。
- Windows 11 には Microsoft Print to PDF が含まれ、印刷ダイアログで
  「Microsoft Print to PDF」を選ぶと PDF として保存できる[^ms-pdf]。
  Edge の「PDF に保存」は第三者の案内ページで確認できるが、Microsoft 公式の明記は未確認である。

## 未確認事項

- 日本郵便による年賀状の宛名面の書き方（郵便番号枠、差出人、縦書き）の公式原典。
  複数の URL で取得失敗または 404 となった。
- デザインAC の「※無料プランのは範囲内」という注記と、JPG/PNG 保存の明記。
- はがき作家 Free の PDF 出力の有無と、差し込み不可を直接示す文言。
- Epson Photo+ の 2027 年対応、無料性、PDF 出力、他社プリンターでの利用可否。
- Canon と Brother の年賀状無料ソフトの有無。
- 三つのブラウザ宛名ツールが実際に住所を送信しないことの独立検証。
- 筆まめ現行 Ver.37 の住所録書き出し形式と、通常年賀はがきの枚数別セット価格。

## 推奨される次の一手

1. Windows 11 Home の Edge で、はがき作家 20 Free、デザインAC、
   はがきデザインキット 2027 を開き、サンプル住所 3 件で
   「CSV 読み込み → 宛名 PDF → 普通紙に試し印刷」まで通す。
2. 2027 年素材を重視するなら、デザインAC かはがきデザインキットをデザイン面に使い、
   宛名は別ツールで作る二本立てにする。
3. 住所を外部に出したくないなら、ブラウザ内処理を謳う三つのツールのうち
   規約が明確な年賀状.jp か宛名てこりを、サンプル住所で通信確認してから使う。
4. 印刷は自宅印刷（はがき 85〜90 円＋インク）とラクスル（100 部 14,550 円、
   早割は 11/30 まで）を枚数で比較する。

## 出典

[^sakka-dl]: はがき作家公式ダウンロードページ <https://www.hagakisakka.jp/download/hag_free_dl.html>

[^sakka-store]: Microsoft Store 商品情報 <https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds=9NCSNPKSRM52&languages=ja-JP&market=JP>

[^sakka-faq]: はがき作家 Professional/Free 機能比較表 <https://www.hagakisakka.jp/faq/hag_qa_etc02.html>

[^sakka-toc]: はがき作家 製品概要 <https://www.hagakisakka.jp/product/hag_toc.html>

[^sakka-2027]: 2027 年（未年）年賀テンプレート <https://www.hagakisakka.jp/product/hag_temp_nenga.html>

[^sakka-export]: 裏面デザインの画像ファイルへの書き出し <https://www.hagakisakka.jp/product/hag_toc_ura08.html>

[^dac-nenga]: デザインAC 2027 年年賀状特集 <https://www.design-ac.net/nenga>

[^dac-list]: デザインAC 年賀状テンプレート一覧 <https://www.design-ac.net/free-template/new-year-card>

[^dac-top]: デザインAC トップページ <https://www.design-ac.net/>

[^dac-terms]: デザインAC 利用規約 <https://www.design-ac.net/terms>

[^dac-pdf]: デザインAC 年賀状印刷ガイド <https://www.design-ac.net/articles/wp-json/wp/v2/posts?slug=nengajo-print-guide>

[^kit-top]: はがきデザインキット 公式サイト <https://design-kit.jp/>

[^kit-terms]: はがきデザインキット 利用規約 <https://design-kit.jp/terms/>

[^kit-env]: 推奨利用環境 <https://design-kit.jp/guide/environment/>

[^kit-guide]: ご利用ガイド・よくあるご質問 <https://design-kit.jp/guide/>

[^kit-store]: セブン-イレブンでのプリント <https://design-kit.jp/point/printservice/seven_print/>

[^nengajyo]: 年賀状.jp 宛名印刷ツール <https://nengajyo.jp/atena/maker/>

[^tecoli]: 宛名てこり <https://atena.tecoli.com/>

[^tecoli-privacy]: 宛名てこり プライバシー <https://atena.tecoli.com/privacy.html>

[^kantan]: あて名かんたん印刷 <https://atena.kantan-tools.com/>

[^kantan-lic]: あて名かんたん印刷 ライセンス <https://atena.kantan-tools.com/licenses/>

[^epson-readme]: Epson Photo+ ダウンロードページ <https://www.epson.jp/dl_soft/readme/44475.htm>

[^atena]: inaniwaudon/nenga-atena README <https://github.com/inaniwaudon/nenga-atena>

[^fudegurume-release]: 筆ぐるめ 34 対応形式 <https://www.fudegurume.jp/support/fg/win/release/>

[^fudemame-7016]: 筆まめ Ver.30 住所録形式 <https://www.fudemame.net/support/support/product/fude30/faq/7016.html>

[^fudemame-7005]: 筆まめ Ver.30 CSV 保存手順 <https://www.fudemame.net/support/support/product/fude30/faq/7005.html>

[^fudemame-7324]: 筆まめ Ver.30 出受記録の移行制限 <https://www.fudemame.net/support/support/product/fude30/faq/7324.html>

[^nenga-plain]: 2027 年用年賀はがき 無地 <https://nenga.yu-bin.jp/products/plain.html>

[^nenga-products]: 2027 年用年賀はがき 商品一覧 <https://nenga.yu-bin.jp/nenga_products/>

[^raksul]: ラクスル 年賀状印刷 <https://raksul.com/print/new_years_card/>

[^ms-pdf]: Microsoft Print to PDF の案内 <https://support.microsoft.com/en-us/outlook/mail/save-an-outlook-message-as-a-eml-file-a-pdf-file-or-as-a-draft>
