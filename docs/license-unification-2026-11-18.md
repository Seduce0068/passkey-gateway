---
type: ADR
title: "個人リポジトリのライセンスを AGPL-3.0-or-later に統一"
description: "MIT / Apache-2.0 だった 5 リポを AGPL-3.0-or-later へ変更し、上流通知を保持した記録"
tags:
  - license
  - agpl
  - repository
  - compliance
generated:
  by: "dsh-agent"
  at: "2026-11-18T01:04:28+09:00"
verified:
  by: "dsh-agent"
  at: "2026-11-18T01:15:32+09:00"
status: "approved"
---

## 背景

個人リポジトリの既定ライセンスは `AGPL-3.0-or-later`（`~/.agents/AGENTS.md` §4）だが、
以下の 5 リポは上流ライセンスの継承などを理由に MIT / Apache-2.0 になっていた。
ユーザーから「上流が MIT でも AGPL-3.0-or-later でよいので統一する。安全第一」と指示を受けた。

## 決定

5 リポすべてを `AGPL-3.0-or-later` に変更する。旧ライセンス本文は
`THIRD_PARTY_NOTICES.md` に丸ごと退避し、上流の著作権表示・許諾通知を失わないようにする。

## 対象と実施内容

| リポジトリ | 旧ライセンス | コミット |
| --- | --- | --- |
| `Seduce0068/openrustbooks` | MIT | `b44b063` |
| `Seduce0068/cordis-rs` | MIT | `4b0ed9f` |
| `Seduce0068/dsh-gpui-client-poc` | MIT | `aee8319` |
| `Seduce0068/dsh-gitbash-win` | MIT | `84fe114` |
| `Seduce0068/gpui-task-manager` | Apache-2.0 | `fdf6f62` |

変更したファイルは次のとおり。

- `LICENSE`: 標準 GNU AGPLv3 本文（5 リポで同一、SHA-256 先頭 `0d96a4ff68ad`）
- `THIRD_PARTY_NOTICES.md`: 旧 MIT / Apache-2.0 本文を退避（新規作成）
- `Cargo.toml` / `package.json`: SPDX 識別子を `AGPL-3.0-or-later` に変更
- `README.md` / `NOTICE.md`: ライセンス節と SPDX コメントを更新
- `deny.toml`（gpui-task-manager のみ）: `AGPL-3.0-or-later` を allow リストに追加

## 根拠

- FSF ライセンス一覧: いわゆる MIT ライセンス（Expat）は GPL 互換、
  Apache-2.0 は GPLv3 互換と明記されている。
  <https://www.gnu.org/licenses/license-list.html>（確認: 2026-11-18）
- SPDX の MIT 本文: 著作権表示と許諾通知を含めることが条件で、
  改変・再配布・sublicense は自由。
  <https://raw.githubusercontent.com/spdx/license-list-data/main/text/MIT.txt>
- AGPLv3 第 13 条: ネットワーク経由のやり取りでは対応ソースの提供が必要。
  <https://www.gnu.org/licenses/agpl-3.0.html>

## 検証結果

- 旧ライセンス本文の退避: 5 リポすべてでコピー前後の SHA-256 が一致
- リモートの `LICENSE` blob とローカルの SHA-256 が 5 リポすべて一致
- `cargo deny check licenses`（gpui-task-manager）: `licenses ok`
- GitHub API の license フィールド: 5 リポすべて `AGPL-3.0`
- CI: cordis-rs / dsh-gpui-client-poc / dsh-gitbash-win は success。
  openrustbooks は変更前から 3 回連続 failure（既存失敗）。gpui-task-manager は確認時点で queued

## 配布物の準拠監査

MIT の条件（著作権表示と許諾通知の保持）および Apache-2.0 §4 の再配布条件について、
実際の配布物まで確認した。

| 配布経路 | 確認方法 | 結果 |
| --- | --- | --- |
| Rust crate（4 リポ） | `git ls-files` | 通知ファイル追跡済み |
| npm | `npm pack --dry-run` | 両通知を同梱 |
| deb | 実ビルド + `dpkg-deb -c` | 4 ファイル同梱 |

同梱物の詳細は次のとおり。

- Rust crate: `THIRD_PARTY_NOTICES.md` が Cargo の既定 package に包含
- npm: `LICENSE` と `THIRD_PARTY_NOTICES.md`
- deb: `LICENSE` / `NOTICE.md` / `THIRD_PARTY_NOTICES.md` / `copyright`

Apache-2.0 §4 の各項目は次のとおり。

- (a) ライセンスのコピー: `THIRD_PARTY_NOTICES.md` に Apache-2.0 全文を保持し、deb にも同梱
- (b) 変更ファイルの通知: `THIRD_PARTY_NOTICES.md` と各 README に変更の旨を明記
- (c) 著作権・帰属通知の保持: `NOTICE.md` の帰属テーブルは変更せず維持
- (d) NOTICE の readable なコピー: deb に `NOTICE.md` として同梱

初回監査で npm の `files` と deb の `copyright` に不足を検出し、修正済み
（`e951f44`、`3fa8ea1`）。

## 残事項・注意点

- GitHub のライセンス検出は標準 AGPLv3 本文から `AGPL-3.0` と表示する。
  "or later" は `Cargo.toml` / `README.md` / `NOTICE.md` の SPDX で明示している。
- ライセンス未設定のリポ（17 件）は今回の対象外。
- `dsh-gitbash-win` は別エージェントの同時コミットにライセンス変更が含まれた。
  1 コミット 1 論理変更の原則からは逸脱するが、履歴改変は避けた。

## 参照

- [AGPLv3 本文](https://www.gnu.org/licenses/agpl-3.0.html)
- [FSF ライセンス一覧](https://www.gnu.org/licenses/license-list.html)
- [SPDX MIT License](https://spdx.org/licenses/MIT.html)
