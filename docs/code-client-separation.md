# code ホスト用 OIDC クライアントの分離手順

app（DSH）と code（opencode）が同じ OIDC クライアントを共用しているため、
**app に入れる人は pairing コードだけで opencode（ホスト実行面）に到達できる**。
分離すると「DSH を使える人」と「opencode を使える人」を別々に管理できる。

## 手順

1. Pocket ID（`https://id.serpent.pp.ua`）→ 管理 → OIDC クライアント → 新規作成
   - Name: `DSH Code`
   - Callback URL: `https://code.serpent.pp.ua/oauth2/callback`
   - Logout callback: `https://code.serpent.pp.ua/oauth2/sign_out`
   - PKCE: 有効
2. 作成後に表示される **Client ID / Client Secret** を控える
3. このマシンで切替スクリプトを実行（秘密はファイルにのみ書かれる）

```bash
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/apply-code-client.sh <CLIENT_ID> <CLIENT_SECRET>
```

4. 確認

```bash
curl -s -o /dev/null -w 'code=%{http_code}\n' https://code.serpent.pp.ua/   # 302
curl -s -o /dev/null -w 'app=%{http_code}\n'  https://app.serpent.pp.ua/    # 302
~/document/deepseek-harness/default-workspace/passkey-gateway/scripts/doctor.sh | tail -3
```

5. ブラウザで `https://code.serpent.pp.ua/` を開き、パスキーで入れ直すことを確認

## 戻し方

`trial/oauth2-proxy/oauth2-proxy-code.env` を削除し、`trial/compose.trial.yaml` の
`env_file` を `./oauth2-proxy/oauth2-proxy.env` に戻して
`docker compose up -d oauth2-proxy-code` する。

## 補足

- 切替後は code 用の Cookie 署名鍵も独立するため、**code は再ログインが必要**になる。
- `allowed-users-code.txt` は引き続き code 専用の許可リストとして機能する。
