# 顔認証・パスキーsudo 調査結果（2026-11-10 02:10）

## 結論

### A. 顔認証が「起動していない」ように見える原因

- **IRカメラは正常**。`/dev/video2`は`GREY`形式（IR）で、ffmpegでフレーム取得に成功。
- しかし取得した映像は**部屋（キッチン・椅子）**で、**どのフレームにも顔が写っていない**（dlib検出0件）。
- howdyのモデル（`/usr/share/dlib/<user>.dat`）とdlibモデルは存在。設定も `device_path=/dev/video2`。
- **赤い光が見えないのは異常ではない**：IR LED（850nm前後）は人間にはほぼ見えない。
  映像が明るく写ることからIR照明自体は動作している。
- したがって「顔認証が起動していない」のではなく、**カメラが顔を向いていないため毎回タイムアウト**している。
- 対策: カメラを顔に向ける。`sudo howdy test` でプレビューを見ながら位置調整。

### B. パスキーsudoが必ず exit 1 になる原因（確定）

- `pam_exec.so` のmanページ:
  > Per default pam_exec.so will execute the external command with the **real user ID** of the calling process.
  > Specifying `seteuid` means the command is run with the **effective user ID**.
- sudoはsetuid rootだが**実UIDは<user>**のままなので、pam_execはスクリプトを**<user>権限**で実行。
- スクリプト冒頭の `if os.geteuid() != 0: exit(1)` に引っかかり、即終了していた。
- 対策: PAM行を `pam_exec.so **seteuid** /usr/local/sbin/pocketid-sudo` にする。

## 修正後の望ましいPAM順序

```text
auth [success=ok default=ignore] pam_exec.so /usr/local/bin/howdy-notify.sh
auth sufficient /usr/lib/security/howdy/pam_howdy.so        # 自宅は顔で即
auth sufficient pam_exec.so seteuid /usr/local/sbin/pocketid-sudo  # 出先/顔失敗時はパスキー
@include common-auth                                        # 最後にパスワード
```

- 自宅: 顔認証（20秒以内）
- 出先/顔が写らない: 20秒後にPocket IDのURLとコードを表示 → スマホのパスキーで承認
- 非常時: パスワード

## 朝の適用手順（どちらか）

### 方法1: 用意済みスクリプト（推奨）

```bash
cd ~/document/deepseek-harness/default-workspace/passkey-gateway
bash scripts/apply-passkey-sudo-fix.sh            # 乾燥確認
sudo bash scripts/apply-passkey-sudo-fix.sh --apply
```

### 方法2: 手動

```bash
sudo sed -i 's/^timeout = 120/timeout = 20/' /etc/howdy/config.ini
sudo python3 - <<'PY'
p="/etc/pam.d/sudo"; lines=[l for l in open(p).read().splitlines() if "pocketid-sudo" not in l]
ins="auth sufficient pam_exec.so seteuid /usr/local/sbin/pocketid-sudo"
for i,l in enumerate(lines):
    if "pam_howdy.so" in l: lines[i+1:i+1]=[ins]; break
open(p,"w").write("\n".join(lines)+"\n")
PY
```

## 適用後の確認

```bash
# 自宅: 顔認証（20秒）→ 失敗時パスキーURL
sudo -k; sudo true
# パスキー単体テスト（URL/コードが表示される）
sudo /usr/local/sbin/pocketid-sudo
```

- スクリプトはURL/コードを `/run/pocketid-sudo/latest`（0644）にも書き出すため、
  エージェントが読んでチャットで伝えることも可能。
- ログ: `/var/log/pocketid-sudo.log`（640 root:adm に変更予定）と syslog。

## 補足

- Pocket IDの公開クライアント（device code grant）は作成済み: `622a7c09-…`。
  device authorizeはHTTP 200で`verification_uri`/`user_code`を返すことを確認済み。
- 現在のPAMはまだ旧設定（パスキーが先・seteuidなし）なので、sudoは
  「パスキー即失敗→顔認証（顔なしでタイムアウト）→パスワード」となっている。
- 朝の適用で解消する。
