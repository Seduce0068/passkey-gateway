#!/usr/bin/env bash
# ホームの秘密残存・権限の定期スキャン（値を表示しない）
set -uo pipefail
root=/home/<user>/document/deepseek-harness/default-workspace/passkey-gateway
log="$root/docs/security-scan.log"
out=$(python3 - "$root" <<'PY'
import pathlib, re, sys, datetime
root = pathlib.Path(sys.argv[1])
home = pathlib.Path('/home/<user>')
skip_parts = {'.cache','node_modules','.bun','.cargo','.rustup','.npm','.vscode','.vscode-server',
        '.local/share/Trash','.git','target','references','.devin','.gemini','.antigravity-ide','.var',
        'opencode_opencoderust','repos','desktop','site-packages','uv'}
skip_prefixes = ('.config/microsoft-edge','.mozilla','.config/BraveSoftware','.config/google-chrome',
                 '.config/chromium','.config/Code/Cache','.config/Code/CachedData','.config/Code/User/History',
                 'ドキュメント/作業用/opencode/','repos/onoderakeita/opencode/',
                 '.local/share/pnpm/','.local/share/uv/','.local/share/bun/',
                 'go/pkg/mod/','.android/avd/')
allow = {'.config/opencode/dsh.env', '.config/opencode/.env', '.config/opencode/.envc',
         '.local/share/opencode/auth.json', '.local/share/opencode/data/auth.json',
         '.dsh/.credentials.yaml', '.omo/agent/auth.json',
         '.dsh/.env', '.dsh-agentrouter/.env'}
patterns = {
 'github': re.compile(r'(github_pat_|ghp_)[A-Za-z0-9_]{30,}'),
 'openrouter': re.compile(r'sk-or-v1-[A-Za-z0-9]{30,}'),
 'nvidia': re.compile(r'nvapi-[A-Za-z0-9_-]{20,}'),
 'aws': re.compile(r'AKIA[0-9A-Z]{16}'),
 'gitlab': re.compile(r'glpat-[A-Za-z0-9_-]{20,}'),
 'anthropic': re.compile(r'sk-ant-[A-Za-z0-9_-]{20,}'),
}
hits = []
for p in home.rglob('*'):
    rel = str(p.relative_to(home))
    if rel in allow: continue
    if any(part in skip_parts for part in p.parts): continue
    if any(rel.startswith(pre) for pre in skip_prefixes): continue
    if p.is_symlink() or not p.is_file() or p.stat().st_size > 512*1024: continue
    if p.suffix.lower() in {'.png','.jpg','.jpeg','.gif','.webp','.pdf','.zip','.gz','.xz','.zst','.deb','.rpm','.iso','.mp4','.woff','.woff2','.ttf'}: continue
    try: t = p.read_text(errors='ignore')
    except OSError: continue
    # AWS 公式ドキュメントの例示キーは誤検知
    t = t.replace('AKIAIOSFODNN7EXAMPLE', '')
    for name, rx in patterns.items():
        if rx.search(t):
            hits.append(f'{name}:{rel}'); break
# world-writable（キャッシュ・リポジトリ除外）
ww = []
ww_skip = ('.nix-profile','ダウンロード','desktop','.local/share','.config','bin/')
for p in home.rglob('*'):
    rel = str(p.relative_to(home))
    if p.is_symlink(): continue
    if any(part in skip_parts for part in p.parts): continue
    if any(rel.startswith(pre) for pre in skip_prefixes): continue
    if any(rel.startswith(pre) for pre in ww_skip): continue
    try:
        st = p.lstat()
    except OSError: continue
    if (st.st_mode & 0o002):
        ww.append(rel)
# 資格情報の権限
badperm = []
for rel in ['.config/opencode/dsh.env', '.config/opencode/.env', '.config/opencode/.envc', '.local/share/opencode/auth.json',
            '.ssh/authorized_keys', '.config/github/token.env']:
    p = home/rel
    if p.exists():
        m = p.stat().st_mode & 0o077
        if m: badperm.append(rel)
ok = not hits and not ww and not badperm
ts = datetime.datetime.now().astimezone().isoformat(timespec='seconds')
line = f"{ts} {'PASS' if ok else 'FAIL'} secrets={len(hits)} world_writable={len(ww)} bad_perms={len(badperm)}"
print(line)
if not ok:
    for h in hits[:10]: print('  secret:', h)
    for w in ww[:10]: print('  world-writable:', w)
    for b in badperm[:5]: print('  bad-perm:', b)
    sys.exit(1)
PY
)
rc=$?
printf '%s\n' "$out" | tee -a "$log"
exit "$rc"
