# 意思決定記録（2026-12-02 改訂）

各決定の背景・理由・状態を1ページに集約。詳細はリンク先のドキュメント。

## D1. パスキーゲート（Pocket ID + OAuth2 Proxy + Caddy）

- **決定**: DSH Web/Agent をパスキー認証の背後に置き、**Cloudflare Tunnel + app/id/code の 3 ホスト**で公開。
- **理由**: パスワードレス・フィッシング耐性・端末バイオメトリクス。
- **状態**: 運用中（7 日セッション = `--cookie-expire=168h`）。2026-12-02 改訂。詳細: `security-posture.md`。

## D2. sudo縮小 A案（自動更新を維持）

- **決定**: NOPASSWDは`dsh-root-helper`とapt/snapのみ。他はパスワードsudo。
- **理由**: エージェントのroot操作を固定コマンドに限定しつつ、日次更新は継続。
- **状態**: 適用済み。詳細: `sudoers-stage2-applied.md`。

## D3. dockerグループから<user>を除外

- **決定**: <user>をdockerグループから外し、ゲートはsystemd system unitとしてroot運用。
- **理由**: dockerグループは実質root相当。エージェント経由の昇格を防止。
- **状態**: 完了（再起動後もGID129プロセス0）。詳細: `docker-group-separation.md`。

## D4. バックアップ戦略

- **決定**: `/mnt/timeshift`(ext4)にTimeshift週次2世代＋オフサイト日次（**KEEP=14**、`*.env*` は**除外**）。
- **理由**: システム復元と設定/DB/リポジトリのオフサイト保全の二層。
- **状態**: 稼働中。深部検証（週次）＋復元ドリル実施済み。詳細: `backup-restore.md`。
- **注意**: `ENCRYPTION_KEY` 等の秘密は**含まない**ため別媒体で保管する。アーカイブ自体は 0600。

## D5. ドメイン購入はしない

- **決定**: 無料の `pp.ua` ドメイン（`serpent.pp.ua`）＋ Cloudflare Tunnel で運用する。
- **理由**: 費用ゼロで TLS 終端・WAF・レート制限が得られる。Tailscale は撤去。
- **状態**: 2026-12-02 完了。詳細: 設計レポート `2026-12-02-dsh-tailscale-exit-design.md`。

## D6. Tailscale 依存の解消（旧: 暫定許容）

- **決定**: Tailscale 依存を**解消済み**（tailscaled inactive/disabled、`ts.net` 参照 0 件）。
- **理由**: サブスク不要の Tunnel へ移行し、公開面を Cloudflare に集約。
- **状態**: 完了（2026-12-02）。戻し手順は設計レポート §8。

## D7. jarvisはランタイム非依存の基盤へ

- **決定**: policy/memory/event基盤とし、エージェント（DSH/opencode等）はACP、ツールはMCPで接続。
- **理由**: 特定エディタ/エージェントへの固定を避ける。
- **状態**: 実装進行（読み取り系はネイティブ化）。詳細: `jarvis-generalization-proposal.md` / ADR-0002。

## D8. OCI jarvis-hostは削除予定（未実行）

- **決定**: ローカルjarvisへ移行後、OCIは削除。A1 Free枠の再取得不可リスクを認識。
- **現状**: **未実行**。理由: (1) OCI CLI 401（APIキー失効/未登録）(2) tfvars/tfstateなし。
- **状態**: 保留（OCI APIキー401のため再認証待ち）。手順: `pending-root-actions.md`。

## D9. web.fetchは「承認必須」を既定に

- **決定**: ネイティブ実装はSSRF対策付き。**配備済みの`/etc/jarvis/mcp_allowlist.toml`にも
  web.fetchが既登録（承認false）**のため、デプロイ前に`/etc`側を`requires_approval = true`へ変更する。
- **理由**: 外部へのGETはデータ持ち出し経路になり得る。承認フロー実装まで拒否が安全。
- **状態**: **適用・デプロイ済み（2026-11-10）**。`web.fetch`は承認必須でtools/list非表示、drift OK。
  詳細: jarvis `adr/0003-native-web-fetch.md`。

## D10. 秘密露出の是正

- **決定**: `opencode.jsonc`の追跡解除・gitignore化・CIガード。ログ/履歴/クリップボードのredact。
- **残**: DeepAIキー、旧GITHUB_TOKENのローテーション（ユーザー操作）。
- **状態**: 是正済み・ローテーション待ち。詳細: `security-exposure-audit-2026-11-09.md`。

## D11. AGENTS.md/Skillsの単一ソース化

- **決定**: AGENTS.mdは`.config/opencode`を正本にsymlink、Skillsも単一ソース＋symlink。
- **理由**: MECE・二重管理防止。コミュニティでもAGENTS.mdが標準化。
- **状態**: 適用済み。詳細: `agents-skills-review-2026-11-09.md`。

## D12. 監視・CIの自動化

- **決定**: 健康点検（日次）＋STATUS、バックアップ検証（週次）、セキュリティ/selftest（週次）、
  advisory（月次）、GitHub CI（2リポジトリ）。
- **状態**: 稼働中。詳細: `MAINTENANCE.md` / `operations-schedule.md`。

## D13. Caddy 設定は無停止 reload で反映する

- **決定**: 入口・ゲート Caddy に admin unix socket（コンテナ内 tmpfs）を持たせ、
  設定変更は `scripts/gate-reload.sh` の `caddy reload` で反映する。`docker compose up -d` は
  イメージや環境変数の更新時のみ。上流には `lb_try_duration`（15s/20s）で再試行を入れる。
- **理由**: 再作成のたびに待受が数秒消え、cloudflared が接続拒否を 502 として返していた
  （2026-12-02 22:39、実測 8.7 秒）。
- **状態**: 適用済み。TCP の admin は公開しない。詳細: `incident-502-caddy-recreate-2026-12-02.md`。
