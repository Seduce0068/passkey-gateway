---
type: Report
title: "パスキーゲートの残監査（2026-12-01）"
description: "Caddy ログのトークン露出、rd のオープンリダイレクト、Cookie の SameSite、sudo helper の可読性を確認した結果"
tags:
  - passkey
  - security
  - audit
generated:
  by: dsh-agent
  at: "2026-12-01T22:20:00+09:00"
verified:
  by: dsh-agent
  at: "2026-12-01T22:18:00+09:00"
status: stable
---

## 1. Caddy のログにトークンは出ない（問題なし）

`:18889`（`:8445` の実体）は `log { output stdout; format console }` で
アクセスログを出している。トークンが記録されていないかを実測した。

| 確認項目 | 結果 |
| --- | --- |
| ログ中の `token=` の出現回数 | **0 件** |
| 機微ヘッダのマスク | `REDACTED` あり |

Caddy は `Cookie` / `Set-Cookie` / `Authorization` を自動で伏せる。
またトークンは `rewrite` で Caddy が付与するため、
クライアントが送った URI には含まれず、ログにも残らない。

## 2. DSH 側の journal にはトークンが残る（未解決）

```text
journalctl --user -u dsh-web-agentrouter | grep -c 'token='
→ 64
```

DSH は起動時に `dsh web: https://…/?token=…` を平文でログに出す。
`dsh-token-export.sh` はこの行からトークンを抽出しているため、
ログから消すと自動付与が壊れる。**抽出元と漏洩面が同一**という構造的な問題。

緩和の選択肢:

1. DSH 側でトークンを含まない行に別途書き出す（本来の解決。上流変更が要る）
2. journal の閲覧権限を絞る（`adm` グループ等。要 root）
3. 現状を受け入れる。読めるのは同一ユーザーと `adm` のみで、
   同一ユーザーは既にトークンファイルも読めるため、権限昇格にはならない

実害は限定的なので、記録のみで今回は変更しない。

## 3. `rd` にオープンリダイレクトは無い（問題なし）

oauth2-proxy の `whitelist-domain` はインスタンスごとに正しく制限されている。

| インスタンス | whitelist-domain |
| --- | --- |
| `:8443` | `…ts.net:8443` |
| `:8445`（agentrouter） | `…ts.net:8445` |
| `:8446` | `…ts.net:8446` |
| 旧 `:18890` | `…ts.net` |

`rd` に外部ホストを指定しても拒否される。ただし次の 1 点は残存する。

- `:8445` の catch-all ハンドラは `rd=…:8445{uri}` と **元のクエリを保持する**。
  正規経路（`/` と `/gate-done`）はトークンなしの `rd` を使うため問題ないが、
  **手動でトークン付き URL を開いた場合**は `rd` 経由でトークンが
  oauth2-proxy のログやブラウザ履歴に残り得る。
  自動付与が有効な現在は手動 URL を使う必要がないため、実害は小さい。

## 4. Cookie の SameSite はインスタンスごとに違う（記載を修正）

AGENTS.md は「oauth2-proxy の Cookie は `SameSite=None` に変更済み」と
一律に書いていたが、実装は次のとおりだった。

| インスタンス | `--cookie-samesite` | 行 |
| --- | --- | --- |
| staging（`:8443`） | `lax` | 89 |
| **agentrouter（`:8445`）** | **`none`** | 129 |
| web（旧 `:18890`） | `lax` | 164 |
| opencode（`:8446`） | `lax` | 201 |

PWA のホーム画面起動（`Sec-Fetch-Site: cross-site`）を通すために
`none` が要るのは agentrouter ゲートだけである。
AGENTS.md をこの実態に合わせて修正した。**実装の変更はしていない。**

## 5. sudo helper の監査（ソースで実施）

インストール済みの `/usr/local/sbin/dsh-root-helper` は `0700 root` で読めないが、
**ソースが `scripts/root-helper.sh` としてリポジトリ内にある**ため内容を監査できた。

### 構造

