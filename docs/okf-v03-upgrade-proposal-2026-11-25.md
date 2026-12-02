---
type: Reference
title: OKF v0.3 移行に向けた更新提案書
description: R1-spec の 10 件の指摘を反映した OKF v0.3 移行の更新提案。
tags:
  - okf
  - migration
  - proposal
generated:
  by: lead/dsh
  at: "2026-11-25T19:31:00+09:00"
status: draft
---

<!-- markdownlint-disable MD024 -->

## 概要

本提案は OKF v0.3 への移行に向け、R1-spec の指摘 10 件を反映した
更新内容をまとめる。対象は OKF スキル、検証スクリプト、および
グローバル AGENTS.md §8 の 3 点である。[^spec]

本文の行長は MD013 の 80 字に準拠する。SKILL.md:116 は 120 字と
しているため、しきい値の整合も実装時に検討する。

## 一次情報

| 情報源 | 位置 |
| :--- | :--- |
| OKF v0.3 SPEC | 527e81aff5, §3-§13 |
| 現行スキル | SKILL.md 1-302 |
| 検証スクリプト | okf_validate.rs 1-276 |
| グローバル指示 | AGENTS.md:192-212 |

<https://raw.githubusercontent.com/open-knowledge-format/open-knowledge-format/527e81aff5/SPEC.md>

## 指摘一覧

| ID | 内容 | 優先度 |
| :--- | :--- | :--- |
| 1 | date-only と Z の誤拒否 | high |
| 2 | trust tier の currency 判定 | high |
| 3 | verified のリスト形式と by/at | high |
| 4 | 必須キーが type 以外も要求 | high |
| 5 | type のクローズドリスト | high |
| 6 | status 語彙の誤り | high |
| 7 | actor 規約の未反映 | medium |
| 8 | パス解決ルールの未反映 | high |
| 9 | extension keys のガイダンス | medium |
| 10 | AGENTS.md §8 の更新 | high |

## 指摘 1: date-only と Z suffix の誤拒否

### 現状

- validator:18-30 は `±HH:MM` のみ許容し、138-142/155-159/167-170 が
  `Z` suffix を明示的に拒否する。
- SKILL.md:12,89-99,223-232,298-299 と AGENTS.md:200 も
  date-only と `Z` を禁止している。

### v0.3 要件

SPEC §5 は `date-time` と `full-date` の 2 形式を定義し、
`Z` を含むオフセット付き日時と date-only を MUST accept とする。
date-only はその日の UTC 開始時刻を意味する (§13.2)。

### 推奨変更

- `okf_validate.rs:18-30` の正規表現を 2 形式へ拡張する。

```rust
let re = Regex::new(
    r"^\d{4}-\d{2}-\d{2}(T\d{2}:\d{2}:\d{2}(Z|[+-]\d{2}:\d{2}))?$"
).unwrap();
```

- 138-142/155-159/167-170 の `Z` 拒否を削除する。
- YAML-native の日付/日時も値として受け付ける。
- SKILL.md:91-99,223-232,298-299 と AGENTS.md:200 を書き換える。

## 指摘 2: trust tier の currency 判定未実装

### 現状

`okf_validate.rs:150-161` は `verified` を mapping として読むだけで、
`generated.at` との比較も trust tier 算出も行わない。

### v0.3 要件

SPEC §5.3/§13.1 は `verified[].at >= generated.at` または
`generated` 欠如を current と定義し、current event のみから tier を
算出する。変更前のレビューは human-reviewed としない。

### 推奨変更

- `okf_validate.rs` に `compute_trust_tier(fm)` を追加する。
- event を正規化し、`generated.at` と比較して tier を表示する。

```rust
let current = events.iter().filter(|e| {
    generated_at.map_or(true, |g| e.at >= g)
});
```

## 指摘 3: verified のリスト形式が無視され by/at 必須が未検証

### 現状

`okf_validate.rs:150-161` は `as_mapping()` のみを扱い、リスト形式を
無視する。`by` の必須チェックも `at` の存在チェックもない。

### v0.3 要件

SPEC §5.2 は `verified` を event のリストとし、各 event に
`by` と `at` を REQUIRED とする。bare mapping は 1 要素リストとして
扱う MUST がある。必須キー欠如の event は無視し警告する (§11.2)。

### 推奨変更

- `verified` を `Vec<&Value>` へ正規化する (list / bare mapping)。
- 各 event で `by`, `at` の存在を検証し、欠如は警告とする。

```rust
let events: Vec<&Value> = match v {
    Value::Sequence(s) => s.iter().collect(),
    _ => vec![v],
};
```

## 指摘 4: 必須キーが type 以外も要求

### 現状

`okf_validate.rs:123-128` は `type`, `title`, `description`, `tags`,
`generated` を必須とする。SKILL.md:44-54 も同様に記載する。

### v0.3 要件

SPEC §3.2/§4.1/§11.1 は必須キーを `type` のみとし、
`type` のみの文書も完全に準拠する。任意キーの欠如で拒否しない。

### 推奨変更

- `okf_validate.rs:123` を `let required = ["type"];` に変更。
- 他のキーは欠如時に警告へ格下げする。
- SKILL.md:44-63 の必須/任意の表を §4.1 に合わせる。

## 指摘 5: type のクローズドリスト

### 現状

`okf_validate.rs:173-182` が 6 値のリスト外を `Invalid type` とする。
SKILL.md:227 も定義済み type を要求する。

