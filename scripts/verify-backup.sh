#!/usr/bin/env bash
# 最新オフサイトバックアップの整合性検証（読み取り専用・root不要）
# - SHA256SUMS 全ファイル検証
# - tarアーカイブの破損チェック
# - Pocket ID DB の integrity_check と主要テーブル件数
set -uo pipefail
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
log="$root/docs/backup-verify.log"
bk="${1:-$(ls -1dt /mnt/timeshift/dsh-passkey-backup/auto-* 2>/dev/null | head -n1)}"
fail=0
log_line() { printf '%s %s\n' "$(date -Is)" "$*" | tee -a "$log"; }
[ -n "$bk" ] && [ -d "$bk" ] || { log_line "FAIL: backup not found"; exit 1; }
name=$(basename "$bk")
log_line "== START $name"
if [ -f "$bk/SHA256SUMS" ]; then
  if ( cd "$bk" && sha256sum -c SHA256SUMS >/tmp/sha_verify.$$ 2>&1 ); then
    log_line "OK: sha256sums"
  else
    log_line "FAIL: sha256sums"; cat /tmp/sha_verify.$$ >>"$log"; fail=1
  fi

  # 秘密ファイルが混入していないか（防御的チェック）
  for archive in repos.tar.gz config.tar.gz; do
    if [ -f "$bk/$archive" ] && tar -tzf "$bk/$archive" 2>/dev/null \
        | grep -qiE '(^|/)(\.env|.*\.env)|dsh\.env|deepai\.key|\.pem$|\.p12$|browser-session|credentials|id_rsa|pocket-id\.db[-.]'; then
      log_line "FAIL: secret pattern found in $archive"; fail=1
    fi
  done
  rm -f /tmp/sha_verify.$$
else
  log_line "FAIL: SHA256SUMS missing"; fail=1
fi
# config.tar.gz 内の主要構成物の検証
if [ -f "$bk/config.tar.gz" ]; then
  clist=$(mktemp)
  if tar -tzf "$bk/config.tar.gz" >"$clist" 2>/dev/null; then
    total=$(wc -l < "$clist")
    need=0
    for pat in 'start-gate-stack\.sh$' 'dsh-passkey-stack\.service$' 'dsh-web\.service$' 'root-helper\.sh$' 'health-report\.sh$' 'Caddyfile$'; do
      grep -qE "$pat" "$clist" || { log_line "FAIL: config missing $pat"; need=1; }
    done
    if [ "$total" -ge 400 ] && [ "$need" -eq 0 ]; then
      log_line "OK: config content (files=$total)"
    else
      [ "$total" -lt 400 ] && log_line "FAIL: config content (files=$total < 400)"
      fail=1
    fi
  else
    log_line "FAIL: config.tar.gz listing"; fail=1
  fi
  rm -f "$clist"
fi

for a in config.tar.gz repos.tar.gz; do
  if [ -f "$bk/$a" ]; then
    if tar -tzf "$bk/$a" >/dev/null 2>&1; then log_line "OK: $a"; else log_line "FAIL: $a"; fail=1; fi
  fi
done
# repos.tar.gz 内の指示ファイル（AGENTS/Skills）と秘密除外の検証
if [ -f "$bk/repos.tar.gz" ]; then
  rlist=$(mktemp)
  if tar -tzf "$bk/repos.tar.gz" >"$rlist" 2>/dev/null; then
    agents=$(grep -cE '\.config/opencode/AGENTS\.md$' "$rlist" || true)
    # スキルの正本は ~/.agents/skills （2026-11-23 修正）。旧 .config/opencode/skills は存在しない。
    skills=$(grep -cE '\.agents/skills/[^/]+/SKILL\.md$' "$rlist" || true)
    leak=$(grep -cE '\.config/opencode/opencode\.jsonc' "$rlist" || true)
    if [ "$agents" -ge 1 ] && [ "$skills" -ge 1 ] && [ "$leak" -eq 0 ]; then
      log_line "OK: repos content (AGENTS=$agents SKILL=$skills leak=$leak)"
    else
      log_line "FAIL: repos content (AGENTS=$agents SKILL=$skills leak=$leak)"; fail=1
    fi
  else
    log_line "FAIL: repos.tar.gz listing"; fail=1
  fi
  rm -f "$rlist"
fi

if [ -f "$bk/pocket-id.db" ]; then
  tmp=$(mktemp -d)
  cp -a "$bk/pocket-id.db" "$tmp/pocket-id.db"
  if python3 - "$tmp/pocket-id.db" >>"$log" 2>&1 <<'PY'
import sqlite3, sys
con = sqlite3.connect(f'file:{sys.argv[1]}?mode=ro', uri=True)
ok = con.execute('pragma integrity_check').fetchone()[0]
users = con.execute('select count(*) from users').fetchone()[0]
clients = con.execute('select count(*) from oidc_clients').fetchone()[0]
creds = con.execute('select count(*) from webauthn_credentials').fetchone()[0]
print(f'OK: pocket-id.db integrity={ok} users={users} oidc_clients={clients} credentials={creds}')
if ok != 'ok' or users < 1:
    sys.exit(1)
PY
  then log_line "OK: pocket-id.db"; else log_line "FAIL: pocket-id.db"; fail=1; fi
  rm -rf "$tmp"
fi
# 暗号化した秘密（ENCRYPTION_KEY 等）が同梱されているか（復号はしない）
if [ -f "$bk/secrets.tar.gz.gpg" ]; then
  # 秘密鍵が無いと gpg は非0で終わるため、パケット出力に encrypted が
  # 含まれるかで判定する（復号はしない）。
  packets=$(LC_ALL=C gpg --list-packets "$bk/secrets.tar.gz.gpg" 2>/dev/null || true)
  case "$packets" in
  *encrypted*) log_line "OK: encrypted secrets present" ;;
  *) log_line "FAIL: encrypted secrets invalid"; fail=1 ;;
  esac
else
  log_line "WARN: secrets.tar.gz.gpg missing"
fi

if [ "$fail" -eq 0 ]; then log_line "== PASS $name"; else log_line "== FAIL $name"; fi
exit "$fail"