サブコマンドは `mount-disk` / `umount-disk` / `block-tailnet` / `publish-backup` /
`collect-sudoers` / `restart-stack` / `check-block` / `ufw-status` / `verify-backup`
の固定集合で、`case` 文による分岐のみ。**任意コマンドの実行経路は無い**
（`eval` や `bash -c "$arg"` を使っていない）。

### 見つけた不備

| 箇所 | 内容 | 重大度 |
| --- | --- | --- |
| `verify-backup` | `dir` 未検証。`..` や絶対パスで任意位置の `SHA256SUMS` を root で読ませられる | 低 |
| `publish-backup` | `src` が任意。`cp -a` を root で行うため `/` を渡すとディスクを埋められる | 低〜中 |
| `collect-sudoers` | sudoers を `<user>` 所有で複製するため、root 専用ポリシーを読める | 低 |

いずれも「root で任意のファイル操作」に直結するものではないが、
引数検証が緩い状態だった。

### 修正（ソースのみ、未配備）

1. `verify-backup`: `dir` を `^[A-Za-z0-9._-]+$` に限定し、`.` と `..` を拒否
2. `publish-backup`: `src` が `/` でないこと、および**呼び出しユーザー所有**であることを要求
   （ステージングディレクトリは必ず呼び出し側が作るため）

`bash -n` と shellcheck を通過。検証ロジックは `..` / `../etc` / `/etc` / `.` を
拒否し、通常の名前を受け入れることを確認済み。

### 配備と検証（2026-12-01 実施）

`agent-sudo.sh` 経由で root 権限を得て（顔認証で即時通過）配備した。

| 項目 | 結果 |
| --- | --- |
| 旧版のバックアップ | `/usr/local/sbin/dsh-root-helper.bak-20261201-221208` |
| 配備後の所有者・権限 | `root:root` / `0700` / 3373 バイト |
| ソースとのハッシュ | **一致（HASH_MATCH）** |
| 構文 | `bash -n` 通過 |
| 呼び出し | 引数なしで usage を表示（正常） |

引数検証が実際に効くことも root で確認した。

| 引数 | 結果 |
| --- | --- |
| `..` | 検証で拒否 |
| `../etc` | 検証で拒否 |
| `/etc` | 検証で拒否 |
| `.` | 検証で拒否 |
| `ok-name` | 検証を通過（その後、対象ディレクトリ不在で停止） |

## 5b. sudoers の実体（確認済み）

root で読んだ結果は次のとおり。**どちらも `NOPASSWD`**。

```text
# 50-dsh-root-helper
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper *

# 51-system-update
<user> ALL=(root) NOPASSWD: /usr/bin/snap, /usr/bin/apt, /usr/bin/apt-get
```

### この内容の意味

1. `dsh-root-helper *` の `*` は**引数を制限していない**。
   つまり sudoers 側の防御は無く、**ヘルパー内部の検証が唯一の境界**である。
   今回の引数検証強化はここに直接効く。
2. `51-system-update` は `apt` / `apt-get` / `snap` を引数自由で許可している。
   `apt` は保守スクリプトを実行できるため、実質的に root 相当である。
   「A案」として記録された既存の設計判断だが、
   ヘルパーを固くしても **apt 経由の迂回路が残る**ことは認識しておくべき。

### 推奨（未実施）

- sudoers を**サブコマンド単位**に締める
  （`… dsh-root-helper mount-disk`、`… umount-disk` のように列挙する）
- `apt` の許可を `apt-get update` などに限定する。
  ただし自動更新の動作に影響するため、変更前に更新フローの確認が必要

`/etc/sudoers.d/50-dsh-root-helper` と `51-system-update` は
`r--r----- root root` で、許可されている引数の範囲は確認できていない。スクリプト側は `sudo -n` で
`dsh-root-helper <固定サブコマンド>` のみを呼んでいる。
sudoers が引数まで縛っているかは未検証。

| 対象 | 状態 |
| --- | --- |
| `/usr/local/sbin/dsh-root-helper` | `-rwx------ root root`（読めない） |
| `/etc/sudoers.d/50-dsh-root-helper` | `-r--r----- root root`（読めない） |

