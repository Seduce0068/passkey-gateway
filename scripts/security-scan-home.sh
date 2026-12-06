#!/usr/bin/env bash
# ホームの秘密残存・権限の定期スキャン（値を表示しない）
#
# 2026-12-02: 全走査が 240 秒を超えて verify-all をタイムアウトさせていたため、
# ディレクトリ単位で枝刈りする os.walk へ変更した（rglob は skip 判定の前に
# キャッシュやツールチェーンへ降りてしまい、400 万ファイルを走査していた）。
set -uo pipefail
root=/home/${USER}/document/deepseek-harness/default-workspace/passkey-gateway
log="$root/docs/security-scan.log"
out=$(
	python3 - "$root" <<'PY'
import datetime
import os
import re
import stat
import sys

root = sys.argv[1]
home = os.path.expanduser('~')

# ディレクトリ名だけで降下を止める（ベンダー/キャッシュ/ツールチェーン）
skip_names = {
    '.cache', 'node_modules', '.bun', '.cargo', '.rustup', '.npm', '.npm-global', '.vscode',
    '.vscode-server', '.git', 'target', 'references', '.devin', '.gemini', '.antigravity-ide',
    '.var', 'opencode_opencoderust', 'repos', 'desktop', 'site-packages', 'uv', '.elan',
    '.gradle', '.m2', '.android', '.conda', '.pyenv', 'venv', '.venv', '__pycache__',
    'snap', '.Trash',
}
# パス前方一致で降下を止める（ホーム直下の重い保管庫・ツール保管場所）
skip_prefixes = (
    '.config/microsoft-edge', '.mozilla', '.config/BraveSoftware', '.config/google-chrome',
    '.config/chromium', '.config/Code/Cache', '.config/Code/CachedData', '.config/Code/User/History',
    'ドキュメント/作業用/opencode/', 'repos/onoderakeita/opencode/',
    '.local/share/pnpm/', '.local/share/flatpak/', '.local/share/fnm/', '.local/share/uv/',
    '.local/share/mise/', '.local/share/bun/', '.local/share/android-sdk/', '.local/share/kiri/',
    '.local/share/Trash/', '.local/share/opencode/snapshot/', '.local/share/opencode/mcp/',
    '.local/share/opencode/log/', 'go/pkg/mod/', '.android/avd/',
    # セッション/会話ログの保管庫は巨大。設定・秘密の走査対象から外す（値は別途扱わない）
    '.dsh/storages/', '.dsh/profiles/', '.dsh/logs/',
    '.dsh-agentrouter/storages/', '.dsh-agentrouter/profiles/', '.dsh-agentrouter/logs/',
)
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
binary_suffixes = {'.png', '.jpg', '.jpeg', '.gif', '.webp', '.pdf', '.zip', '.gz', '.xz', '.zst',
                   '.deb', '.rpm', '.iso', '.mp4', '.woff', '.woff2', '.ttf'}
# world-writable の除外（従来踏襲）
ww_skip = ('.nix-profile', 'ダウンロード', 'desktop', '.local/share', '.config', 'bin/')

hits = []
ww = []
skip_bytes = 512 * 1024
scanned = 0
skipped_dirs = 0


def pruned_walk(base):
    """skip に該当するディレクトリへは降りない os.walk。"""
    global skipped_dirs
    for dirpath, dirnames, filenames in os.walk(base, followlinks=False):
        rel_dir = os.path.relpath(dirpath, base)
        keep = []
        for d in dirnames:
            rel = d if rel_dir == '.' else os.path.join(rel_dir, d)
            if d in skip_names:
                skipped_dirs += 1
                continue
            if any((rel + '/').startswith(pre) for pre in skip_prefixes):
                skipped_dirs += 1
                continue
            keep.append(d)
        dirnames[:] = keep
        yield rel_dir, dirpath, filenames


for rel_dir, dirpath, filenames in pruned_walk(home):
    for name in filenames:
        path = os.path.join(dirpath, name)
        rel = name if rel_dir == '.' else os.path.join(rel_dir, name)
        try:
            st = os.lstat(path)
        except OSError:
            continue
        if stat.S_ISLNK(st.st_mode):
            continue
        # 資格情報の world-writable 判定（秘密スキャンより軽いので先に実施）
        if (st.st_mode & 0o002) and not any(rel.startswith(pre) for pre in ww_skip):
            ww.append(rel)
        if rel in allow:
            continue
        if st.st_size > skip_bytes:
            continue
        if os.path.splitext(name)[1].lower() in binary_suffixes:
            continue
        scanned += 1
        try:
            with open(path, 'rb') as fh:
                raw = fh.read(skip_bytes + 1)
        except OSError:
            continue
        if b'\x00' in raw[:4096]:
            continue
        text = raw.decode('utf-8', errors='ignore').replace('AKIAIOSFODNN7EXAMPLE', '')
        for pattern_name, rx in patterns.items():
            if rx.search(text):
                hits.append(f'{pattern_name}:{rel}')
                break

# 資格情報の権限
badperm = []
for rel in ['.config/opencode/dsh.env', '.config/opencode/.env', '.config/opencode/.envc',
            '.local/share/opencode/auth.json', '.ssh/authorized_keys', '.config/github/token.env',
            '.dsh/.credentials.yaml', '.cloudflared/config.yml', '.cloudflared/token', '.config/cloudflare/api-token',
            '.config/homeassistant/muse-token', '.config/homeassistant/muse-access.env',
            '.config/homeassistant/muse-relay.env', '.config/opencode/secrets/context7.key',
            '.config/opencode/secrets/gemini.key', '.config/opencode/secrets/jarvis-admin-token',
            '.config/opencode/secrets/logfare.key', '.config/opencode/secrets/radeon.key',
            '.config/cloudflare/pc-bridge-token', '.config/cloudflare/pc-bridge-access.env',
            '.config/cloudflare/pc-bridge-gw.env', '.config/cloudflare/pc-bridge-ntfy.env']:
    p = os.path.join(home, rel)
    if os.path.exists(p):
        m = os.lstat(p).st_mode & 0o077
        if m:
            badperm.append(rel)

ok = not hits and not ww and not badperm
ts = datetime.datetime.now().astimezone().isoformat(timespec='seconds')
print(f"{ts} {'PASS' if ok else 'FAIL'} secrets={len(hits)} world_writable={len(ww)} "
      f"bad_perms={len(badperm)} scanned={scanned} skipped_dirs={skipped_dirs}")
if not ok:
    for h in hits[:10]:
        print('  secret:', h)
    for w in ww[:10]:
        print('  world-writable:', w)
    for b in badperm[:5]:
        print('  bad-perm:', b)
    sys.exit(1)
PY
)
rc=$?
printf '%s\n' "$out" | tee -a "$log"
exit "$rc"
