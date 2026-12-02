#!/usr/bin/env python3
"""個人GitHubリポジトリ全体のレビュー（読み取り専用）。

- リポジトリメタデータ / README・LICENSE・CI・テスト・lockfile
- publicリポジトリの危険なGitHub Actions / secret-scanning・dependabotアラート
- ローカルcloneの状態（未コミット・未push・追跡秘匿ファイル）
出力: docs/github-personal-repo-review-<date>.md
"""
import base64
import datetime
import json
import os
import pathlib
import re
import subprocess
import sys
import urllib.error
import urllib.request

ROOT = pathlib.Path('/home/<user>/document/deepseek-harness/default-workspace/passkey-gateway')
ENV = pathlib.Path('/home/<user>/.config/opencode/dsh.env')
OUT = ROOT / 'docs' / f'github-personal-repo-review-{datetime.date.today().isoformat()}.md'

def token():
    for line in ENV.read_text().splitlines():
        if line.startswith('GITHUB_MCP_TOKEN='):
            return line.split('=', 1)[1].strip()
    raise SystemExit('GITHUB_MCP_TOKEN not found')

TOKEN = token()

def api(path, raw=False):
    req = urllib.request.Request(f'https://api.github.com{path}')
    req.add_header('Authorization', f'Bearer {TOKEN}')
    req.add_header('Accept', 'application/vnd.github+json')
    req.add_header('User-Agent', 'dsh-repo-review')
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            data = r.read()
            return r.status, (data if raw else json.loads(data or b'null'))
    except urllib.error.HTTPError as e:
        return e.code, None
    except Exception as e:  # noqa: BLE001
        return 0, None

def git(path, *args):
    try:
        return subprocess.run(['git', '-C', str(path), *args], capture_output=True, text=True, timeout=15).stdout.strip()
    except Exception:  # noqa: BLE001
        return ''

# --- ローカル個人cloneの索引（inventoryと同じ探索） ---
locals_ = {}
seen = set()
for base in ['/home/<user>', '/home/<user>/ドキュメント/作業用', '/home/<user>/ドキュメント/作業用/rustscript',
             '/home/<user>/ドキュメント/作業用/userscript', '/home/<user>/ドキュメント/作業用/jarvis',
             '/home/<user>/ドキュメント/作業用/opencode_opencoderust/opencoderust',
             '/home/<user>/.config', '/home/<user>/.openclaw', '/home/<user>/.codex',
             '/home/<user>/repos/onoderakeita']:
    b = pathlib.Path(base)
    if not b.exists():
        continue
    for p in list(b.iterdir()) + list(b.glob('*/*')):
        if (p / '.git').exists():
            real = p.resolve()
            if real in seen:
                continue
            seen.add(real)
            url = git(p, 'remote', 'get-url', 'origin')
            m = re.search(r'github\.com[:/]([^/]+/[^/.]+)', url)
            if m:
                locals_.setdefault(m.group(1), p)

# --- リポジトリ一覧 ---
st, repos = api('/user/repos?per_page=100&affiliation=owner&sort=updated')
if st != 200:
    raise SystemExit(f'list repos failed: {st}')
personal = [r for r in repos if r['owner']['login'] == 'onoderakeita']

def strip_yaml_comments(text):
    out = []
    for line in text.splitlines():
        if line.lstrip().startswith('#'):
            continue
        idx = line.find(' #')
        if idx != -1:
            line = line[:idx]
        out.append(line)
    return '\n'.join(out)

RISKY_PATTERNS = [
    ('pull_request_target', re.compile(r'pull_request_target')),
    ('write-all permissions', re.compile(r'permissions:\s*write-all')),
    ('action pinned to branch', re.compile(r'uses:\s*[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+@(master|main|HEAD)\b')),
    ('curl pipe shell', re.compile(r'curl[^\n]*\|\s*(ba)?sh')),
    ('github.event.*title interpolation', re.compile(r'\$\{\{\s*github\.event\.[^}]*title[^}]*\}\}')),
]
PRT_SECRETS = re.compile(r'(pull_request_target[\s\S]{0,4000}?secrets\.)|(secrets\.[\s\S]{0,4000}?pull_request_target)')
SENSITIVE = re.compile(r'(^|/)(\.env(\..+)?|\.npmrc|\.pypirc|\.netrc|id_(rsa|ed25519|ecdsa)|.*\.(pem|key|p12|pfx)|.*\.(token|secret))$', re.I)
SECRET_VALUE = re.compile(r'(ghp_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9]{24,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----)')

