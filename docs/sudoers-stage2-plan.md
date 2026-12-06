# sudo縮小 第2段階の棚卸しと選択肢（未適用）

## 棚卸し結果（読み取りのみ）

### ゲート運用（パスキー/認証/監視/バックアップ）

- 通常運用では **sudo 不要**。特権操作は次の2つだけ:
  - `dsh-root-helper`（バックアップのマウント/公開/検証）→ 第1段階で許可行を追加済み
  - `block-tailnet-opencode.service`（rootで動作するシステムunit。sudoではない）
- → **`NOPASSWD: ALL` を削除してもゲート機能は維持できる**（helper行が残るため）。

### 自動更新（systemd ユーザーunit）

- `system-all-update-resume.service`（`User=<user>`, oneshot, TTYなし）が
  `~/.local/bin/system-all-update` を実行。
- バイナリ内に **`sudo snap refresh`**、apt更新系の呼び出しがある。
  「sudo authentication is required once before parallel updates」と表示する実装のため、
  **パスワードレスでないと無人実行は失敗する**（過去ログでも一部タスク失敗）。

### 端末での手作業

- 履歴上は `sudo ufw / apt / systemctl / sed / tailscale / ip ...` を多数使用。
- これらは**パスワード入力に変わるだけ**で機能は継続（対話端末がある場合）。

### その他の特権経路

- `docker` グループ所属は Docker API 経由で実質 root 相当（sudo縮小では消えない）。
- polkit 経由の GUI 操作（Discover等）は別系統。

## 選択肢

### 案A: 更新系だけ許容して ALL を削除

```sudoers
<user> ALL=(root) NOPASSWD: /usr/local/sbin/dsh-root-helper *
<user> ALL=(root) NOPASSWD: /usr/bin/snap refresh, /usr/bin/apt-get, /usr/bin/apt, /usr/bin/dpkg
```

- 長所: 自動更新が動き続ける。
- 短所: **apt/dpkg の許可は実質 root 相当**（パッケージ導入で任意コード実行）。
  任意コマンド実行よりは狭いが、根本的な権限分離にはならない。

### 案B: 自動更新の特権部分をやめて ALL を削除

- `system-all-update-resume.service` を無効化、更新は手動（パスワード入力）or notify化。
- 長所: 真に root相当の自動経路を減らせる。
- 短所: 更新の自動化を失う。実装はコンパイル済みバイナリのため、
  単位の停止/無効化が現実的（スクリプト改変は不可）。

### 案C: 現状維持（ALL を残す）

- 長所: 何も壊れない。
- 短所: シェル取得＝root。監査 C1の根本は残る。

## 推奨

1. まず **案Aで運用継続性を確保**しつつ、自動更新の必要性を再評価。
2. 自動更新を必須としないなら **案B**（unit無効化＋ALL削除）が最も安全。
3. いずれの場合も **dockerグループ**の見直しを別途行う。

## 適用時の手順（承認後）

1. `visudo -c` とバックアップ（`/root/sudoers-99-*.bak-*` は取得済み）
2. 追加ルールを入れる → `sudo -l` で確認 → ゲート・バックアップ・更新を試験
3. `99-<user>-nopasswd` を削除 → `sudo -k` → 全機能再試験
4. 問題時は `99-<user>-nopasswd` を戻す
