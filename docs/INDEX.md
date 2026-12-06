# ドキュメント索引（2026-12-02 更新）

## 総括・現状

- [STATUS.md](STATUS.md) — **現在の状況ダッシュボード（自動生成）**
- [DECISIONS.md](DECISIONS.md) — **意思決定記録（背景・状態の集約）**
- [MAINTENANCE.md](MAINTENANCE.md) — 日次/週次/月次/四半期の保守チェックリスト
- [passkey-sudo-design.md](passkey-sudo-design.md) — **sudoにパスキー（Pocket ID device flow）設計**
- [face-auth-passkey-investigation-2026-11-10.md](face-auth-passkey-investigation-2026-11-10.md) — 顔認証/パスキー調査結果
- [api-key-rotation.md](api-key-rotation.md) — **APIキーのローテーション手順（DeepAI）**
- [backup-secret-hygiene.md](backup-secret-hygiene.md) — バックアップへの秘密混入対策
- `scripts/agent-sudo.sh` — エージェント用sudo（URLをチャット転記して承認）
- [FINAL-SUMMARY.md](FINAL-SUMMARY.md) — 環境全体の完成版サマリ
- [pending-root-actions.md](pending-root-actions.md) — **root作業・承認待ちの実行手順**
- [operations-schedule.md](operations-schedule.md) — 定期実行・常駐サービスの一覧/所見
- [system-health-anomalies-2026-11-09.md](system-health-anomalies-2026-11-09.md) — 健康異常（HDD/Warp更新）
- [verification-report-2026-11-09.md](verification-report-2026-11-09.md) — 総合検証レポート
- [current-state-2026-11-08.md](current-state-2026-11-08.md) — 作業ログ・現状（§1〜§73）
- [コンテナツール導入記録](container-tools-setup-2026-11-21.md) — 2026-11-21

## セキュリティ

- [security-posture.md](security-posture.md) — セキュリティ態勢（パスキー・権限・セッション）
- [security-exposure-audit-2026-11-09.md](security-exposure-audit-2026-11-09.md) — ネットワーク露出監査
- [dependency-vulnerability-check-2026-11-09.md](dependency-vulnerability-check-2026-11-09.md) — 依存の更新・脆弱性チェック
- [sudoers-stage2-applied.md](sudoers-stage2-applied.md) — sudo縮小（A案）適用
- [docker-group-separation.md](docker-group-separation.md) — dockerグループ分離
- [mobile-access.md](mobile-access.md) — スマホからのアクセス（DSH 2層目認証）

## バックアップ・復旧

- [backup-restore.md](backup-restore.md) — オフサイトバックアップと復元
- [timeshift-decision.md](timeshift-decision.md) — Timeshift導入と外付けSSD
- [scripts-and-backup-disk.md](scripts-and-backup-disk.md) — スクリプト正本一覧とディスク識別子（旧 .bak の移動先）
- [oci-decommission-runbook.md](oci-decommission-runbook.md) — OCI削除手順
- [updateunit-fix] — 起動時更新のロック競合対策（`systemd/` を参照）

## 監視・自動化

- [502 インシデント](incident-502-agentrouter-2026-11-22.md) — agentrouter 停止
- [502 インシデント（Caddy 再作成）](incident-502-caddy-recreate-2026-12-02.md) — 無停止 reload と上流再試行
- [リダイレクトループ/PWA 403](incident-redirect-loop-2026-12-03.md) — DSH 303・SameSite・Sec-Fetch-Site
- [Cloudflare API トークン](cloudflare-api.md) — Tunnel ingress/DNS を CLI から操作
- [Pocket ID API](pocket-id-api.md) — 管理 API キーと CLI 操作
- [Pocket ID セキュリティレビュー](pocket-id-security-review-2026-12-03.md) — 設定・クライアント・監査
- [Home Assistant HTTP 設定](homeassistant-http-proxy.md) — 2026.12 の .storage/http と 400 の原因
- [Home Assistant API（muse）](homeassistant-api.md) — 長期トークンの保管と使い方
- [外出先からの SSH](ssh-access.md) — Cloudflare Access のサービス トークン + Termux
- [秘密情報の暗号化バックアップ](backup-secrets.md) — ENCRYPTION_KEY 等を GPG 公開鍵で同梱
- [設定監査の原則](config-audit.md) — 横断監査 `config-audit.sh` と取得経路/ギャップ
- [health.log](health.log) / [backup-verify.log](backup-verify.log) / [watchdog.log](watchdog.log) /
  [backup-offsite.log](backup-offsite.log)