### v0.3 要件

SPEC §4.1 は中央レジストリがなく、consumer は未知 type を
MUST accept する (§11.2)。

### 推奨変更

- 173-182 の拒否を削除し、未知 type は情報表示に留める。
- SKILL.md:227 のチェック項目を「未知 type も許可」へ変更。

## 指摘 6: status 語彙の誤り

### 現状

`okf_validate.rs:184-193` は
`draft/review/approved/deprecated/archived` を正当とし、
SKILL.md:62,84,278 も `review` / `approved` を用いる。

### v0.3 要件

SPEC §5.4 は `draft/stable/deprecated` の 3 値のみ。
欠如時は `stable`。未知値は `stable` ではなく、そのまま保持し
current knowledge の絞り込みから除外する (§11.2)。

### 推奨変更

- `let valid_status = ["draft", "stable", "deprecated"];` に変更。
- 未知値は拒否せず警告し、`stable` として扱わない。
- SKILL.md:62,84,262,278 とテンプレートの例を修正。

## 指摘 7: actor 規約が未反映

### 現状

SKILL.md:52,60-61,79-83 は `okf-generator` / `human` /
`security-team` などの自由文字列例のみ。`team:`、
`sources[].author`、`<scheme>:<id>` の規約がない。

### v0.3 要件

SPEC §7 は `generated.by`, `verified[].by`, `sources[].author` に
`<producer>/<version>` または `<scheme>:<id>` を要求する。
scheme は `human:`, `team:`, `process:` を定義し、
`human:` のみが human-reviewed tier を与える。

### 推奨変更

- SKILL.md:52,60-61,79-83 を §7 の例へ更新する。
- `sources[].author` を任意キー表 (SKILL.md:57-63) へ追加。
- validator に actor 形式の警告を追加し、`team:` は
  machine-confirmed として扱う。

## 指摘 8: パス解決ルールが未反映

### 現状

SKILL.md:59 は `resource` を正規 URL としてのみ説明し、
相対パス、バンドルルート、外部判定、RFC 3986 の記載がない。

### v0.3 要件

SPEC §6/§6.2 は scheme 付きを絶対 URL、`/` 始まりをバンドルルート、
その他を当該ファイルのディレクトリ基準とし、両形式を MUST resolve
とする。バンドル外は外部としてローカル読み込みを MUST NOT とする。
値は RFC 3986 の URI reference で大文字小文字を区別する。
§13.1 はこの変更を breaking とし、§12.1 に v0.2 fallback を記載。

### 推奨変更

- SKILL.md に §6 の解決ルールと path field 一覧を追記。
- validator に `resource`, `sources[].resource`, `superseded_by`
  などの解決チェックと外部パス警告を追加。
- `okf_version` 0.2 以下/未宣言時のみ bundle root fallback を許容。

## 指摘 9: extension keys のガイダンス欠如

### 現状

SKILL.md と validator に未知キーの扱いの記載がない。
validator は既知キーのみを検証し、未知キー保持の規約がない。

### v0.3 要件

SPEC §4.1/§11.2/§13.3 は producer が任意階層で extension key を
追加できるとし、consumer は未知キーを MUST NOT reject とする。
未知キーを変更しないよう保持し、将来 `x-` は定義しないため
`x-<producer>-<name>` を SHOULD とする。§8.1 は bundle-root
index.md でも extension key を許可する。

### 推奨変更

- SKILL.md に「extension keys」節を追加し、
  `x-<producer>-<name>` (例: `x-dsh-owner`) を推奨。
- validator は未知キーをエラーにせず、既存キーを保持する。
- AGENTS.md §8 の frontmatter 説明にも同様の注記を提案。

## 指摘 10: AGENTS.md §8 の更新

### 現状

- AGENTS.md:198 が GoogleCloudPlatform/knowledge-catalog を参照。
- AGENTS.md:200 が date-only を禁止し、オフセット必須とする。
- AGENTS.md:207-208 が `index.md`/`log.md` を例外として
  「フロントマターを持たず」と一括りに記述。

### v0.3 要件

SPEC §8.1 は bundle-root `index.md` に
`okf_version`, `title`, `description`, `license` の frontmatter を
許可する。サブディレクトリの `index.md` と `log.md` は
frontmatter を持たない (§9)。§5 は date-only と `Z` を許可する。

### 推奨変更

- 198 行目の URL を v0.3 SPEC の固定コミットへ変更する。

<https://raw.githubusercontent.com/open-knowledge-format/open-knowledge-format/527e81aff5/SPEC.md>

- 200 行目から「日付のみの表記は使わない」を削除し、
  2 形式 (date-time / full-date) を説明する。
- 207-208 行目を分割し、bundle-root `index.md` は
  `okf_version/title/description/license` 可、
  サブディレクトリ `index.md` と `log.md` は不可と明記する。

## 実施上の注意

- 本提案は提案のみであり、検証コマンドは実行していない。
- スキル (`~/.agents/skills/okf/`) の変更とグローバル
  `~/.agents/AGENTS.md` の変更にはユーザー承認が必要である
  (AGENTS.md §6, §12)。
- 承認後、実装は別作業として行い、標準検証ループ
  (formatter, compile, lint, targeted tests) を実行する。
- 本成果物の行長は MD013 80 字に準拠する。

[^spec]: OKF v0.3 SPEC (commit 527e81aff5)。
