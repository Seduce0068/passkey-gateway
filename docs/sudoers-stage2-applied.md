# sudo縮小 第2段階（A案）適用済み 2026-11-08 18:11

## 適用内容

- **追加**: `/etc/sudoers.d/51-system-update`
  `<user> ALL=(root) NOPASSWD: /usr/bin/snap, /usr/bin/apt, /usr/bin/apt-get`
- **無効化**: `99-<user>-nopasswd` → `99-<user>-nopasswd.disabled`（sudoersはドット入りファイルを無視。実体は残置）
- **維持**: `/etc/sudoers.d/50-dsh-root-helper`（固定操作のみ）

## 検証

- `sudo -n true` → 拒否（任意コマンド不可）
- `apt`/`snap` の `--version` → 許可
- `dsh-root-helper ufw-status` → 許可
- バックアップ・健康点検・ゲートは正常

## 影響

- 任意の `sudo` はパスワード入力が必要。
- エージェントは任意のroot操作不可（必要ならhelperへ固定操作を追加）。
- `docker` グループは実質root相当のため完全分離ではない。

## 戻し方

```bash
sudo mv /etc/sudoers.d/99-<user>-nopasswd.disabled /etc/sudoers.d/99-<user>-nopasswd
sudo visudo -c
```

## 保留中の1コマンド（rootが必要）

バックアップに 51-system-update を含めるため、helperの更新を配置してください:

```bash
sudo install -o root -g root -m 0700 \
  /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway/scripts/root-helper.sh \
  /usr/local/sbin/dsh-root-helper
```