- `../scripts/health-report.sh` — 21項目点検（毎日08:00）
- `../scripts/verify-backup.sh` — バックアップ深部検証（毎週月曜05:00）
- `../scripts/github-inventory.sh` — リポジトリ棚卸し（毎週月曜09:00）
- `../scripts/gitignore-audit.sh` / `../scripts/github-repo-review.py` — 監査

## GitHub

- [github-inventory-latest.md](github-inventory-latest.md) — リポジトリ棚卸し最新
- [github-personal-repo-review-2026-11-09.md](github-personal-repo-review-2026-11-09.md) — 個人リポレビュー
- [gitignore-audit-2026-11-09.md](gitignore-audit-2026-11-09.md) — gitignore監査
- [legacy-urls.md](legacy-urls.md) — 旧 `/agent` 互換
- [github-mcp.md](github-mcp.md) — GitHub MCP接続

## jarvis・連携設計

- [jarvis-oci-decommission-assessment.md](jarvis-oci-decommission-assessment.md) — OCI削除可否
- [jarvis-generalization-proposal.md](jarvis-generalization-proposal.md) — ランタイム非依存化
- [jarvis-muse-dsh-roles.md](jarvis-muse-dsh-roles.md) — 役割分担
- [remote-access-and-muse-plan.md](remote-access-and-muse-plan.md) — リモートアクセス/Muse
- [tailscale-exit-study.md](tailscale-exit-study.md) — Tailscale脱却調査

## 調査レポート

- [tooling-research-2026-11-09.md](tooling-research-2026-11-09.md) — DSH/Muse/opencode/VSCode/Zed
- [community-research-2026-11-09.md](community-research-2026-11-09.md) — コミュニティ情報
- [deep-modules-prompt-analysis.md](deep-modules-prompt-analysis.md) — 「deepen modules…」分析
- [agent-skills-research-2026-11-20.md](agent-skills-research-2026-11-20.md) — Agent Skills / SKILL.md
  の仕様・採用動向・著名リポジトリ・セキュリティ調査
- [skill-description-audit-2026-11-20.md](skill-description-audit-2026-11-20.md) — 67 スキルの仕様準拠と起動トリガーの静的監査
- [Edge PWA の分割画面調査](android-edge-pwa-split-screen-2026-11-21.md)
- [WebAPK と拡張対応ブラウザ調査](webapk-extension-browser-research-2026-11-21.md)
- [スマホのバッテリー消費調査](battery-drain-dsh-mobile-investigation-2026-11-21.md)
- [JEV（Jev）と Lean のシステム開発活用調査](jev-lean-systems-development-research-2026-11-26.md) — 2026-11-26
- [opencodeGO で jev-1.14 を使う方法の調査](opencodego-jev-setup-research-2026-11-26.md) — 2026-11-26

## AGENTS.md / Skills

- [agents-skills-review-2026-11-09.md](agents-skills-review-2026-11-09.md) — レビュー本体
- [agents-skills-review-proposals/README.md](agents-skills-review-proposals/README.md) — 修正パッチ一式（適用状況）

## 計画・履歴（初期設計・参考）

