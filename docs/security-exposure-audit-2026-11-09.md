# ネットワーク露出・運用余裕の監査（2026-11-09）

読み取り専用の再監査。変更は未実施。

## 1. 待受ポートの分類

### ループバックのみ（想定どおり）

DSH(:3080/:3081)、ゲート(:14180-14182/:18888-18890/:14443-14445)、
opencode(:49374/:49375)、jarvis(:8081-8084)、PostgreSQL(:5432)、Qdrant(:6333) など。

### tailnet（Tailscale Serve）

- `:443` / `:8443` / `:8445`（テイルネット限定・パスキー保護）
- `:42914` — **プロセス所有者が特定できない待受**（root権限で `ss -lntp` 要確認）

### LAN/全IF（UFWで制御）

UFWはアクティブで、許可は以下に限定：

- `22/tcp`（LAN + tailscale0）, `8123/tcp`（LAN + tailscale0）
- `41641/udp`（Tailscale）, `5353/udp`・`7000-7101/tcp`・`6000-6001,7011/udp`（LAN）
→ それ以外の全IF待受は**UFWの既定denyで遮断**されている想定。

## 2. 要確認事項

| 重要度 | 内容 | 現状 | 推奨 |
|---|---|---|---|
| 中 | **Home Assistant (:8123)** がLAN/tailnetに直接公開（パスキーゲート外） | HA自身の認証に依存 | HAの認証強化（2FA・強パスワード）。tailnet許可を外しゲート経由にする案も検討 |
| 中 | **`tailscale0:42914` の待受プロセス不明** | root権限で所有者確認が必要 | `sudo ss -lntp 'sport = :42914'` で特定。不要なら停止 |
| 中 | **VSCode (`code`) が `*:5746` で待受** | 全IFだがUFWで遮断想定 | 拡張機能の出所確認。UFW既定denyの再確認 |
| 低 | sshd (:22) | LAN+tailnet許可（鍵運用前提） | `PasswordAuthentication no` を確認（root） |
| 低 | KDE Connect / mDNS / UPnP のUDP | LAN許可済み | 家庭内用途として許容範囲。必要ならLAN限定を徹底 |

## 3. バックアップ保持の注意（重要）

- オフサイトの自動世代は**10世代固定**。本日は手動実行が多く、
  **10世代すべてが本日02:06〜02:34の範囲**になった（古い世代は押し出された）。
- 非autoの `offsite-20261108-160734` とルート退避アーカイブ
  （`sdb-offsite-archive-20261108` 52M / `vm_backup-archive-20261108` 2.0G）は残存。
- 推奨:
  1. 手動バックアップは控え、日次04:00に任せる（履歴の時間分散を保つ）。
  2. 必要なら保持数を10→14へ増やす（`root-helper.sh` の `KEEP` 変更＋root配置）。
  3. 重要局面では手動前に現行最新を別名コピーして保護する。

## 4. 現状の数値

- オフサイト: 10世代・2.8G、ディスク空き309G（29%使用）
- Timeshift: 94G（スナップショット1件）
- 健康点検: 全項目OK（backup verify含む）

## 5. 実体解明（2026-11-09 02:44 追記）

### 確定

- **UFW既定: `DEFAULT_INPUT_POLICY="DROP"`**（有効）。許可ポート以外はLANから到達不可。
- **SSHは堅牢**: `PasswordAuthentication no` / `PermitRootLogin no` / `KbdInteractiveAuthentication no`
  （`/etc/ssh/sshd_config.d/10-hardening.conf`）。鍵認証のみ。
- **Home Assistant**: `configuration.yaml` に `trusted_networks` なし → ログイン必須。
  ただし `ip_ban_enabled` / `login_attempts_threshold` 未設定。
  推奨（root編集）:

  ```yaml
  http:
    ip_ban_enabled: true
    login_attempts_threshold: 5
  ```

  併せてHAユーザーのMFA有効化を推奨。
- **VSCode `*:5746`**: `code --type=utility ... NodeService` の子プロセス。
  UFW既定DROPのためLANからは到達不可。拡張機能のデバッグ/インスペクタ用の可能性。
  不要なら該当VSCodeウィンドウ/拡張を特定して停止。
