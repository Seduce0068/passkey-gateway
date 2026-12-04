#!/usr/bin/env python3
"""Collect weekly AI-environment signals (releases and issues) via gh.

Read-only. Writes a Markdown digest under ~/.local/share/ai-env-review/signals/.
No secrets are printed or written. Judgment is left to the weekly Triage.
"""
from __future__ import annotations

import json
import subprocess
import sys
from datetime import datetime
from pathlib import Path

OUT = Path.home() / ".local/share/ai-env-review/signals"
REPOS = [
    "sst/opencode",
    "deepseek-ai/deepseek-harness",
    "modelcontextprotocol/modelcontextprotocol",
]
ISSUE_QUERIES = [
    ("sst/opencode", "best practice"),
    ("sst/opencode", "anti-pattern"),
    ("modelcontextprotocol/modelcontextprotocol", "best practice"),
]


def run(cmd: list[str], timeout: int = 60):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)


def gh_json(args: list[str]):
    p = run(["gh"] + args, timeout=60)
    if p.returncode != 0:
        return None, (p.stderr or p.stdout).strip()[:200]
    try:
        return json.loads(p.stdout or "[]"), None
    except Exception as exc:
        return None, type(exc).__name__


def main() -> int:
    now = datetime.now().astimezone()
    year, week, _ = now.isocalendar()
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"{year}-W{week:02d}.md"

    lines = [
        f"# Weekly AI environment signals {year}-W{week:02d}",
        "",
        f"Generated: {now.isoformat()}",
        "",
        "## Releases",
        "",
    ]

    for repo in REPOS:
        data, err = gh_json(
            ["release", "list", "-R", repo, "--limit", "5", "--json", "tagName,name,publishedAt,isPrerelease"]
        )
        lines.append(f"### {repo}")
        lines.append("")
        if err:
            lines.append(f"- ERROR: {err}")
        elif not data:
            lines.append("- no releases")
        else:
            for rel in data:
                pre = " (pre-release)" if rel.get("isPrerelease") else ""
                lines.append(
                    f"- `{rel.get('tagName')}` {rel.get('publishedAt', '')[:10]}{pre} — {rel.get('name') or ''}"
                )
        lines.append("")

    lines += ["## Issues / Discussions", ""]
    for repo, query in ISSUE_QUERIES:
        data, err = gh_json(
            ["issue", "list", "-R", repo, "--search", query, "--limit", "3", "--json", "title,url,updatedAt"]
        )
        lines.append(f"### {repo} — {query}")
        lines.append("")
        if err:
            if "disabled issues" in err:
                lines.append("- issues disabled")
            else:
                lines.append(f"- ERROR: {err}")
        elif not data:
            lines.append("- no results")
        else:
            for item in data:
                lines.append(f"- {item.get('title')} — {item.get('url')} ({item.get('updatedAt', '')[:10]})")
        lines.append("")

    lines += ["## Model catalog diff", ""]
    snapshot = Path(__file__).with_name("model-catalog-snapshot.py")
    try:
        p = run([sys.executable, str(snapshot)], timeout=180)
        output = (p.stdout or "").strip().splitlines()
        if output:
            lines.extend(f"- {line}" for line in output[-4:])
        if p.returncode != 0:
            detail = (p.stderr or p.stdout).strip().splitlines()
            lines.append(f"- ERROR: {detail[-1] if detail else p.returncode}")
    except Exception as exc:  # best-effort; the weekly scan must still finish
        lines.append(f"- ERROR: {type(exc).__name__}")
    lines.append("")

    lines += [
        "## Triage",
        "",
        "- [ ] 公式の変更を確認した",
        "- [ ] コミュニティの主張を一次情報で裏付けした",
        "- [ ] 0〜3 件に絞り、`docs/ai-env-improvement-log.md` に記録した",
        "- [ ] 週次では採用を決めず、watch / test / reject のいずれかにした",
        "- [ ] セキュリティ・認証・決済・データ破壊はセキュリティレビューへ回した",
        "- [ ] キャンペーン枠は低リスク作業だけに限定し、終了日を決めた",
        "",
    ]
    path.write_text("\n".join(lines))
    print(f"signal digest: {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