- [cutover.md](cutover.md)
- [entry-plan.md](entry-plan.md)
- [open-questions.md](open-questions.md)
- [passkey-enrollment.md](passkey-enrollment.md)
- [pause-resume.md](pause-resume.md)
- [registration-handoff.md](registration-handoff.md)
- [rollback.md](rollback.md)
- [s1-layout.md](s1-layout.md)
- [sudoers-proposal.md](sudoers-proposal.md)
- [sudoers-stage1.md](sudoers-stage1.md)
- [sudoers-stage2-plan.md](sudoers-stage2-plan.md)

## 追加ドキュメント（2026-12-02 自動検出）

- [Passkey gate: DSH launch token persistence, /gate-done endpoint, and cookie SameSite
  asymmetry](2026-11-29-passkey-gate-token-cookie-adr.md)
  — R2-H で確定した Caddy/compose 変更の背景と設計決定（トークン永続化、/gate-done 正式化、Cookie SameSite 非対称）
- [agent-config-consolidation-2026-11-12](agent-config-consolidation-2026-11-12.md)
- [著名なエージェント用スキル調査（2026-11-20）](agent-skills-research-2026-11-20.yomiyasu.md)
  — Agent Skills / SKILL.md の仕様・採用動向・著名リポジトリ・設計原則・配布運用・セキュリティを出典付きで整理した調査レポート
- [再起動後ブート健全性 調査レポート](boot-readiness-report-20261122.md)
  — Windows パーティション削除後の Kubuntu が再起動後も起動可能かを swarm-research（制限プロファイル）で確認した結果
- [クラウドモデルを使った RAG の調査レポート](cloud-rag-research-2026-11-26.md)
  — 埋め込み・生成・再ランク API の仕様、コスト、プライバシー、レイテンシ、ポータビリティ、日本語性能を公式一次情報から調査
- [ディスク逼迫の解消（2026-11-30）](disk-relief-2026-11-30.md) — root 使用率 93% の原因を特定し、再生成可能な Rust ビルドキャッシュを解放して 77% まで下げた記録
- [smartd の未読セクター警告の切り分け（2026-12-01）](disk-smart-warning-2026-12-01.md)
  — ヘルスレポートが /dev/sda と誤記していた警告を調査し、実際は /dev/sdb の 8 セクターであることと利用状況を確定した記録
- [ドキュメントのエルゴノミクス: 規格とガイドの使い分け](documentation-ergonomics-2026-11-26.md)
  — JIS Z 8530 / ISO 9241 / ISO 24495 / WCAG / JIS X 8341-3 / Diátaxis / Google・Microsoft スタイルガイド / ノーマン / ゲシュタルト /
  デジタル庁を整理し、rag_poc への適用判断を提示
- [ドキュメント系・デザイン系リファレンス追加調査](documentation-references-extra-2026-11-26.md)
  — 前回の documentation-ergonomics-2026-11-26.md で扱った規格・ガイド以外の一次情報（日本語作法 / plain language / 情報設計 / デザインシステム / 認知UX /
  API・DevEx / 日本語組版 / workspace 内資産）を調査
- [DSH Web の Android エミュレータ検証環境](dsh-android-emulator-2026-11-30.md)
  — 実機を使わずに DSH Web GUI を操作確認するための AVD 起動手順、安定化の設定、モバイル描画の計測方法
- [dsh-auto-preset プラグインが schemastery 未解決で活性化しなかった問題](dsh-auto-preset-schemastery-fix-2026-11-28.md)
  — link バンドルの依存解決漏れにより auto-preset が import 失敗した障害の調査と修正
- [DSH クライアント gpui 化 技術調査レポート（2026-11-16）](dsh-client-gpui-migration-2026-11-16.md)
  — DSH Web GUI クライアント（apps/web + dsh-client-ui-* 62パッケージ）を Zed の GPUI へ全面移行する可否・費用・代替案の調査結果
- [DSH 環境・設定の構築／配布／他ハーネス移行の容易化調査](dsh-environment-portability-research-2026-11-28.md)
  — swarm-research（完全無制限プロファイル）R1〜R6 の出典付き調査レポート
- [DSH ホーム統合の準備（agentrouter → ~/.dsh）](dsh-home-consolidation-prep-2026-11-25.md)
  — 8445 の agentrouter プロファイル廃止と DSH_HOME 統合の現状調査と移行計画。
