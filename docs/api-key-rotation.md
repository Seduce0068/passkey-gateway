# APIキーのローテーション手順（DeepAI）

## ローテーションとは

新しい鍵を発行 → ローカル設定を差し替え → **古い鍵を失効**させること。
一度git履歴・バックアップ・ログに載った鍵は完全削除が現実的でないため、
**古い鍵の無効化**が唯一確実な対策。

## 2026-11-10 の実施結果

- `~/.config/opencode/deepai.key` を新キーへ更新（**40 bytes / 600 / 19:29**）
- 設定側は `{file:~/.config/opencode/deepai.key}` 参照のため変更不要
- 新キーで `GET https://api.deepai.org/deepai_code/models` → **HTTP 200**
- リポジトリはprivate・現行設定は未追跡（git履歴とバックアップには旧キーが残存）
- **残り**: DeepAIダッシュボードで**旧キーを削除/失効**（新キーが有効なことを確認後）

## 今後の手順

```bash
# 1. 新キーをダッシュボードで発行
# 2. ファイルを更新（チャットに貼らない）
nano ~/.config/opencode/deepai.key
chmod 600 ~/.config/opencode/deepai.key

# 3. 疎通確認（キーは表示されない）
curl -s -o /dev/null -w '%{http_code}\n' \
  -H "Api-Key: $(tr -d '\r\n' < ~/.config/opencode/deepai.key)" \
  https://api.deepai.org/deepai_code/models   # 200ならOK

# 4. ダッシュボードで旧キーを失効
# 5. （任意）アプリでDeepAIモデルを1回実行して確認
```

## 注意

- キーをチャット・コミット・ログに出さない
- ファイルは必ず `600`
- 末尾改行はAPI側で問題にならないことを確認済み（curl検証時は除去）
- バックアップ内の旧キーは世代交代で消えるが、**失効させれば無害**
