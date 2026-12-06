---
type: Runbook
title: "隔離 DSH 実験環境（dsh-lab）"
description: "production に影響せず永続化層やプロトコルの実験を行うための専用 DSH インスタンスの作り方と使い方"
tags:
  - dsh
  - lab
  - performance
  - persistence
generated:
  by: dsh-agent
  at: "2026-11-30T01:20:00+09:00"
verified:
  by: dsh-agent
  at: "2026-11-30T01:18:00+09:00"
status: stable
---

## 目的

セッション永続化層やプロトコルを変更する実験を、production の
履歴・設定・サービスに触れずに行う。production は `~/.dsh` と
`:3080` / `:3081`（パスキーゲート経由）、ラボは `~/.dsh-lab` と
`127.0.0.1:3180`（ループバックのみ）で完全に分離する。

## 構成

| 項目 | production | lab |
| --- | --- | --- |
| DSH_HOME | `~/.dsh` | `~/.dsh-lab` |
| systemd ユニット | `dsh-web` / `dsh-web-agentrouter` | `dsh-lab` |
| 待受 | `:3080` / `:3081` | `127.0.0.1:3180` |
| 認証 | パスキーゲート（Pocket ID + oauth2-proxy） | トークン URL のみ |
| 外部露出 | tailnet | なし（ループバック） |
| セッション | 9,770 件 | サンプル 6 件 |

ラボは初回起動時に `profiles/` `storages/` `.credentials.yaml`
`.anonymous-user-id` を自分で生成する。production の設定は一切コピーしない。

## 使い方

```sh
passkey-gateway/scripts/dsh-lab.sh setup --count 6   # サンプルを作る（起動中は実行しない）
passkey-gateway/scripts/dsh-lab.sh start             # 起動して HTTP 応答まで待つ
passkey-gateway/scripts/dsh-lab.sh status            # 状態・サイズ・セッション数
passkey-gateway/scripts/dsh-lab.sh stop
```

起動すると `journalctl --user -u dsh-lab` にトークン付き URL が出る。
ブラウザでそれを開くと UI に入れる。トークンはログ・チャットに出さない。

## サンプルセッション

`setup` は production から**サイズの大きい順に5件＋中央値付近1件**を
コピーする（ハードリンクではなく実コピー。実験で追記しても本番に影響しない）。
現在の内容は次のとおりで、遅いケースと普通のケースを両方含む。

| 圧縮サイズ | 行数 |
| ---: | ---: |
| 52.1 MB | 94,668 |
| 51.5 MB | 82,324 |
| 45.8 MB | 78,898 |
| 36.5 MB | 56,389 |
| 29.0 MB | 50,737 |
| 0.2 MB | 87 |

`workspace.json` はコピーしたセッションだけを指すよう作り直す
（元の workspace は 13 件・数千セッションを参照しているため流用しない）。

## 実験の進め方

ビルド済みのソースツリーを直接起動できる。`--dump-config` の出力は
グローバルの dsh と一致するため、ホスト側の実験はこれが最短である。

```sh
node <workspace>/.scratch/dsh-source/apps/cli/lib/bin.js --version
```

ラボの起動先を切り替えるときは `dsh-lab.sh` の `DSH_BIN` 相当を
そのコマンドへ差し替える。クライアントのバンドルも変える場合は
`pnpm run build:official` で `lib/` を作り直す。

1. `.scratch/dsh-source` で永続化層を変更する
2. `pnpm run build:official`（クライアントを触った場合）でビルドする
3. **グローバルツリーを触らない。** ソース直起動か、専用 prefix ツリー
   （`npm install -g --prefix /home/<user>/dsh-lab-prefix ...`）を使う
4. ラボを再起動して計測する
5. 結果が良ければ本番と同じ手順（全体再導入）で反映する

`@deepseek-ai/*` をグローバルツリーへ単体で差し替えると全プラグインが
pending になる（2026-11-29 実証）。実験でも必ず別ツリーか全体導入を使う。

### 差し替えの落とし穴

- **依存の取り違え**: `dsh` の tgz を単体で入れても依存はレジストリの
  同一版に解決され、ローカル改変は入らない。全 tgz を `file:` で列挙して
  一括インストールする（`scripts/release/verify-packed-install.ts` と同型）。
- **zod の hoist**: `dsh-web` は zod を宣言せず `typert.host.js` で import する。
  新ツリーで root に zod が無いと typert contributor が落ち、strict 定義が撤回される。
- **クライアントの module table**: ツリーを混在させると
  `missed the module table` で全プラグインが pending になる。全パッケージを
  同一ソースで作り、切り替え時はブラウザも再読込する。
- DSH は**起動した bin のパッケージ**を基点に `@deepseek-ai/*` を解決する。
  `DSH_HOME` を分けてもコードは分かれない。

## 壊してもよい範囲

ラボの `~/.dsh-lab` は再生成できる。セッション形式の実験で壊れたら
`setup` を再実行すれば元のサンプルに戻る（production から再コピー）。
production の `sessions/` は read しかしない。サンプルはすべて production に
同一 ID が存在する複製なので、壊しても実害はない。

形式変更の実験前に丸ごと退避するなら tar 1 回で足りる。
`.credentials.yaml` を含むため 0600 で扱い、コミットしない。

```sh
systemctl --user stop dsh-lab
tar -C /home/<user> -cf ~/dsh-lab-$(date +%Y%m%d-%H%M%S).tar .dsh-lab
chmod 600 ~/dsh-lab-*.tar
```

## 隔離の強度

設定の分離だけでは不十分だったため、実効性のある境界を 2 つ入れた。

| 手段 | 効果 | 備考 |
| --- | --- | --- |
| `env -i` | ログイン環境の API キーを持ち込まない | 実測で 0 件 |
| `bwrap --ro-bind` | production ホームを読み取り専用にする | 実測で `ro` マウント |

**systemd の `ReadOnlyPaths` はユーザーサービスでは効かない。**
実際に書き込みが成功して漏れたため採用していない（2026-11-30 実証）。
`unshare -m --map-root-user` も `uid_map` への書き込みが拒否される。
`bwrap` は動作する。

ラボの MainPID は `bwrap` で、実際に待ち受ける子プロセスの
`/proc/<pid>/mountinfo` に `/home/<user>/.dsh` と `~/.dsh-agentrouter` が
`ro` で現れることを確認している。

## 検証済み

- 起動: `dsh-lab.service` が active、`127.0.0.1:3180` で LISTEN
- トークン無しの `GET /` は 401（想定どおり）
- トークン付き URL → 303、Cookie を保持して追跡すると 200
  （`<title>DeepSeek Harness</title>`）
- サンプル 6 件すべて Zstd 展開と先頭・末尾行の JSON.parse に成功
- `workspace.json` は unit `workspace` v2、6 workspace / 6 セッション
- ラボのジャーナルにエラー無し
- production の `storages/workspace.json` の mtime は変化なし