- [隔離 DSH 実験環境（dsh-lab）](dsh-lab-environment-2026-11-30.md) — production に影響せず永続化層やプロトコルの実験を行うための専用 DSH インスタンスの作り方と使い方
- [DSH ローディング UX: ローカル改修規模と公式追随容易性の調査](dsh-loading-ux-local-fix-scope-2026-11-24.md)
  — 履歴・モデル・再接続・一覧タイトルのローディングをローカル修正で改善する場合の改修規模と、公式アップデートへの追随容易性を比較した調査記録
- [DSH :8445 のネイティブパスキー化（トークン手動入力の廃止）](dsh-native-passkey-2026-11-29.md)
  — パスキー認証後に Caddy が DSH 起動トークンを自動付与し、トークン付き URL を開かずに入れるようにした記録
- [dsh-opencode-gap-2026-11-11](dsh-opencode-gap-2026-11-11.md)
- [DSH プラグインマーケット／インデックスの調査](dsh-plugin-markets-research-2026-11-26.md)
  — DSH Discover に追加できるコミュニティ・プラグインインデックスの著名案件を調べた出典付きレポート
- [dsh-resilient-retry の AGENTrouter→統合 web プロファイルへの引っ越し](dsh-resilient-retry-carryover-2026-11-27.md)
  — AGENTrouter プロファイルから統合 web プロファイルへ dsh-resilient-retry を移行し、リトライ回数設定を realign した作業記録
- [dsh-session-controller-restore-2026-11-20](dsh-session-controller-restore-2026-11-20.md)
- [dsh-session-create-failed-2026-11-11](dsh-session-create-failed-2026-11-11.md)
- [スマホ側の差分 cursor 永続化 — 設計調査レポート](dsh-session-cursor-persistence-design-research-2026-11-29.md)
  — stale cursor の安全な扱いと端末永続化の設計選択肢を、ローカル実装・公式仕様・先行事例から調査した記録
- [差分 session list protocol の本番導入完了と storageDomain inject 修正](dsh-session-delta-deploy-2026-11-29.md)
  — fork の差分 protocol を α.3 系全体として導入し、typert/zod と sessionController を健全化した記録
- [差分 list protocol ローカル実装と計測結果](dsh-session-diff-protocol-implementation-2026-11-28.md)
  — 上流 checkout に差分 list を実装し、受け入れ基準を spec で計測した記録（上流送信なし）
- [DSH セッション一覧・履歴の差分取得 protocol 変更計画](dsh-session-diff-protocol-plan-2026-11-28.md)
  — 再取得を実削減する上流 protocol 変更の設計。cursor の契約、Host/Client の変更点、互換性、テスト、PR 分割を定める
- [DSH セッション切替コストの削減設計（2026-12-02）](dsh-session-switch-cost-2026-12-02.md)
  — セッション切替 415〜595ms の内訳を4区間で計測し、削減手段を優先順位付きで整理する
- [セッション切替の体感遅延の実測（2026-12-01）](dsh-session-switch-feel-2026-12-01.md)
  — デプロイ済み DSH GUI で切替にかかる時間を測り、ホスト側の読み取りではなく固定費であることを示した記録
- [セッション切替に残る約1秒のラグの支配要因](dsh-session-switch-latency-2026-11-30.md)
  — 一覧タップから会話表示までの経路・Host の復号コスト・データ量・既存計測を並列調査し、残る遅延の正体を特定した記録
- [セッション切替が遅い原因の特定（2026-12-01）](dsh-session-switch-root-cause-2026-12-01.md)
  — 切替時にチャット全体が設計どおり再マウントされ、memo とキャッシュが無効化されることをソースで特定した記録
- [DSH sessionQuery バージョン不整合によるセッション作成失敗 (2026-11-28)](dsh-sessionquery-version-mismatch-2026-11-28.md)
  — 旧プラグインが session-query-sqlite 0.2.1-alpha.2 を引き込み、sessionController が待機状態になった障害の記録
