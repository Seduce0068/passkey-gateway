#!/usr/bin/env bash
# エージェント用sudoラッパー:
#   agent-sudo.sh <urlfile> -- <command...>
# - sudoをバックグラウンド起動し、Pocket IDの承認URLをurlfileへ書き出す
# - 承認されるとコマンドが実行され、終了コードをurlfileに追記
# - 自宅で顔認証が通る場合はURLなしで即実行される
set -uo pipefail
urlfile="${1:?usage: agent-sudo.sh <urlfile> -- <command...>}"; shift
[ "${1:-}" = "--" ] && shift
start=$(date +%s)
rm -f "$urlfile"
cmd=$(printf '%q ' "$@")
( script -qec "sudo -k -- $cmd" /dev/null ) & pid=$!
url=""
for _ in $(seq 1 40); do
  if [ -f /run/pocketid-sudo/latest ]; then
    m=$(stat -c %Y /run/pocketid-sudo/latest 2>/dev/null || echo 0)
    if [ "$m" -ge "$start" ]; then
      cp /run/pocketid-sudo/latest "$urlfile" 2>/dev/null || true
      url=$(head -n1 /run/pocketid-sudo/latest 2>/dev/null || true)
      break
    fi
  fi
  kill -0 "$pid" 2>/dev/null || break
  sleep 1
done
wait "$pid"; rc=$?
{
  echo "rc=$rc"
  [ -n "$url" ] && echo "url=$url"
} >> "$urlfile"
exit "$rc"
