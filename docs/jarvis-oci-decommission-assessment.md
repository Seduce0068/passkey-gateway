# jarvis: OCI削除可否の評価（2026-11-09）

## 重要な前提（実測）

**jarvis一式は既にこのPCで稼働しています。**

- systemd（システムunit）で自動起動・active:
  `jarvis-policy`(8081/50051), `jarvis-mcp-gw`(8082/50052), `jarvis-event`(8083/50053/8085),
  `jarvis-context`(8084/50054), `qdrant`(6333), `postgresql`(5432), `code-server`(8080),
  `opencode serve`(**49375**), `otelcol`
- すべて `Restart=on-failure`、enabled
- DSHのopencode(49374)とは**ポートを分離済み**（jarvisは49375）
- Tailscale上には `jarvis-host`（OCI）が**まだオンライン**

## ローカル側のギャップ（削除前に解消すべき）

| 項目 | 現状 | リスク |
|---|---|---|
| **バックアップ** | `jarvis-backup.service/.timer` が**未導入** | OCI削除後にデータ消失リスク |
| **データ量** | Qdrantローカルは**932K**と小さい | OCI側の実データ（記憶/コンテキスト）が未移行の可能性 |
| **監視** | ヘルスエンドポイントは手動確認のみ | 停止を検知できない |
| **24/7設定** | sleep.targetはstatic（停止可）、UPSなし | スリープ/電源断で停止 |
| **外部Ingress** | すべて127.0.0.1。webhook(8085)の外部公開は未確認 | 外部イベント受信がOCI依存の可能性 |
| **可観測性** | otelcolはdebug出力のみ。Grafana等の常駐なし | 監視バックエンドがOCIにある場合は移行必要 |

## 結論

**「消してよい」とは言えない。条件付きで賛成。**

- ローカルが本番として完全に移行済み（データ・バックアップ・監視・24/7）なら、OCI削除は合理的。
- ただし現時点では**データ移行とバックアップが未完了**の可能性が高く、**先に消すと復旧困難**。
- OCI Always Freeは**無料**なので、急ぐ経済的メリットはない。
- **A1 Free枠は再取得が困難**な場合があり、削除は実質不可逆。

## 削除前チェックリスト（必須）

1. **データ移行の確認**: OCIのPostgreSQL dump / Qdrantスナップショット / OpenCodeセッション /
   1Passwordの対象シークレットがローカルに揃っているか
2. **バックアップ導入**: リポジトリの `jarvis-backup` unit/timer をローカルへ導入し、
   外付けSSD（Timeshiftディスク）または既存オフサイトへ保存。**復元テスト**まで実施
3. **監視**: 4サイドカーのhealthをDSHの健康点検に統合 or systemd watchdogを追加
4. **24/7化**: スリープ無効化、BIOSのAC復帰時自動起動、UPS導入可否、回線断時の挙動
5. **外部Ingressの洗い出し**: 8085 webhookを外部から受ける必要があるか。
   必要ならFunnel/ngrok等で代替（DSHと同様の課題）
6. **OCIのdestroy手順**: OpenTofu stateを保持し `tofu destroy`、Tailscaleノード削除、
   最終バックアップ取得、ドキュメント更新
7. **待機期間**: ローカルを本番として**2〜4週間**観測し、イベント取りこぼし・再起動耐性を確認

## 推奨ステップ

- **Phase A（今週）**: ローカルを正とし、バックアップ＋監視＋24/7設定を整備。OCIは**保留**（無料）。
- **Phase B（2〜4週間）**: ローカル安定性を観測。OCIはフォールバックとして維持。
- **Phase C**: 問題なければ `tofu destroy` でOCI削除。A1再取得リスクを記録に残す。
- **ハイブリッド案**: OCIを「公開Ingress＋バックアップ」専用に残す（0円）。
  PC停止時もイベント受信を維持できるが、管理コストは残る。

## DSH × jarvis 連携の展望

- `jarvis-mcp-gw`（MCPツール許可・ポリシー検査）が**自然な接続点**。
  DSHのMCPクライアントからローカル接続し、jarvisの記憶/イベント/HAツールを
  **jarvis-policyの承認・監査付き**で利用できる。
- Muse連携も同じ `jarvis-mcp-gw` を公開すれば、認証・許可・監査を一元化できる。
- これにより「DSH＝対話・開発」「jarvis＝記憶・イベント・ポリシー」の役割分担が明確になる。

## 追記（2026-11-09 04:30）: 実行前提の検証結果

- `tofu` は `/snap/bin/tofu`（v1.13.9）で利用可能。`decommission-oci.sh` はsnap版を検出するよう修正済み。
- しかし **`terraform.tfvars` とローカル `terraform.tfstate` が無い**（`.terraform/terraform.tfstate`はbackend情報のみ）。
  → `tofu destroy` は実行不可。OCI側に未追跡リソースが残っている可能性。
- **OCI CLIは401 NotAuthenticated**（`~/.oci/config` のAPIキーが失効/不一致）。まずOCIコンソールで
  APIキーを再発行し `oci setup config` で再設定が必要。
- 推奨: 再認証 → `oci compute instance list` で実リソース確認 → 未追跡なら**OCIコンソールから手動削除**
  （A1 Free枠の再取得不可に注意）。
