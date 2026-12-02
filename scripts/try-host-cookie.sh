#!/usr/bin/env bash
# __Host- Cookie 接頭辞を試す / 戻す。
#   try-host-cookie.sh apply    接頭辞を付けて再作成（ブラウザでログイン確認）
#   try-host-cookie.sh revert   元の名前に戻す（即復旧）
#   try-host-cookie.sh status   現在の設定とコンテナの実値を表示
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
compose="$root/trial/compose.trial.yaml"
cd "$root/trial"

cur() { grep -o -- '--cookie-name=[A-Za-z0-9_-]*' "$compose" | sed 's/.*=//' | paste -sd, -; }

case "${1:-status}" in
apply)
	cp -a "$compose" "$compose.cookiebak"
	sed -i 's/--cookie-name=dsh-passkey-agent/--cookie-name=__Host-dsh-passkey-agent/; s/--cookie-name=dsh-passkey-code/--cookie-name=__Host-dsh-passkey-code/' "$compose"
	docker compose -f compose.trial.yaml -f compose.trial.override.yaml up -d oauth2-proxy-agent oauth2-proxy-code >/dev/null
	sleep 6
	echo "適用しました: $(cur)" >&2
	echo "" >&2
	echo "次の 2 点をブラウザで確認してください:" >&2
	echo "  1. https://app.serpent.pp.ua/ にパスキーでログインできる" >&2
	echo "  2. https://code.serpent.pp.ua/ にパスキーでログインできる" >&2
	echo "" >&2
	echo "問題があれば即戻してください: $0 revert" >&2
	;;
revert)
	if [ -f "$compose.cookiebak" ]; then cp -a "$compose.cookiebak" "$compose"; else
		sed -i 's/--cookie-name=__Host-dsh-passkey-agent/--cookie-name=dsh-passkey-agent/; s/--cookie-name=__Host-dsh-passkey-code/--cookie-name=dsh-passkey-code/' "$compose"
	fi
	docker compose -f compose.trial.yaml -f compose.trial.override.yaml up -d oauth2-proxy-agent oauth2-proxy-code >/dev/null
	sleep 6
	echo "戻しました: $(cur)" >&2
	;;
status)
	echo "設定: $(cur)" >&2
	for c in oauth2-proxy-agent oauth2-proxy-code; do
		printf '  %-24s ' "$c" >&2
		docker inspect "dsh-passkey-trial-$c-1" --format '{{range .Config.Cmd}}{{println .}}{{end}}' 2>/dev/null | grep -o -- '--cookie-name=[A-Za-z0-9_-]*' >&2 || echo "未起動" >&2
	done
	;;
*)
	echo "usage: $0 {apply|revert|status}" >&2; exit 2;;
esac
