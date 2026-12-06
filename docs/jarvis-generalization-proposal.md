# jarvis汎用化提案: ランタイム/IDE非依存アーキテクチャ（2026-11-09）

## 背景

- 現行jarvis（ADR-0001）は「OpenCode V2をAgent Runtime、code-serverをIDE」と固定。
- しかし実際のコア（policy / mcp-gw / context / event）はランタイム非依存に近い。
- 今後はDSH、Zed、将来の新サービスが入れ替わり得るため、**固定部分と交換可能部分を分離**する。

## 現状の結合度（実測）

- OpenCode参照: 33ファイル（多くは scripts / systemd / config / `jarvis-event/src/opencode.rs`）
- code-server参照: 13ファイル
- Rustサイドカーは概ね汎用。`jarvis-mcp-gw` は **MCP Streamable HTTP を `/mcp` で公開**（rmcp）。
  → 任意のMCPクライアント（DSH、Muse、Zed等）がポリシー検査付きでツール実行可能。
- DSHは **ACPサーバ**（`dsh --profile acp`）と **MCPクライアント**を持つ。
  → ZedからはACP、jarvisへはMCPで接続できる（両対応）。

## 目標アーキテクチャ

```text
[クライアント]  Zed(ACP) / DSH Web・TUI / code-server / Muse(MCP) / CLI
      │ ACP / MCP / HTTPS
[ランタイム]    opencode(legacy) / DSH(ACP・MCP client) / generic CLI
      │ MCP (Streamable HTTP: /mcp)  ※全ツール呼び出しはここを通す
[jarvisコア]    policy(承認・Cedar/Casbin) / mcp-gw(allowlist・sandbox)
                context(PostgreSQL＋Qdrant) / event(HA/Android/Webhook正規化)
```

### 契約（インターフェース）

1. **MCP**: エージェント→ツール。jarvis-mcp-gwが唯一の入口（`http://127.0.0.1:8082/mcp`）
2. **ACP**: エディタ→エージェント（Zed⇄DSH/opencode）。ランタイムがACPサーバを提供
3. **HTTP webhook**: 外部イベント→jarvis-event（8085）。ランタイム非依存
4. **gRPC/HTTP**: jarvis内部（policy/context）の呼び出し

### 交換可能なもの

- エージェントランタイム（OpenCode → DSH → 将来）
- IDE/クライアント（code-server → Zed → DSH Web → Muse）
- LLMプロバイダ（DSH/opencode側の設定）

### 固定（コアとして維持）

- ポリシー承認・ツール許可リスト・サンドボックス・監査
- 記憶（PostgreSQL/Qdrant）
- イベント正規化

## 具体例

- **ZedからDSHを使う**: Zed --ACP--> `dsh --profile acp` --MCP--> `jarvis-mcp-gw /mcp` --gRPC--> `jarvis-policy`
- **DSH Webからjarvisの記憶を使う**: DSH --MCP--> `jarvis-mcp-gw /mcp`
- **Museからタスク実行**: Muse --Remote MCP--> `jarvis-mcp-gw`（認証は別途、公開経路はFunnel/ngrok）
- **OpenCodeは任意**: `profiles/opencode/` として残し、使わなければ停止

## リファクタリング段階案（ビッグバンにしない）

1. **P1: 契約の文書化とディレクトリ分離**
   - `adr/0002-runtime-agnostic.md` 追加
   - `infra/config/opencode/` → `infra/config/runtimes/opencode/` へ移動
   - systemd unit名/説明を「runtime」抽象に（例: `jarvis-runtime@opencode.service` は将来）
2. **P2: DSH統合（第一級）**
   - DSHのMCPクライアント設定に jarvis-mcp-gw `/mcp` を追加（GitHub MCPと同様のpatch）
   - `jarvis-event` にDSHイベント取り込みアダプタ（`opencode.rs` に相当）
   - Zed連携用に `dsh --profile acp` の起動設定を追加
3. **P3: IDE分離**
   - code-serverを「オプションprofile」化（起動/停止を選択制に）
   - ZedはACP直接接続のためcode-server不要
4. **P4: ポリシー一元化**
   - ランタイムのネイティブツール（DSHのread/write等）は**jarvis-mcp-gw経由に限定**するか、
     policy前チェックのフックを入れる（抜け道を作らない）
5. **P5: 契約テスト**
   - MCP: tools/list・tools/call・allowlist拒否
   - ACP: session/new〜prompt〜close
   - doctorコマンドが任意ランタイムで通る

## 注意点

- **ポリシー回避**: ランタイムが自前ツールを直接実行するとjarvis-policyを迂回する。
  DSH連携時は「jarvis経由ツールのみ許可」or「DSHの権限モードを制限」を明示的に選ぶ。
- **ACPの対応差**: ZedのACP機能と各ランタイムの対応範囲を検証する。
- **イベントスキーマ**: opencode固有の正規化を汎用イベントへ抽象化する。
- **認証**: ローカルは127.0.0.1前提。Muse等の外部公開時は既存の公開経路設計と統合する。

## ADR-0002（ドラフト要旨）
>
> jarvisはランタイム非依存の「ポリシー・記憶・イベント基盤」とし、
> エージェント実行環境とIDEはACP/MCPの契約で交換可能にする。
> OpenCodeは初期実装の一つとして位置づけ、DSHを第二の実装として採用する。
