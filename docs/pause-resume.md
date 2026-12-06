# 一時停止と再開（S1 第3段階）

## 現在の状態（2026-11-08 00:1x 時点）

- 登録用 Pocket ID は **停止中**。データ（register/data）と暗号鍵は残している。
- `:8443` の入口は残しているが、到達先が止まり **502** になる（他端末から登録はできない）。
- 既存 DSH の `/`・`/agent`・3080・3081 は**無変更**。

## 再開する（依頼があった時）

```bash
cd /home/<user>/document/deepseek-harness/default-workspace/passkey-gateway
docker compose -f register/compose.register.yaml start
curl -q --noproxy '*' -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:14443/setup
```

その後、本人が `https://onoderakeita-systemproductname.tailb706b0.ts.net:8443/setup` を開いて登録する。

## 完全に閉じる（登録完了後）

```bash
tailscale serve --https=8443 off
docker compose -f login-entry/compose.login.yaml down
docker compose -f register/compose.register.yaml down
```

データは残す場合、`register/data` は削除しない。不要なら削除前にバックアップする。

## 注意

- `/setup` は誰でも初期管理者を作れる画面。**開けて放置しない**。
- 記録: docs/open-questions.md、docs/registration-handoff.md