- **`tailscale0:42914`**: **Tailscale PeerAPI**（`tailscale status --json` の
  `Self.PeerAPIURL` が `http://100.117.19.54:42914` と一致）。**正規機能・対応不要**。

### 残るアクション（要root/ユーザー）

1. ~~`tailscale0:42914` の特定~~ → **PeerAPIと確定（対応不要）**
2. HAに `http.ip_ban_enabled` 等を追加＋MFA
3. VSCodeの5746が不要なら原因拡張の特定
4. （任意）バックアップ保持数 KEEP=14 への拡張

## 6. 指示バックアップの自動化（2026-11-09）

- `dsh-config/tools/export-instructions.sh` を追加（乾燥実行既定、`--apply/--commit/--push`）。
  実行結果: AGENTS 4件・Skills 10件すべて「同一」を確認。

## 7. 秘密情報露出の是正（2026-11-09 03:12）

### 発見

- `~/.config/opencode/opencode.jsonc` が `grobalOpencodeSettings` リポジトリで**追跡**され、
  **DeepAIのapiKey（平文）がGitHub（private）へpush済み**だった。
- 混入コミット: `90cfb8e`（2026-11-08）。ローカル作業ツリーとHEADにも存在していた。

### 実施した是正（非破壊）

- `git rm --cached opencode.jsonc`＋`.gitignore`へ追加（ローカルファイルは保持）。
- コミット・push: `0fc7629`。**HEADからは除去済み**（履歴には残存）。
- 一時コピー（秘密の重複）を削除。
- オフサイトバックアップは`opencode.jsonc`を除外済み（現在の世代は0件）。
  ただし**旧非auto世代 `offsite-20261108-160734` には混入の可能性** → 確認結果を下記へ。

### 残る対応（要ユーザー/承認）

1. **DeepAI APIキーのローテーション**（最優先）。プロバイダ画面で該当キーを無効化・再発行。
2. **履歴のpurge（任意・破壊的）**: 承認後に実施。

   ```bash
   cd ~/.config/opencode
   git filter-repo --path opencode.jsonc --invert-paths --force
   git push --force-with-lease origin master
   ```

   ※force pushのため**明示承認が必要**。privateリポジトリだが履歴は残る。
3. 再発防止: apiKeyを`{env:DEEPAI_API_KEY}`へ移し、envは600ファイル/パスワードマネージャ管理。

## 8. 横断スキャンで見つかった残存秘密（2026-11-09 03:40）

### 発見

- **2つ目のPAT（`GITHUB_TOKEN`）**が過去のセッションログに残存:
  - `~/.xsession-errors`（6件, KDEの`dbus-update-activation-environment`出力）
  - `~/.kiro/sessions/cli/*.jsonl`（21件）
  - VSCodeのローカル履歴・makefile-toolsログ、**Klipperクリップボード履歴**
  - 設定ファイル（`~/.config/plasma-workspace/env/env_vars.sh`）は2026-10-21に削除済み
    （コメント「expired PAT」）。**現在の環境変数・systemd envには存在しない**。
- 旧バックアップアーカイブ（`sdb-offsite-archive-20261108`, `vm_backup-archive-20261108`）が
  **world-writable（777）**で、pocket-id.db等を含んでいた。
- `caKey.pem` が 664（グループ読み取り可）。

### 是正済み

- ログ・履歴・クリップボードの該当箇所を**REDACTEDへ置換**（対象: xsession-errors, kiro jsonl,
  VSCode History/workspaceStorage, Klipper data）。作成した一時バックアップ（トークン入り）は削除。
- 旧アーカイブを `700/600` へ、`caKey.pem`を`600`へ。
- `OpenCodeRust/.env` は600・git未追跡・ignore済みを確認（ローカル資格情報として許容）。

### 残る対応

- **DeepAIキーのローテーション**（既知）。
- 旧`GITHUB_TOKEN`が**まだ有効ならローテーション**（期限切れの可能性大。GitHub設定で確認）。

## 9. 自動スキャンとバックアップ同梱（2026-11-09 04:13）

- 週次セキュリティスキャン（`dsh-security-scan.timer`）を追加。PASSを確認。
- バックアップには`dsh.env`/`.env`/`.envc`が含まれる（復元に必要）。アーカイブは700、
  READMEに「秘密を含む」と明記済み。ディスクの物理保護が前提。
