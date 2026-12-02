# 残作業の実行手順（2026-12-02 時点）

外部操作（sudo・ブラウザ・ダッシュボード・git リモート）が必要な 6 件を、
上から順に実行できる形でまとめた。各ブロックはそのままコピペできる。

## 1. sudo が要る 2 件（まとめて実行）

```bash
# 1-1. system journal の上限を 1G に（現在 3.9G）
sudo sed -i 's/^#SystemMaxUse=.*/SystemMaxUse=1G/' /etc/systemd/journald.conf
sudo systemctl restart systemd-journald
journalctl --disk-usage

# 1-2. 起動時更新の失敗（2026-11-22 から）を解消
sudo system-all-update
systemctl show system-all-update-boot.service -p ExecMainStatus --value
sudo systemctl reset-failed system-all-update-boot.service
```

期待結果: `journalctl --disk-usage` が 1G 前後、`ExecMainStatus=0`。

## 2. code 専用 OIDC クライアントの分離

手順書: `docs/code-client-separation.md`

```bash
# 2-1. Pocket ID（https://id.serpent.pp.ua）で管理 → OIDC クライアント → 新規作成
#      Name: DSH Code
#      Callback:        https://code.serpent.pp.ua/oauth2/callback
#      Logout callback: https://code.serpent.pp.ua/oauth2/sign_out
#      PKCE: 有効
# 2-2. 表示された ID / Secret で切替（秘密は標準出力に出ない）
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/apply-code-client.sh <CLIENT_ID> <CLIENT_SECRET>
# 2-3. 確認
curl -s -o /dev/null -w 'code=%{http_code}\n' https://code.serpent.pp.ua/
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/doctor.sh | tail -3
```

期待結果: `code=302`、`doctor: すべて正常`。切替後は code の再ログインが必要。

## 3. ブラウザ実機での確認 2 件

```bash
# 3-1. __Host- Cookie の再検証（導入 → ログイン確認 → 問題なければ維持）
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/doctor.sh | tail -3
# 適用（自動で再作成まで行う）
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/try-host-cookie.sh apply
# ブラウザで https://app.serpent.pp.ua/ と https://code.serpent.pp.ua/ にログインできるか確認
# 失敗したら即戻す（数秒で復旧）
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/try-host-cookie.sh revert
# 状態確認
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/try-host-cookie.sh status

# 3-2. OIDC discovery の loopback 化（トンネル断でもゲート起動可能にする）
# 手順: compose の oauth2-proxy に以下を追加
#   --skip-oidc-discovery=true
#   --redeem-url=https://${ID_HOST:?}/api/oidc/token
#   --insecure-oidc-skip-issuer-verification=true
#   かつ --oidc-jwks-url を http://127.0.0.1:14111/.well-known/jwks.json へ
# 確認: ブラウザでログインが通ること（id_token 検証が通るか）
#       失敗時は --skip-oidc-discovery=false に戻す
```

## 4. CI 基盤（git リモートがある場合のみ）

```bash
# 4-1. リモートを設定したうえで、静的検証だけを CI から呼ぶ
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/selftest.sh
# 期待結果: == RESULT: PASS ==
```

`selftest.sh` は絶対パスと生きたサービスに依存するため、CI では
Caddy validate と compose config の部分だけを使う（要リファクタ）。

## 実行後の確認

```bash
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/doctor.sh
```

`doctor: すべて正常` が出れば、残作業はすべて解消している。
