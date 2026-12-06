# OCI jarvis-host 削除手順（2026-11-09）

前提: ローカルjarvisは構築済み・未使用、OCI側も未使用。データ移行不要。
**注意: Always Free のA1枠は再取得が難しい場合がある（実質不可逆）。**

## 0. 事前確認（OCIコンソール）

1. **Object Storage** にバックアップ等が残っていないか
2. **Block Volume** に追加ボリュームがないか
3. インスタンス `jarvis-host` 以外の課金対象リソース（Reserved IP等）がないか
4. Tailscale管理コンソールで `jarvis-host` をメモ（削除対象）

## 1. ローカル環境の準備（このPC）

```bash
# OpenTofu と OCI CLI（未導入）
# 例: OpenTofu公式手順で tofu を導入、OCI CLIは pipx/公式手順で導入
tofu version
oci --version
oci setup config   # 既存の設定があれば不要
```

- `infra/opentofu/environments/prod` で `tofu init` 済みか確認
- 1Password/Bitwarden等のシークレットがローカルで参照可能か確認

## 2. 最終バックアップ（必ず実施）

```bash
cd ~/ドキュメント/作業用/jarvis/jarvis/infra/opentofu/environments/prod
tofu state pull > ~/jarvis-oci-state-20261109.json
tofu state list
# 必要なら: git status で未コミットがないことも確認
```

- インスタンス内にしかない設定・ログ・DBがある場合はこの時点で取得
  （未使用とのことなので通常は不要）

## 3. destroy

```bash
cd ~/ドキュメント/作業用/jarvis/jarvis/infra/opentofu/environments/prod
tofu plan -destroy -out destroy.tfplan
tofu apply destroy.tfplan
# または: tofu destroy
```

- 表示される削除対象（compute / VCN / block volume / object storage / monitoring）を確認してから承認
- 完了後 `tofu state list` が空であることを確認

## 4. Tailscaleノード削除

- Tailscale管理コンソール → Machines → `jarvis-host` → Remove
- ローカルで `tailscale status` に `jarvis-host` が出ないことを確認

## 5. ローカルjarvisを当面停止する場合（任意・要root）

```bash
sudo systemctl disable --now \
  jarvis-policy jarvis-mcp-gw jarvis-event jarvis-context \
  qdrant opencode code-server otelcol
# PostgreSQLは他の用途がなければ停止可（データは残る）
# sudo systemctl disable --now postgresql
```

再開は `sudo systemctl enable --now ...` で可能。

## 6. 事後確認

- OCIコンソール: インスタンス・VCN・ボリューム・バケットが消えている
- DSH/パスキー環境に影響がない（jarvisはローカルのみで独立）
- 記録更新: `docs/current-state-*.md` / jarvisリポジトリのADR

## ロールバック

- A1 Free枠が再取得できれば `tofu apply` で再構築可能（IaCはgit管理済み）
- ただし容量不足で作成できない可能性があるため、**削除前にstateと設定のバックアップを保持**
