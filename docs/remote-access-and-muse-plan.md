# Tailscale脱却＋外出先/LAN/Muse連携 設計案（2026-11-09）

## 要件

1. スマホ（外出先・モバイル回線）からDSHに入れる
2. 自宅LAN内からも入れる
3. **AndroidでTailscaleを使わない**（AdGuard VPNとVPN枠が競合するため）
4. Meta Muse（エージェントアプリ）から連携

## 制約（実測）

- 自宅回線: docomo HOME 5G、公開IPv4は**CGNATの可能性大**（ポート開放不可）
- グローバルIPv6はあるが、HR02のファイアウォールで受信不可の可能性
- パスキーは**現在のホスト名（ts.net）に束縛**。ドメイン変更＝再登録必須
- DSHは「MCPサーバー」ではない（MCPクライアントとSDK/headlessを持つ）

---

## 推奨案: Cloudflare Tunnel + 独自ドメイン

### 構成

```text
[スマホ/外出先/自宅] --HTTPS(443)--> Cloudflare edge
                                        |
                                   cloudflared(自宅, 外向き接続のみ)
                                        |
                     Caddy:  dsh.example.com  -> 127.0.0.1:14445 (agentゲート)
                             id.example.com   -> 127.0.0.1:14443 (Pocket ID)
                                        |
                     passkeyゲート(oauth2-proxy) -> DSH :3081
```

- **端末側VPN不要**（AdGuard VPNをそのまま使える）
- CGNATでも動作（トンネルは自宅→Cloudflareの外向き）
- 自宅LANからも同じURLで入れる（Cloudflare経由。LAN直通最適化は後述）
- TLSはCloudflareが終端（現在のTailscale Serveと同じ役割）

### 必要なもの

- **独自ドメイン**（Cloudflare管理・年1,000〜1,500円程度）
- Cloudflareアカウント（無料プラン可）
- cloudflared（自宅に導入、ユーザーサービス化）

### 移行の影響

- **パスキー全再登録**（RP IDが新ドメインになるため）
  - Pocket IDのAPP_URL、OIDC issuer、oauth2-proxyのlogin-url、CaddyのHost検証、
    DSH Cookieのauthorityをすべて新ドメインへ
  - **移行手順の安全性が最重要**（旧tailnetを残したまま新環境を構築→動作確認→切替）
- スマホのブックマーク/PWA再登録

### LAN直通の最適化（任意）

- AdGuard HomeをLAN DNSとして使い、`dsh.example.com`を`192.168.128.111`へ書換
- 自宅Caddyに**DNS-01（Cloudflare API）で正規証明書**を取得させれば、LAN内は直通TLS
- ただし複雑化するため、まずは「全部Cloudflare経由」で開始するのが安全

---

## Muse連携

### Muse側の仕様（2026年10月時点の公開情報）

- **Custom ConnectorでRemote MCP（Streamable HTTP）に接続可能**
- 認証あり（**OAuth DCR**対応）→ Connector一覧に表示される
- 認証なし → 一覧には出ないがMuse内部クライアントからツール呼び出し可能
- Custom ConnectorはMeta審査なし。接続先・認証情報・スコープを提出

### 課題

DSHはMCPサーバーではないため、**Museから使うにはMCPサーバーを用意**する必要がある。

### 実装案

1. **DSH MCPラッパー（本命）**
   - `dsh --profile headless`（1ショット実行）またはSDK JSON-RPCをMCPツール化
   - 例: `ask_dsh(prompt)`, `summarize_repo(path)` など**読み取り中心**から開始
   - 認証: OAuth DCR（Connector登録）または認証なし＋Cloudflare Access Service Token
2. **代替（低コスト）**
   - MuseにはGitHub Remote MCPを直接接続（DSH連携なし）
   - DSHのWeb画面をMuseに「参照」させるだけ
3. **公開範囲**
   - MCP用は**専用サブドメイン**（例: `mcp.example.com`）に分離
   - 書き込み系ツールは初期は無効（Read only）→ 必要になったら段階的に許可

---

## 代替案

### 案B: VPS + WireGuard（サイト間）

- 自宅→VPSへWireGuard、VPSが公開HTTPS受付
- 端末は通常のHTTPS（VPN不要）
- 独自ドメイン必要。VPS月300〜500円。Cloudflare非依存にしたい場合

### 案C: Tailscale Funnel（暫定・最も簡単）

- Tailscaleは自宅側に残すが、**スマホはTailscaleアプリ不要**（Funnelは通常のHTTPS公開）
- Funnelの対応ポートは443/8443/10000。agentは:10000に割当可能
- **ホスト名が変わらないためパスキー再登録不要**
- ただし「Tailscale脱却」にはならない（サーバー側依存は残る）
- 目的が「AndroidのVPN枠競合の解消」だけなら最速

---

## 比較

| 案 | 外出先 | LAN | VPNアプリ不要 | ドメイン | 月額 | パスキー | 脱却度 |
|---|---|---|---|---|---|---|---|
| **A: Cloudflare Tunnel** | ○ | ○(CF経由) | ○ | 必要 | 約100円(ドメイン年額) | 再登録 | 完全 |
| B: VPS+WG | ○ | ○ | ○ | 必要 | 300〜500円 | 再登録 | 完全 |
| C: Tailscale Funnel | ○ | ○ | ○ | 不要 | 無料 | **そのまま** | 部分 |
| 現状(Tailscale) | ○ | ○ | **×** | 不要 | 無料 | そのまま | - |

