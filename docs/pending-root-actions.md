# 残タスク（2026-11-11 00:35 更新）

> 完了済み: 顔認証/パスキーsudo、承認パッチ11件、Warp鍵、journal整理、
> HDD/NVMe SMART、HA認証強化、jarvisデプロイ、起動時更新、drift OK、
> DeepAI/GitHubトークンのローテーション、バックアップ秘密除去。

## 🔴 残り1: 他のAPIキーのローテーション（ユーザーのみ）

- `~/.config/opencode/dsh.env` の以下は旧バックアップに露出していた（バックアップは除去済み）
  - OPENCODE_GO / OLLAMA_CLOUD / NVIDIA / ZAI / ORCAROUTER / AGENTROUTER / DEEPSEEK
- 使用しているものだけ、各プロバイダの管理画面で再発行→`dsh.env`更新（600）
- 手順: `docs/api-key-rotation.md` / `docs/backup-secret-hygiene.md`

## ✅ OCI: 完了（2026-11-11 01:15）

- `jarvis-host` を停止→削除（instance TERMINATED / boot volume TERMINATED / work request SUCCEEDED）
- 認証: `oci iam region list` 成功

## ✅ HDD SMART: 月次自動取得に移行（2026-11-11）

- `dsh-smart-check.timer`（毎月1日 06:30 + ランダム遅延）
- 最新: pending 8（増加なし）・Reallocated 0・health PASSED
- ログ: `/var/log/dsh-smart/`（直近12回）

## ✅ 完了（2026-11-11 00:50）

- DSH↔jarvis MCP接続: `mcp-jarvis`をagentrouterプロファイルへ追加・再起動・接続確認
  （TCP 127.0.0.1:8082 ESTABLISHED / jarvis側 `client initialized`）
- 旧トークン失効・新トークン反映（両DSHプロセス）
- バックアップ秘密除去・全世代PASS

## ✅ 方針決定済み

- バックアップKEEP: **14世代**
- QPM3自動更新: **停止**（月1回手動。18555/tcpはUFW DENY）
- 任意: Timeshiftの保持世代見直し
