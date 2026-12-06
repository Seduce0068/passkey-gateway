#!/usr/bin/env bash
# リポジトリ内スクリプト・設定・ドキュメントリンクの自己検査
set -uo pipefail
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
fail=0
echo "== selftest =="
# 1) shell構文
sh_ok=0; sh_ng=0
for f in "$root"/scripts/*.sh "$root"/docs/agents-skills-review-proposals/*.sh; do
  [ -f "$f" ] || continue
  if bash -n "$f" 2>/dev/null; then sh_ok=$((sh_ok+1)); else echo "  NG(shell): ${f#$root/}"; sh_ng=$((sh_ng+1)); fail=1; fi
done
echo "  shell syntax: OK=$sh_ok NG=$sh_ng"
# 1b) jarvisのスクリプト構文（存在する場合）
jok=0; jng=0
for f in /home/${USER}/ドキュメント/作業用/jarvis/jarvis/infra/scripts/*.sh; do
  [ -f "$f" ] || continue
  if bash -n "$f" 2>/dev/null; then jok=$((jok+1)); else echo "  NG(jarvis shell): $(basename "$f")"; jng=$((jng+1)); fail=1; fi
done
[ "$jok" -gt 0 ] && echo "  jarvis infra shell: OK=$jok NG=$jng"

# 2) python構文
py_ok=0; py_ng=0
for f in "$root"/scripts/*.py; do
  [ -f "$f" ] || continue
  if python3 -m py_compile "$f" 2>/dev/null; then py_ok=$((py_ok+1)); else echo "  NG(python): ${f#$root/}"; py_ng=$((py_ng+1)); fail=1; fi
done
rm -rf "$root/scripts/__pycache__"
echo "  python syntax: OK=$py_ok NG=$py_ng"
# 3) 必須ファイル
req=(scripts/health-report.sh scripts/backup-offsite.sh scripts/verify-backup.sh scripts/root-helper.sh
     scripts/status-dashboard.sh scripts/security-scan-home.sh scripts/advisory-check.sh
     scripts/start-gate-stack.sh scripts/watchdog.sh docs/INDEX.md docs/STATUS.md docs/pending-root-actions.md)
miss=0
for f in "${req[@]}"; do [ -f "$root/$f" ] || { echo "  NG(missing): $f"; miss=$((miss+1)); fail=1; }; done
echo "  required files: missing=$miss"
# 4) JSON/YAML（主要設定）
py_out=$(python3 - "$root" <<'PY'
import json, pathlib, re, sys
root = pathlib.Path(sys.argv[1]); bad=0
def strip(t):
    out=[];i=0;n=len(t);s=False
    while i<n:
        c=t[i]
        if s:
            out.append(c)
            if c=='\\' and i+1<n: out.append(t[i+1]); i+=2; continue
            if c=='"': s=False
            i+=1; continue
        if c=='"': s=True; out.append(c); i+=1; continue
        if c=='/' and i+1<n and t[i+1]=='/':
            while i<n and t[i]!='\n': i+=1
            continue
        out.append(c); i+=1
    return ''.join(out)
for p in list(root.rglob('*.json')) + list(root.glob('*.jsonc')):
    try: json.loads(strip(p.read_text(errors='ignore')))
    except Exception: print('  NG(json):', p.name); bad+=1
try:
    import yaml
    class L(yaml.SafeLoader): pass
    L.add_multi_constructor('tag:yaml.org,2002:js', lambda l,s,n: None)
    for p in list(root.glob('*.yml')) + list(root.rglob('*.yaml')) + list(root.glob('*.compose.yml')):
        t = p.read_text(errors='ignore')
        if '{{' in t: continue
        try: yaml.load(t, Loader=L)
        except Exception: print('  NG(yaml):', p.name); bad+=1
except ImportError:
    pass
print(f'  JSON/YAML: NG={bad}')
sys.exit(1 if bad else 0)
PY
) || { echo "$py_out"; fail=1; }
echo "$py_out" | grep -v '^  JSON/YAML:' || true
# 5) ドキュメントリンク
python3 - "$root/docs" <<'PY' || fail=1
import pathlib, re, sys
docs = pathlib.Path(sys.argv[1]); bad=0
for md in docs.glob('*.md'):
    for m in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', md.read_text(encoding='utf-8')):
        t = m.group(1).split('#')[0]
        if not t or t.startswith(('http','mailto:')): continue
        cand = pathlib.Path(t) if t.startswith('/') else (md.parent/t)
        if not cand.resolve().exists():
            if bad < 5: print(f'  NG(link): {md.name} -> {t}')
            bad += 1
print(f'  doc links: NG={bad}')
sys.exit(1 if bad else 0)
PY
# 6) 外部プラグイン・ツール・Leanポリシー検証
merge_js="$HOME/.dsh/plugins/dsh-credentials-merge/index.js"
if [ -f "$merge_js" ] && command -v node >/dev/null 2>&1; then
  if node --check "$merge_js" >/dev/null 2>&1; then
    echo "  OK   node --check: dsh-credentials-merge/index.js"
  else
    echo "  NG   node --check: dsh-credentials-merge/index.js"; fail=1
  fi
fi
for bin in agy-judge worker-dispatch; do
  bin_path="$HOME/.local/bin/$bin"
  if [ -x "$bin_path" ]; then
    if "$bin_path" --help >/dev/null 2>&1; then
      echo "  OK   $bin --help"
    else
      echo "  NG   $bin --help"; fail=1
    fi
  fi
done
pg_dir="$HOME/document/deepseek-harness/default-workspace/policy-guard"
lake_bin=$(command -v lake 2>/dev/null || true)
[ -z "$lake_bin" ] && [ -x "$HOME/.elan/bin/lake" ] && lake_bin="$HOME/.elan/bin/lake"
if [ -n "$lake_bin" ] && [ -d "$pg_dir" ] && [ -f "$pg_dir/CheckAxioms.lean" ]; then
  if ax_out=$(cd "$pg_dir" && "$lake_bin" env lean CheckAxioms.lean 2>&1) && ! printf '%s\n' "$ax_out" | grep -q 'sorryAx'; then
    echo "  OK   policy-guard axioms (no sorryAx)"
  else
    echo "  NG   policy-guard axioms"; fail=1
  fi
fi
result=$([ "$fail" -eq 0 ] && echo PASS || echo FAIL)

echo "== caddy / compose の静的検証 =="
if command -v docker >/dev/null 2>&1; then
  for f in trial/caddy/Caddyfile.gate login-entry/Caddyfile.login; do
    if docker run --rm --env PUBLIC_HOST=app.serpent.pp.ua --env ID_HOST=id.serpent.pp.ua --env CODE_HOST=code.serpent.pp.ua \
        -v "$root/$f:/etc/caddy/Caddyfile:ro" caddy:2-alpine caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile >/dev/null 2>&1; then
      echo "  OK   caddy validate: $f"
    else
      echo "  NG   caddy validate: $f"; fail=1
    fi
  done
  for d in trial login-entry register; do
    case "$d" in
      trial) cf="-f $root/trial/compose.trial.yaml -f $root/trial/compose.trial.override.yaml" ;;
      login-entry) cf="-f $root/login-entry/compose.login.yaml" ;;
      register) cf="-f $root/register/compose.register.yaml" ;;
    esac
    if docker compose $cf config -q >/dev/null 2>&1; then echo "  OK   compose config: $d"; else echo "  NG   compose config: $d"; fail=1; fi
  done
else
  echo "  --   docker が無いためスキップ"
fi

echo "== unit tests =="
for t in "$root"/scripts/test_*.py; do
  [ -f "$t" ] || continue
  if PYTHONDONTWRITEBYTECODE=1 timeout 120 python3 "$t" >/tmp/selftest-unittest.log 2>&1; then
    echo "  OK   $(basename "$t")"
  else
    echo "  NG   $(basename "$t")"; fail=1
  fi
done
if false; then
  if PYTHONDONTWRITEBYTECODE=1 timeout 120 python3 "$root/scripts/test_staging_env.py" >/tmp/selftest-unittest.log 2>&1; then
    echo "  OK   test_staging_env.py"
  else
    echo "  NG   test_staging_env.py"; fail=1
  fi
fi

echo "== ゲート回帰検証 =="
if [ -x "$root/scripts/verify-gate.sh" ]; then
  if timeout 180 "$root/scripts/verify-gate.sh" >/tmp/selftest-gate.log 2>&1; then
    echo "  OK   verify-gate.sh"
  else
    echo "  NG   verify-gate.sh（/tmp/selftest-gate.log）"; fail=1
  fi
fi

echo "== RESULT: $result =="
# health-report が鮮度判定できるよう、時刻付きで記録する
printf '%s RESULT: %s\n' "$(date -Is)" "$result" >>"${SELFTEST_LOG:-$(dirname "$0")/../docs/selftest.log}"
exit "$fail"
