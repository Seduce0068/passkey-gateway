# sudo権限の縮小: 準備完了・適用は承認待ち

## 現状

`/etc/sudoers.d/99-<user>-nopasswd` により `<user>` は **NOPASSWD: ALL**。
これは監査 C1（tailnet から未認証API経由で root 相当）の根本原因の一つ。

## 準備済み（Round 11 で実施・検証済み）

1. `/usr/local/sbin/dsh-root-helper` を配置（root:root 0700）。
   許可する固定操作のみ:
   - `mount-disk` / `umount-disk`（PARTUUID固定のバックアップ用パーティション）
   - `block-tailnet`（opencode 49374 の遮断。冪等）
   - `ufw-status`（状態記録用）
   - `publish-backup <stage> <name>`（マウント→コピー→SHA256検証→最大5世代の整理→アンマウント）
   - `verify-backup <dir>`（読み取り専用マウント＋ハッシュ照合）
2. ゲート側スクリプトは **すべて helper 経由**に移行済み（直接 `sudo -n` なし）。
3. 実証: バックアップが helper 経由で成功（`auto-*` 7.7M・検証OK）、`verify-backup` も成功。

## 適用する場合の sudoers（案・未適用）

`/etc/sudoers.d/99-<user>-nopasswd` を置き換える内容:

```text
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper
```

※ 引数付き実行を許可するには `.../dsh-root-helper *` が必要。helper 側で引数を検証している。
※ 適用前に `visudo -c -f` で構文検証し、元ファイルをバックアップする。

## 適用前に残る調査（重要）

ユーザー領域には **sudo を前提とするスクリプトが複数**ある:
`~/.local/bin/agy`, `opencoderust`, `howdy-alert.sh`, `system-all-update`, `kiro-cli`, `gh` など。
一括で NOPASSWD を外すとこれらが止まる可能性があるため、次の段階を推奨:

1. helper 用の許可行を**追加**（現行 NOPASSWD は維持）→ 動作確認
2. 上記スクリプトの sudo 利用を棚卸しし、必要な固定コマンドだけ許可に追加
3. 最後に `NOPASSWD: ALL` 行を削除 → 全機能を再試験

## 補足

`docker` グループ所属は実質 root 相当（Docker API 経由で任意操作可能）。
sudo を絞っても Docker 権限が残るため、必要に応じて別途検討する。

## 戻し方

`/etc/sudoers.d/99-<user>-nopasswd` のバックアップを戻し、`sudo -k` でキャッシュを消す。

## 更新（2026-11-08 16:55）

- 第2段階の棚卸し結果と選択肢を `docs/sudoers-stage2-plan.md` に整理。
- 要点: **ゲート運用は sudo 非依存**（helper行のみで成立）。
  一方、自動更新unit（system-all-update）は `sudo snap refresh` 等を必要とし、
  NOPASSWD を外すと無人実行が失敗する。apt/dpkgを許すと実質root相当が残るため、
  「自動更新を残すか」が事実上の判断点。