rows = []
for r in personal:
    full = r['full_name']
    row = {
        'name': full, 'private': r['private'], 'fork': r['fork'], 'archived': r['archived'],
        'default': r['default_branch'], 'pushed': r['pushed_at'][:10], 'created': r['created_at'][:10],
        'size_kb': r['size'], 'language': r['language'], 'issues': r['open_issues_count'],
        'description': r['description'], 'license': (r.get('license') or {}).get('spdx_id'),
        'readme': False, 'license_file': False, 'gitignore': False, 'ci': [], 'tests': 0,
        'lockfiles': [], 'protection': None, 'secret_alerts': None, 'dependabot': None,
        'parent': (r.get('parent') or {}).get('full_name'), 'risky': [], 'risky_high': [],
        'local': None, 'dirty': 0, 'ahead': 0, 'tracked_sensitive': [],
        'tracked_secret_values': [], 'branches': None,
    }
    # fork parent (list response may omit it)
    if r['fork'] and not row['parent']:
        s2, detail = api(f'/repos/{full}')
        if s2 == 200 and detail:
            row['parent'] = (detail.get('parent') or {}).get('full_name')
    # root contents
    s, cont = api(f'/repos/{full}/contents/')
    names = set()
    if s == 200 and isinstance(cont, list):
        for c in cont:
            names.add(c['name'].lower())
        row['readme'] = any(n.startswith('readme') for n in names)
        row['license_file'] = any(n.startswith(('license', 'licence', 'copying')) for n in names)
        row['gitignore'] = '.gitignore' in names
    # tree (workflows/tests/lockfiles)
    s, tree = api(f'/repos/{full}/git/trees/{r["default_branch"]}?recursive=1')
    paths = []
    if s == 200 and tree:
        paths = [t['path'] for t in tree.get('tree', []) if t['type'] == 'blob']
    code_exts = ('.rs', '.ts', '.tsx', '.js', '.jsx', '.py', '.go', '.sh', '.c', '.cpp', '.java', '.kt', '.toml')
    row['code_files'] = sum(1 for p in paths if p.lower().endswith(code_exts))
    row['docs_only'] = row['code_files'] == 0
    row['ci'] = [p for p in paths if p.startswith('.github/workflows/') and p.endswith(('.yml', '.yaml'))]
    row['tests'] = sum(1 for p in paths if re.search(r'(^|/)(tests?|__tests__)/|(_test\.|\.test\.|_spec\.)', p, re.I))
    row['lockfiles'] = [p for p in paths if re.search(r'(^|/)(Cargo\.lock|package-lock\.json|pnpm-lock\.yaml|yarn\.lock|poetry\.lock|Pipfile\.lock|go\.sum)$', p)]
    # branches count
    s, brs = api(f'/repos/{full}/branches?per_page=100')
    row['branches'] = len(brs) if s == 200 and isinstance(brs, list) else None
    # protection (public repos matter)
    if not r['private']:
        s, prot = api(f'/repos/{full}/branches/{r["default_branch"]}/protection')
        row['protection'] = 'enabled' if s == 200 else ('none' if s == 404 else f'unknown({s})')
    # alerts
    s, alerts = api(f'/repos/{full}/secret-scanning/alerts?per_page=100')
    if s == 200 and isinstance(alerts, list):
        open_alerts = [a for a in alerts if a.get('state') == 'open']
        row['secret_alerts'] = len(open_alerts)
        row['secret_types'] = sorted({a.get('secret_type', '?') for a in open_alerts})
    else:
        row['secret_alerts'] = None
        row['secret_types'] = []
        if s not in (403, 404):
            row['alerts_unavailable'] = True
    s, db = api(f'/repos/{full}/dependabot/alerts?per_page=100&state=open')
    row['dependabot'] = len(db) if s == 200 and isinstance(db, list) else (None if s in (403, 404) else f'err({s})')
    # workflow content scan
    for wf in row['ci']:
        s, c = api(f'/repos/{full}/contents/{urllib.parse.quote(wf)}')
        if s == 200 and isinstance(c, dict) and c.get('content'):
            try:
                text = strip_yaml_comments(base64.b64decode(c['content']).decode('utf-8', 'ignore'))
            except Exception:  # noqa: BLE001
                continue
            prt = 'pull_request_target' in text
            has_secrets = 'secrets.' in text
            if prt and has_secrets:
                row['risky_high'].append(f'{wf}: pull_request_target + secrets')
            for label, rx in RISKY_PATTERNS:
                if label == 'pull_request_target':
                    if not prt:
                        continue
                    if not has_secrets:
                        row['risky'].append(f'{wf}: pull_request_target（secrets未使用）')
                        continue
                if rx.search(text):
                    row['risky'].append(f'{wf}: {label}')
    # local clone
    lp = locals_.get(full)
    if lp:
        row['local'] = str(lp).replace('/home/<user>/', '')
        row['dirty'] = len(git(lp, 'status', '--porcelain').splitlines())
        a = git(lp, 'rev-list', '--count', '@{u}..HEAD')
        row['ahead'] = int(a) if a.isdigit() else -1
        tracked = git(lp, 'ls-files').splitlines()
        if not row['fork']:
            row['tracked_sensitive'] = [f for f in tracked if SENSITIVE.search(f)][:5]
        for f in ([] if row['fork'] else tracked):
            fp = lp / f
            if not fp.is_file() or fp.stat().st_size > 512 * 1024:
                continue
            try:
                text = fp.read_text(errors='ignore')
            except Exception:  # noqa: BLE001
                continue
            m = SECRET_VALUE.search(text)
            if m:
                row['tracked_secret_values'].append((f, m.group(0)[:6] + '...'))
                if len(row['tracked_secret_values']) >= 3:
                    break
    rows.append(row)

