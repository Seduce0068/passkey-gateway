# バックアップの秘密情報対策（2026-11-10）

## 発見した問題

オフサイトバックアップに秘密情報が混入していた。

### repos.tar.gz

- `~/.config/opencode/dsh.env`（9個のAPIキー）
- `~/.config/opencode/deepai.key`
- `~/.config/opencode/.env` / `.envc`
- `~/.config/opencode/browser-session/`（**Cookie等のブラウザプロファイル**）

### config.tar.gz

- `~/.dsh/.credentials.yaml`
- `~/.dsh/certs/key.pem`（TLS秘密鍵）
- `pocket-id.env` / `pocket-id.env.presession-*`
- `oauth2-proxy.env`
- `pocket-id.db-*`（WAL/SHM/バックアップ）

## 対策（実施済み）

1. `backup-offsite.sh` に除外を追加:
   - `dsh.env` / `deepai.key` / `*.env*` / `*.key` / `*.pem` / `*.p12`
   - `browser-session` / `credentials` / `id_rsa`
   - `.dsh/.credentials.yaml` / `.dsh/certs` / `pocket-id.db-*`
2. 既存の**全10世代**から該当ファイルを除去
   - repos: 各1444件、config: 各14件
3. **SHA256SUMSを再生成**し、全世代を再検証 → **全PASS**
4. `verify-backup.sh` に**秘密パターン検出**を追加（再発防止）
5. 秘密入りの`*.orig`退避ファイルを削除

## 残る対応（ユーザー）

- **GITHUB_MCP_TOKEN**: 2026-11-10時点で**有効（HTTP 200）**、旧バックアップに露出
  → GitHub Settings → Developer settings → Tokens で失効/再発行し、`dsh.env`更新
- `dsh.env`の他のAPIキー（使用しているもの）: 同様に露出していたため計画的にローテーション
  - OPENCODE_GO / DEEPAI（新キー済）/ OLLAMA_CLOUD / NVIDIA / ZAI / ORCAROUTER / AGENTROUTER / DEEPSEEK
- Timeshiftは`/home/<user>/**`除外のため対象外（確認済み）

## 確認コマンド

```bash
passkey-gateway/scripts/verify-backup.sh   # PASS + secret scan
```
