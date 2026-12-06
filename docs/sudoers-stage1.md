# sudo縮小 第1段階（適用済み 2026-11-08 16:49）

- 追加: `/etc/sudoers.d/50-dsh-root-helper`（0440 root:root）
  `<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper *`
- 現行の `/etc/sudoers.d/99-<user>-nopasswd`（NOPASSWD: ALL）は**維持**（まだ削減していない）。
- バックアップ: `/root/sudoers-99-<user>-nopasswd.bak-*` と `/var/backups/...`
- 検証: `visudo -c` → parsed OK、`sudo -l` に helper行、mount/block/umount 実動作OK。

## 戻し方（この段階は加算のみ）

```bash
sudo rm /etc/sudoers.d/50-dsh-root-helper
sudo visudo -c
```

## 次の段階（未適用・要承認）

1. ユーザー領域の sudo 利用（`agy`, `system-all-update`, `howdy-alert.sh`, `kiro-cli`, `gh` 等）を棚卸し
2. 必要な固定コマンドのみ sudoers に追加
3. `99-<user>-nopasswd` を削除 → 全機能を再試験