- [HARNESS「Failed to load plugins」: 古い shell 世代（バンドル rev）による必須エントリ未活性](dsh-stale-shell-boot-failure-2026-11-30.md)
  — 2026-11-30 のグローバル α.3 再導入後にクライアントが旧 rev の shell を保持し、combo URL が 404 となって client-connection 依存の必須 6 エントリが
  pending した事象の原因・再現・復旧
- [DSH 起動トークンの配布を 10 秒周期に短縮し、抽出を堅牢化した記録](dsh-token-freshness-2026-11-30.md)
  — パスキーゲート通過後も稀に出る「Connect to this Host」画面の原因と、トークン配布の鮮度・検証・原子的更新の修正
- [DSH 起動トークンがパスキー認証後に失われる問題の修正](dsh-token-rd-fix-2026-11-25.md)
  — 8445 の未認証リダイレクトが rd から ?token= を落とし、DSH が 401 を返していた障害の調査と修正
- [DSH トークン自動付与のリダイレクトループと PWA の 403](dsh-token-redirect-loop-2026-11-29.md)
  — :8445 のリダイレクトループと PWA 起動時の 403 の原因・修正・検証
- [dsh-tui-setup-2026-11-10](dsh-tui-setup-2026-11-10.md)
- [DSH Web の typert 定義欠落: dsh-web の zod 未宣言と hoist 漏れ](dsh-typert-zod-missing-2026-11-29.md)
  — 0.2.3-alpha.3 への全体更新で zod が解決できなくなり、typert contributor の登録が失敗して session/modelCatalog と session/follow の strict
  definition が撤回された事象
- [DSH Web の全プラグイン未活性化: グローバル依存ツリーのバージョン混在と復旧](dsh-version-drift-restore-2026-11-29.md)
  — 0.2.3-alpha.3 の api-gateway / session-controller が alpha.2 ツリーへ混入し、client-modules と typert-gateway
  が壊れた事象の原因・切り分け・復旧手順
- [DSH ホーム統合で workspace.json がマージされずセッションが「グループ無し」になった問題](dsh-workspace-json-merge-2026-11-25.md)
  — agentrouter → ~/.dsh 移行時に storages/workspace.json の sessionIds が統合されず、UI に履歴が表示されなかった障害の修正
- [ルートファイルシステム選定調査（ext4 継続 vs 他 FS）](fs-selection-ext4-report-20261123.md)
  — Kubuntu ルートを ext4 から btrfs/XFS/F2FS/ZFS へ変更すべきかを swarm-research 制限プロファイルで調査した結果
- [Windows 11 Home での筆まめ・筆ぐるめ代替無料アプリ調査](fudegurume-fudemame-free-alternatives-research-2026-11-22.md)
  — 2027年用年賀状をWindows 11 Homeで作るための無料アプリとWebサービスを出典付きで比較した調査報告
- [github-personal-repo-review-2026-11-15](github-personal-repo-review-2026-11-15.md)
- [残るヘルス警告の切り分け（2026-11-30）](health-warnings-triage-2026-11-30.md)
  — failed system units / boot update / security scan の3警告が1件の古い失敗とスキャナの粗いパターン一致であることを記録
- [個人リポジトリのライセンスを AGPL-3.0-or-later に統一](license-unification-2026-11-18.md)
  — MIT / Apache-2.0 だった 5 リポを AGPL-3.0-or-later へ変更し、上流通知を保持した記録
- [mobile-maxxing-adoption-2026-11-12](mobile-maxxing-adoption-2026-11-12.md)
- [スマホ空きストレージ約300GBの有効活用 調査レポート](mobile-storage-utilization-research-2026-11-22.md)
  — 空き容量をキャッシュで埋める発想を一次情報とローカル実証から検証し、実効性のある代替手段を整理した調査結果
