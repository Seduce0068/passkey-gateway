#!/usr/bin/env python3
"""GitHub security-advisories JSONをstdinから読み、pinned版が未修正なら該当を列挙"""
import json, re, sys
pv = sys.argv[1] if len(sys.argv) > 1 else ''
def nums(v):
    m = re.findall(r'\d+', v or '')
    return tuple(int(x) for x in m[:3]) if m else ()
try:
    data = json.load(sys.stdin)
except Exception:
    print('取得失敗'); raise SystemExit(0)
flag = []
for a in data if isinstance(data, list) else []:
    for vuln in a.get('vulnerabilities', []):
        patched = vuln.get('patched_versions', '')
        for pv2 in re.findall(r'\d+\.\d+\.\d+', patched):
            if nums(pv) and nums(pv) < nums(pv2):
                flag.append(f"{a.get('ghsa_id')}:{a.get('severity')}(patched {pv2})")
                break
print(','.join(flag[:4]) if flag else 'none')