## 推奨

- **本命: A（Cloudflare Tunnel）**。CGNATを回避でき、端末アプリ不要、LAN/外出先を同一URLでカバー。
- **Museはフェーズ2**: まずAで人が入れる状態を作り、次にMCPラッパーを実装してMuseへ接続。
- 移行リスク（パスキー再登録）を最小化するため、**旧tailnetを残したまま新環境を並行構築**する。

## 事前に必要な判断

1. 独自ドメインを取得してよいか（年1,000〜1,500円）
2. Cloudflare経由でよいか（通信がCloudflareを通る）
3. Museに許可する操作範囲（読み取りのみ／実行も許可）
4. パスキー再登録の移行時間帯（PC→スマホの順で実施）

---

## 追記: 「ドメインを購入しない」場合の設計（2026-11-09 決定反映）

ユーザー判断: **独自ドメインは購入しない** / Museには**DSHタスク実行も許可** / 実装は保留（設計のみ）。
これにより案A/Bは保留となり、**ドメイン不要**の選択肢に絞る。

## D. Tailscale Funnel（ドメイン不要・最有力の暫定策）

- 自宅側はTailscaleのままだが、**スマホはTailscaleアプリ不要**（通常のHTTPS公開）
  → AndroidのVPN枠をAdGuard VPNに譲れる（今回の主要モチベーションを解決）
- URLは `https://<host>.tailb706b0.ts.net` のまま → **パスキー再登録不要**
- Funnelの公開ポートは **443 / 8443 / 10000** の3つのみ
  - 443 → webゲート
  - 8443 → Pocket ID（ログイン）
  - 10000 → agentゲート（現在の:8445相当）
- Museからも**公開HTTPSのRemote MCP**として到達可能（Metaクラウドから見える）
- 欠点: Tailscale依存は残る（「完全脱却」ではない）。Funnelは要ACL有効化

## E. ngrok 静的ドメイン（ドメイン購入なしで“完全脱却”）

- ngrok無料プランでも**静的ドメイン1個**が使える（`https://xxxx.ngrok-free.app`）
- 自宅から外向き接続のみ（CGNAT可）、スマホはVPN不要
- 欠点:
  - 無料枠の**帯域/リクエスト上限**
  - ブラウザ向けの**インタースティシャル画面**（パスキー/リダイレクトの検証が必要）
  - **パスキー再登録が必須**（新ドメイン）
  - ngrokサービスへの依存（Tailscaleからは脱却）
- Muse接続先としても利用可能（MCPクライアントはヘッダーで回避可能）

## F. IPv6 + 無料DDNS（DuckDNS等）— 非推奨

- ドメイン不要・無料。CGNATのIPv4を回避してIPv6で受信
- ただしHR02のIPv6ファイアウォール開放が必要、プレフィックス変更リスク、
  そして**MetaクラウドがIPv6で到達できる保証がない**（Muse連携が成立しない可能性大）

## 比較（ドメインなし）

| 案 | 外出先 | LAN | VPNアプリ不要 | Tailscale脱却 | パスキー | Muse到達 | コスト |
|---|---|---|---|---|---|---|---|
| **D: Funnel** | ○ | ○ | ○ | **×**(残る) | そのまま | ○ | 無料 |
| **E: ngrok静的** | ○ | ○ | ○ | **○** | 再登録 | ○ | 無料枠 |
| F: IPv6+DDNS | △ | △ | ○ | ○ | 再登録 | **×の可能性大** | 無料 |
| A/B(ドメイン購入) | ○ | ○ | ○ | ○ | 再登録 | ○ | 要ドメイン |

## 推奨（ドメインなし）

1. **フェーズ1: Tailscale Funnel** で「スマホ＋AdGuard VPN共存」「Muse到達」を最短で実現
   - パスキー再登録なし・既存構成の流用が最大
2. **フェーズ2: ngrok静的ドメイン** で完全脱却を検討
   - 無料枠の制限とインタースティシャルの検証が必要
   - パスキー移行（新オリジン）はフェーズ1のFunnel環境と並行して準備
3. ドメイン購入に方針変更があれば、案A（Cloudflare Tunnel）が最良

## Muse（MCPラッパー）設計 — タスク実行を許可する場合の安全要件

DSHはMCPサーバーではないため、**MCPラッパーを自作**する。

### ツール案

- `ask_dsh(prompt, workspace?)` → `dsh --profile headless` を実行して結果を返す
- `dsh_status()` → 稼働状態（読み取り専用）
- 初期は**読み取り＋限定実行**、危険操作は別ツールに分離

### 認証（必須）

- 公開URLに**無認証でタスク実行を晒すのは不可**
- **Bearerトークン認証**をMCPラッパーに実装（MuseのカスタムコネクタがAPIキー/ヘッダーを送れるか要確認）
- トークンはローテーション・監査ログ・レート制限・許可ツール制限
- 可能なら**OAuth DCR**対応（Museのコネクタ一覧に正規登録される方式）

### 公開経路

- Funnelの場合: 同一ホストの `:10000` 上で `/mcp` のみトークン認証、他はパスキーゲート
- またはMCP専用の追加Funnelポートが使えないため、**パスベース分離**で運用