# --- レポート ---
now = datetime.datetime.now().strftime('%Y-%m-%d %H:%M')
lines = [f'# 個人GitHubリポジトリ レビュー（{now}）\n',
         f'- 対象: **{len(rows)}リポジトリ**（onoderakeita所有）',
         f'- public: {sum(1 for r in rows if not r["private"])}件 / private: {sum(1 for r in rows if r["private"])}件',
         f'- fork: {sum(1 for r in rows if r["fork"])}件 / archived: {sum(1 for r in rows if r["archived"])}件',
         '']

def sec(title, items):
    lines.append(f'## {title}\n')
    if items:
        lines.extend(items)
    else:
        lines.append('- なし')
    lines.append('')

# P0: secrets / risky workflows
p0 = []
for r in rows:
    if r['fork']:
        continue
    if r['tracked_secret_values']:
        p0.append(f"- **{r['name']}**: 追跡ファイルに秘密値の疑い → {', '.join(f'`{f}`' for f, _ in r['tracked_secret_values'])}")
    if r['secret_alerts']:
        types = f"（{', '.join(r.get('secret_types', []))}）" if r.get('secret_types') else ''
        p0.append(f"- **{r['name']}**: secret-scanningアラート {r['secret_alerts']}件{types}")
    if r['risky_high']:
        p0.extend(f"- **{r['name']}**: 高危険workflow → {x}" for x in r['risky_high'])


sec('1. P0 セキュリティ（要確認）', p0)

# 参考: 秘匿系ファイル名だが実値なし（サンプル/設定）
refs = []
for r in rows:
    if r['tracked_sensitive'] and not r['tracked_secret_values']:
        refs.append(f"- {r['name']}: {', '.join(f'`{x}`' for x in r['tracked_sensitive'])}（サンプル/設定の可能性・実値検出なし）")
if refs:
    lines.append('## 1.1 参考（実値なし）\n')
    lines.extend(refs)
    lines.append('')

# P1: hygiene
p1 = []
for r in rows:
    if r['fork']:
        continue
    issues = []
    if not r['readme']:
        issues.append('READMEなし')
    if not r['private'] and r['protection'] == 'none':
        issues.append('publicでブランチ保護なし')
    if not r['ci'] and not r['docs_only']:
        issues.append('CIなし')
    if not r['lockfiles'] and r['language'] in ('Rust', 'TypeScript', 'JavaScript') and not r['docs_only']:
        issues.append('lockfileなし')
    if r['dependabot'] not in (None, 0):
        issues.append(f'dependabotアラート{r["dependabot"]}件')
    if r['ahead'] and r['ahead'] > 0:
        issues.append(f'未push {r["ahead"]}')
    if r['dirty']:
        issues.append(f'未コミット {r["dirty"]}')
    if issues:
        p1.append(f"- **{r['name']}**: {' / '.join(issues)}")
sec('2. P1 品質・衛生', p1)

# P2: stale / docs
stale, nodesc, nolic = [], [], []
for r in rows:
    if r['fork']:
        continue
    days = (datetime.date.today() - datetime.date.fromisoformat(r['pushed'])).days
    if days > 180:
        stale.append(f"{r['name']}（{days}日前）")
    if not r['description']:
        nodesc.append(r['name'])
    if not r['license_file']:
        nolic.append(r['name'])
