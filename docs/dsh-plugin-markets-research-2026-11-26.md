---
type: Reference
title: DSH プラグインマーケット／インデックスの調査
description: DSH Discover に追加できるコミュニティ・プラグインインデックスの著名案件を調べた出典付きレポート
tags:
  - dsh
  - plugin-market
  - research
generated:
  by: lead/dsh
  at: '2026-11-26T01:15:09+09:00'
status: draft
---

## 調査範囲と除外範囲

- 範囲: DSH の Discover タブ（Plugins → Discover → Add index source）で読める
  `format 1` インデックスのうち、コミュニティで著名なもの。
- 情報源: 公式ドキュメント、GitHub API / リポジトリ、各インデックスの実 URL。
- 除外: プラグイン単体の紹介、format 1 でない独自カタログの詳細な中身。
- 方法: `swarm-research`（web / local）を完全無制限プロファイルで実施。
  R1 で 3 観点並列、R2 で実数確認、R4 で敵対的互換性検証、R6 で親が集約した。

## 結論（先に読むべきこと）

1. **DSH 公式のプラグインインデックスは存在しない。**
   公式ガイドに「DSH ships no index source」とあり、バンドル README にも
   「There is no official index; Discover lists only the index sources the user adds.」と明記。
   公式が提供するのは format 1 の仕様・バリデーター・リファレンスジェネレーターのみ。
2. **現在の環境に登録済みのインデックスは `https://dshopen.org/index.json` の 1 件だけ。**
   これは Open Plugin Market（polang233/dsh-plugin-index）のミラーで、
   `https://polang233.github.io/dsh-plugin-index/index.json` と SHA-256 が完全一致する。
3. **著名な代替候補は `awesome-dsh-plugin.com`（6,885 件）が最大。**
   現行の dshopen.org（1,487 件）の約 4.6 倍。format 1 でそのまま追加できる。
4. **「format 1 でない」候補をそのまま Discover に追加してはならない。**
   LivXue/dsh-plugin-shop（schemaVersion 5）、zhu1090093659 community.json（トップレベル配列）、
   ymck-x（分片方式）は DSH の要点検で拒否される。

## 確認済み事実（インデックス別）

### dshopen.org / polang233/dsh-plugin-index（現行・登録済み）

| 項目 | 値 |
| --- | --- |
| URL | `https://dshopen.org/index.json` |
| ミラー | `https://polang233.github.io/dsh-plugin-index/index.json` |
| format | 1 |
| 収録数 | **1,487** プラグイン（2026-11-26T01:12:01+09:00 時点） |
| HTTP | 200 / `application/json; charset=utf-8` / 2,385,077 bytes |
| ライセンス | GPL-3.0 |
| 同一性 | 両 URL の SHA-256 が `0234a46d…25ce` で一致（バイト単位で同一） |

根拠: [dshopen.org/index.json](https://dshopen.org/index.json)、
[polang233/dsh-plugin-index](https://github.com/polang233/dsh-plugin-index)、
[maintenance.md](https://github.com/polang233/dsh-plugin-index/blob/main/docs/maintenance.md)

### awesome-dsh-plugin.com（最大規模・追加候補）

| 項目 | 値 |
| --- | --- |
| URL | `https://awesome-dsh-plugin.com/index.json` |
| format | 1 |
| 収録数 | **6,885** プラグイン（2026-11-26T01:12:06+09:00 時点） |
| HTTP | 200 / `application/json; charset=utf-8` / 5,621,613 bytes |
| リポジトリ stars | 25,635（2026-11-25 push） |
| ライセンス | CC0-1.0 |

根拠: [awesome-dsh-plugin.com/index.json](https://awesome-dsh-plugin.com/index.json)、
[awesome-dsh-plugin/awesome-dsh-plugin](https://github.com/awesome-dsh-plugin/awesome-dsh-plugin)、
[market-index.mjs](https://github.com/awesome-dsh-plugin/awesome-dsh-plugin/blob/main/scripts/lib/market-index.mjs)

### その他の format 1 候補

| インデックス | 収録数 | 判定 |
| --- | --- | --- |
| [Alice39s/agent-stash](https://alice39s.github.io/agent-stash/index.json) | 11 | 追加可。小規模・個人用 |
| [brokep/grok-bots](https://raw.githubusercontent.com/brokep/grok-bots-for-deepseek-harness/main/docs/index.json) | 90 agent presets | 追加可。第 3 者コンテンツは利用者が確認 |
| [REALOIYO/dsh-plugin-market](https://realoiyo.github.io/dsh-plugin-market/index.json) | 未集計 | format 1 だが **2026-11-05 で凍結・維持停止** |

### 追加不可／要変換（敵対検証で却下）

| インデックス | 理由 |
| --- | --- |
| [LivXue/dsh-plugin-shop](https://LivXue.github.io/dsh-plugin-shop/v1/index.json) | `schemaVersion: 5` のハッシュ付きマニフェストで `plugins` がオブジェクト。`format: 1` ではない |
| [zhu1090093659/dsh-community-plugins](https://raw.githubusercontent.com/zhu1090093659/dsh-community-plugins/main/community.json) | トップレベルが配列。format 1 生成物に変換が必要 |
| [ymck-x/dsh-plugin-index](https://cj.codexve.cn/) | 統計＋分片（`p/<stamp>-N.json`）方式で独自 UI を持つ DSH プラグイン。Discover 用ではない |
| Sunrisepeak/dsh-index | `.xpkgindex.json` ベース（xlings 用）。format 1 未確認 |

## 公式の立場（引用）

- ガイド: 「DSH ships no index source. Select **Discover**, choose **Add index source**,
  and enter the URL of an index file.」
- バンドル README: 「There is no official index; Discover lists only the index
  sources the user adds.」
- Discover ノート: 「No official market exists, so DSH cannot ship a default source;
  the sources are user data.」
- 形式: `format` は整数 `1`、`title` は必須（`LocalizedText`）、`plugins` は配列必須。

出典: [plugin-market.md](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/4b399c39a6d1479cd84ca591b4d7c88e24d38a96/docs/user/guide/plugin-market.md)、
[Managing plugin indexes](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/4b399c39a6d1479cd84ca591b4d7c88e24d38a96/packages/boot/plugin-market/README.md)、
[format types.ts](https://raw.githubusercontent.com/deepseek-ai/deepseek-harness/4b399c39a6d1479cd84ca591b4d7c88e24d38a96/packages/util/plugin-market-index/src/types.ts)

## 推奨される次の一手

1. `https://awesome-dsh-plugin.com/index.json` を `config.indexes` に追加し、
   Discover で表示されるか確認する（1 コミット 1 変更で同期・プッシュ）。
2. 既存の dshopen.org と併用する場合、同一プラグインの重複表示に注意する。
3. 追加前に各インデックスの `format` と `plugins` 配列長を再取得し、
   取得日時を記録する（収録数は日々変動する）。

## 未確認事項

- awesome-dsh-plugin が「公式 Discover のインデックス源之一」であるという
  REALOIYO README の主張は、公式ドキュメントでは裏付けられなかった（公式は「インデックスなし」）。
- REALOIYO の正確な収録数（README は 7,123 プラグイン / 58,629 バージョンと記載するが本調査では未集計）。
- 各インデックスの継続性（更新頻度・削除ポリシー）は今後の監視が必要。