- [自宅 Kubuntu のインターネット接続不安定 調査レポート](network-investigation-2026-11-21.md) — DSH 負荷とスマホ接続の関係を追記・訂正した調査結果と次の一手
- [OKF v0.3 移行に向けた更新提案書](okf-v03-upgrade-proposal-2026-11-25.md) — R1-spec の 10 件の指摘を反映した OKF v0.3 移行の更新提案。
- [opencode-agent-teams-2026-11-14](opencode-agent-teams-2026-11-14.md)
- [OpenCode Mobile（Android）を現環境の opencode に接続する方法](opencode-android-connectivity-research-2026-11-22.md)
  — Anomaly 製 Android アプリから Kubuntu 上の opencode v2.2.6 を使う経路（Browse / OpenTunnel / Hex）の調査結果。
- [opencode-gate-2026-11-16](opencode-gate-2026-11-16.md)
- [opencodeGO モデルの組み合わせ方（2026-11-26 時点）](opencodego-model-combinations-2026-11-26.md)
  — opencode-go で利用できる 6 モデルの特性と、親エージェントとサブエージェントのモデル組み合わせ方を一次情報から整理
- [opencodeGO のクオータ消費計算・モデル別クオータ・キャンペーン調査](opencodego-quota-campaign-2026-11-26.md)
  — OpenCode Go の枠消費の仕組み、モデルごとの月次枠、現在の期間限定キャンペーンとこの環境の使用状況を一次情報から整理
- [パスキーとキャッシュの並列監査（2026-12-01）](passkey-cache-audit-2026-12-01.md) — エージェントチーム4観点で監査し、修正した2件と未完了1件、確認した安全性の要点をまとめた記録
- [パスキーゲートの残監査（2026-12-01）](passkey-gate-audit-2026-12-01.md)
  — Caddy ログのトークン露出、rd のオープンリダイレクト、Cookie の SameSite、sudo helper の可読性を確認した結果
- [RAG方式の用語整理と選定指針](rag-methods-selection-2026-11-26.md)
  — OKF・ベクトル検索・SQLite/Turso/libSQL・セマンティックランク・ハイブリッド検索の正体と、この環境での選び方
- [DSH セッションキャッシュの実効性検証（2026-11-22）](session-cache-verification-2026-11-22.md)
  — 11/20 に適用したキャッシュパッチが無効だった原因と、体感改善が出なかった構造的理由の検証記録
- [DSH セッション履歴のブラウザローカルキャッシュ導入](session-local-cache-adr-2026-11-20.md)
  — セッションを開くたびの履歴再読込を軽量化するため、既知セッションをブラウザ側に保持し未知分のみ取得する設計判断
- [セッション差分取得の実装方針（11/20 決定の置き換え）](session-local-cache-adr-2026-11-22.md)
  — キャッシュの first-paint ヒントでは不十分と判断し、SessionListRequest.cursor を実装して差分取得する方針
- [トークン自動付与が2日間届いていなかった件（2026-12-01）](token-bind-mount-stale-2026-12-01.md)
  — mv による原子的置換が Caddy の bind mount の inode を固定し、新しい起動トークンが反映されないまま古いトークンを配っていた障害の記録と修正
- [パスキー watchdog の誤検知による永久失敗ループ（2026-12-01）](watchdog-false-positive-2026-12-01.md)
  — DSH がトークン無しで 401 を返すようになったのに watchdog が 302 を期待し、2分ごとに失敗し続けていた問題の修正
- [Windows パーティション削除手順（改訂版 r2）](windows-removal-plan-r2-20261122.md)
  — 同一 NVMe SSD 上の Windows を削除し、Kubuntu の起動を維持する手順。3視点レビュー指摘を反映。
- [Windows パーティション削除手順（改訂版 r3）](windows-removal-plan-r3-20261122.md)
  — 同一 NVMe SSD 上の Windows を削除し、Kubuntu の起動を維持する手順。3視点レビュー2回目の指摘を反映。
- [zed-setup-2026-11-10](zed-setup-2026-11-10.md)