引数検証と権限昇格の余地を確認するには root 権限が必要で、
`agent-sudo.sh` によるパスキー承認（顔認証またはスマホ承認）を伴う。
**今回の監査では未検証**であり、次に明示的に承認を得たうえで
`sudo sh -n` と内容の読み取りを行うべき。

ヘルパーは `restart-stack` などの固定サブコマンドのみを受け、
引数をユーザー入力から取らない設計と記録されている
（`docs/passkey-sudo-design.md`）が、実物では確認できていない。

## 6. sudoers の絞り込み（2026-12-01 実施）

### 判明した制約: sudo-rs は引数パターンを表現できない

この環境の sudo は **sudo-rs 0.2.13**（Rust 実装）で、次の制約があった。

| 試した書き方 | 結果 |
| --- | --- |
| `/usr/bin/apt -o DPkg::… update` | 構文エラー（`expected host name`） |
| 引数を引用符で囲む | 構文エラー |
| `-o` をエスケープ / `--` 区切り | 構文エラー |
| 引数にワイルドカード | `wildcards are not allowed in command arguments` |
| `snap refresh *` | 同上 |
| 引数なしの `/usr/bin/apt` | 構文 OK（＝引数は任意） |

原因は `DPkg::Lock::Timeout=600` の**コロン**で、sudoers では
`host:port` と解釈されるため。つまり **`apt -o …` を引数固定で
書くことは不可能**である。

なお `sudo -l <cmd>` は sudo-rs では許可判定に使えない
（`/usr/bin/bash` まで ALLOW と表示された）。検証は実際に
`sudo -n` で実行して確かめる必要がある。

### 採用した設計: ヘルパーを無引数にする

引数を sudoers で固定できないなら、**引数自体を無くす**のが正しい。
`root-helper.sh` の引数付きサブコマンドを無引数に変えた。

| サブコマンド | 変更 |
| --- | --- |
| `publish-backup DIR NAME` | 引数なし。最新の `.stage.*` と `.backup-name` から解決 |
| `collect-sudoers DIR` | 引数なし。最新の `.stage.*` へ退避 |
| `verify-backup DIR` | 引数なし。`$MNT/$BKROOT` の最新世代を検証 |

`backup-offsite.sh` も追随させ、公開名を `$stage/.backup-name` に書いてから
`publish-backup` を無引数で呼ぶようにした。

### 配備した sudoers

```text
# 50-dsh-root-helper（9行、すべて引数なし）
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper mount-disk
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper umount-disk
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper block-tailnet
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper check-block
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper restart-stack
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper ufw-status
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper collect-sudoers
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper publish-backup
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper verify-backup

# 51-system-update
<user> ALL=(root) NOPASSWD: /usr/bin/apt
<user> ALL=(root) NOPASSWD: /usr/bin/snap
```

`apt-get` は**削除した**（`system-all-update --dry-run` で `apt` しか使わないことを確認済み）。

### 検証（実行ベース）

| コマンド | 結果 |
| --- | --- |
| `helper check-block` | rc=0（許可） |
| `helper ufw-status` | rc=0（許可） |
| `helper collect-sudoers`（偽ステージで実測） | 3ファイル複製（許可・動作） |
| `helper publish-backup`（ステージ無し） | `no staging directory` で停止＝経路は通る |
| `helper arbitrary-cmd` | **rc=1 拒否** |
| `/usr/bin/apt-get` | **rc=1 拒否** |
| `/usr/bin/id` | **rc=1 拒否** |
| `visudo -c` | 3ファイルとも OK |
| watchdog / ゲート | exit=0 / 200・302・302 |

### apt の引数固定は「ラッパー経由」で解決した（2026-12-01 追記）

ソースが公開されていることが分かった（`Seduce0068/system_all_update`）ため、
`system-all-update` の呼び出し自体を変更した。

`sudo apt -o …` を直接呼ぶ代わりに、**root 所有の無引数ラッパー**を通す。