p2 = []
if stale: p2.append('- 長期更新なし（180日超）: ' + ', '.join(stale))
if nodesc: p2.append('- description未設定: ' + ', '.join(nodesc))
if nolic: p2.append('- LICENSEなし（private含む）: ' + ', '.join(nolic))
sec('3. P2 ドキュメント・鮮度', p2)

# publicリポジトリのリスクまとめ
pub = [r for r in rows if not r['private']]
if pub:
    lines.append('## 3.2 publicリポジトリのリスク\n')
    lines.append('| リポジトリ | fork | サイズ | secretアラート | ブランチ保護 | 備考 |')
    lines.append('|---|---|---|---|---|---|')
    for r in sorted(pub, key=lambda x: x['name']):
        note = []
        if r['fork']: note.append(f'上流: {r["parent"] or "不明"}')
        if r['risky_high']: note.append('高危険workflow')
        if r['size_kb'] > 200000: note.append('大容量fork')
        lines.append(f"| {r['name']} | {'fork' if r['fork'] else '-'} | {r['size_kb']}KB | "
                     f"{r['secret_alerts'] if r['secret_alerts'] is not None else '-'} | {r['protection'] or '-'} | {' / '.join(note) or '-'} |")
    lines.append('')
    lines.append('- public forkは上流コードをそのまま公開するため、上流のシークレットスキャン検知が引き継がれる（実害は上流判断）')
    lines.append('- 所有リポジトリ（例: workflows）はブランチ保護とActions権限の見直しを推奨')
    lines.append('')

# informational: fork-derived findings
fork_hits = []
for r in rows:
    if not r['fork']:
        continue
    if r['secret_alerts']:
        types = f"（{', '.join(r.get('secret_types', []))}）" if r.get('secret_types') else ''
        fork_hits.append(f"- {r['name']} ← {r['parent'] or '上流'}: secret-scanning {r['secret_alerts']}件{types}（上流コード。テスト用フィクスチャの可能性）")
    for x in r['risky_high']:
        fork_hits.append(f"- {r['name']} ← {r['parent'] or '上流'}: 高危険workflow {x}")
if fork_hits:
    lines.append('## 1.1 情報: fork由来の検知（対応は上流判断）\n')
    lines.extend(fork_hits)
    lines.append('')

# fork summary
forks = [r for r in rows if r['fork']]
if forks:
    lines.append('## 3.1 forkの状態（上流由来）\n')
    for r in forks:
        lines.append(f"- {r['name']} ← {r['parent']}（default: {r['default']}, 最終push {r['pushed']}"
                     + (f", local: {r['local']}" if r['local'] else '') + '）')
    lines.append('')

# notices: low-risk workflow findings (owned repos only)
notice = []
for r in rows:
    if r['fork'] or r['private']:
        continue
    for x in r['risky']:
        notice.append(f"- {r['name']}: {x}（secrets未使用・低リスク）")
if notice:
    lines.append('## 4. 注意事項（低リスク）\n')
    lines.extend(notice)
    lines.append('')

# per repo table
lines.append('## 4. リポジトリ別一覧\n')
lines.append('| リポジトリ | 公開 | fork | 最終push | サイズ | README | LICENSE | CI | テスト | local | 状態 |')
lines.append('|---|---|---|---|---|---|---|---|---|---|---|')
for r in sorted(rows, key=lambda x: x['name']):
    state = []
    if r['archived']: state.append('archived')
    if r['dirty']: state.append(f'dirty{r["dirty"]}')
    if r['ahead'] and r['ahead'] > 0: state.append(f'ahead{r["ahead"]}')
    if r['risky'] and not r['private']: state.append('risky-wf')
    lines.append(
        f"| {r['name']} | {'private' if r['private'] else '**public**'} | {'fork' if r['fork'] else ''} | "
        f"{r['pushed']} | {r['size_kb']}KB | {'✓' if r['readme'] else '✗'} | {'✓' if r['license_file'] else '✗'} | "
        f"{len(r['ci'])} | {r['tests']} | {'✓' if r['local'] else '-'} | {' '.join(state) or 'ok'} |")
lines.append('')
lines.append('## 5. 注記')
lines.append('- secret-scanning / dependabot アラートAPIはトークン権限により `None`（未取得）の場合がある')
lines.append('- `risky-wf` はGitHub Actionsの静的パターン検出（誤検知を含む）')
lines.append('- ローカルcloneの状態はreview時点')

OUT.write_text('\n'.join(lines) + '\n', encoding='utf-8')
print(f'report: {OUT}')
print(f'repos={len(rows)} p0={len(p0)} p1={len(p1)} p2={len(p2)}')