| ラッパー | 実行内容 |
| --- | --- |
| `/usr/local/sbin/dsh-apt-update` | `apt -o DPkg::Lock::Timeout=600 update` |
| `/usr/local/sbin/dsh-apt-upgrade` | 同 `upgrade -y`（任意の1引数は名前を検証） |
| `/usr/local/sbin/dsh-apt-autoremove` | 同 `autoremove -y` |
| `/usr/local/sbin/dsh-snap-refresh` | `snap refresh`（任意の1引数は名前を検証） |

ラッパーは `root:root 0755` で、引数は自分で検証する（`^[a-z0-9][a-z0-9.+-]*$`、
2個以上は拒否）。sudoers 側は**プログラムパスだけ**を並べればよい。

```text
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-apt-update
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-apt-upgrade
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-apt-autoremove
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-snap-refresh
```

### 検証（ラッパー経由）

| 確認 | 結果 |
| --- | --- |
| `sudo -n /usr/bin/apt -o DPkg::… update` | **rc=1 拒否**（旧経路は閉じた） |
| `sudo -n /usr/bin/apt-get` | rc=1 拒否 |
| `sudo -n /usr/bin/snap refresh` | rc=1 拒否 |
| `sudo -n .../dsh-apt-update` | **rc=0**（実際に apt update が走り 28 件更新可能と表示） |
| `sudo -n .../dsh-apt-upgrade 'bad name; id'` | rc=2 `invalid package name` |
| `sudo -n .../dsh-apt-upgrade '-o'` | rc=2（オプション注入を拒否） |
| `sudo -n .../dsh-apt-upgrade a b` | rc=2 `too many arguments` |
| `sudo -n .../dsh-snap-refresh ''` | rc=2 `invalid snap name`（＝sudo は許可している） |
| `visudo -c` | 3ファイルとも OK |
| 新バイナリの `--dry-run --system-only` | ラッパー経由のコマンドを出力 |

これで **`apt -o Pre-Invoke` による root 相当実行の経路は塞がれた**。

### 変更の保管場所

- ソース: `.scratch/system_all_update`（`--depth 1` クローン、コミット `aec3825`）
- バイナリ: `~/.local/bin/system-all-update`（旧版は `.bak-20261201-224257`）
- ラッパー: `passkey-gateway/scripts/root-helpers/`（配備先 `/usr/local/sbin/`）

公開リポジトリへは**設定スイッチ方式で push した**（`7bae9f1`）。

- ラッパーが存在すればそれを呼び、無ければ従来どおり `sudo apt` /
  `sudo snap refresh` を直接呼ぶ（呼び出しごとにファイル存在を確認）
- このため他の環境では挙動が変わらず、汎用ツールのまま保てる

両経路を実測で確認した。

| 条件 | 生成されるコマンド |
| --- | --- |
| あり（実機） | `sudo /usr/local/sbin/dsh-apt-update` |
| 無し（判定を一時的に false にして検証） | `sudo apt -o DPkg::… update` |

`cargo clippy -- -D warnings` は警告なし。`cargo fmt --check` の差分は
`1113` 行目（`--install-service` の表示）で、**変更前の HEAD でも同数**出る
既存のものであり、今回の変更範囲は整形済みである。

## まとめ

| 項目 | 判定 |
| --- | --- |
| Caddy ログのトークン | 問題なし（0 件、マスクあり） |
| DSH journal のトークン | 残存（構造的、実害は限定的） |
| `rd` のオープンリダイレクト | 問題なし（whitelist で制限） |
| `rd={uri}` のトークン保持 | 残存（正規経路では発生しない） |
| Cookie SameSite | 実態に合わせて AGENTS.md を修正 |
| sudo helper の引数検証 | 監査・強化・**配備済み**（ハッシュ一致を確認） |
| sudoers の内容 | 確認済み。`helper *` と `apt` が引数自由・NOPASSWD |
| sudoers の絞り込み | **未実施**（更新フローへの影響確認が必要） |
