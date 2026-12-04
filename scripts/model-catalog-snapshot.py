#!/usr/bin/env python3
"""Snapshot the opencode model catalog and report changes.

Read-only. Writes under ~/.local/share/ai-env-review/models/.
The digest highlights free / flash / preview / trial / unlimited models,
which are the usual signals for temporary campaigns.

No secrets are read or written. Judgment is left to the weekly Triage.
"""
from __future__ import annotations

import subprocess
import sys
from collections import Counter
from datetime import datetime
from pathlib import Path

OUT = Path.home() / ".local/share/ai-env-review/models"
HIGHLIGHT = (
    "free",
    "flash",
    "preview",
    "trial",
    "unlimited",
    "beta",
    "experimental",
)
KEEP = 30


def run_models() -> list[str]:
    p = subprocess.run(
        ["opencode", "models"],
        capture_output=True,
        text=True,
        timeout=120,
    )
    if p.returncode != 0:
        detail = (p.stderr or p.stdout).strip().splitlines()
        raise SystemExit(f"opencode models failed: {detail[-1] if detail else 'unknown error'}")
    return sorted({line.strip() for line in p.stdout.splitlines() if line.strip()})


def provider(model: str) -> str:
    return model.split("/", 1)[0] if "/" in model else "(none)"


def is_highlight(model: str) -> bool:
    low = model.lower()
    return any(word in low for word in HIGHLIGHT)


def diff_lines(added: list[str], removed: list[str]) -> list[str]:
    lines: list[str] = []
    for label, items in (("追加", added), ("削除", removed)):
        lines.append(f"### {label}（{len(items)}）")
        lines.append("")
        if not items:
            lines.append("- なし")
            lines.append("")
            continue
        for model in items:
            mark = " **campaign?**" if is_highlight(model) else ""
            lines.append(f"- `{model}`{mark}")
        lines.append("")
    return lines


def main() -> int:
    now = datetime.now().astimezone()
    OUT.mkdir(parents=True, exist_ok=True)
    snapshots = sorted(OUT.glob("*.txt"))
    current = run_models()

    previous: set[str] = set()
    prev_path = snapshots[-1] if snapshots else None
    if prev_path:
        previous = set(prev_path.read_text(encoding="utf-8").splitlines())

    current_set = set(current)
    added = sorted(current_set - previous)
    removed = sorted(previous - current_set)

    stamp = now.strftime("%Y-%m-%d-%H%M%S")
    current_path = OUT / f"{stamp}.txt"
    current_path.write_text("\n".join(current) + "\n", encoding="utf-8")

    by_provider = Counter(provider(m) for m in added)
    lines = [
        f"# モデルカタログ差分 {stamp}",
        "",
        f"Generated: {now.isoformat()}",
        "",
        f"- 現在: {len(current)} モデル",
        f"- 前回: {len(previous)} モデル（{prev_path.name if prev_path else 'なし'}）",
        f"- 追加: {len(added)} / 削除: {len(removed)}",
        "",
    ]
    if by_provider:
        lines.extend(
            [
                "## 追加のプロバイダ別",
                "",
                *[f"- `{name}`: {count}" for name, count in by_provider.most_common()],
                "",
            ]
        )
    lines.extend(diff_lines(added, removed))

    highlighted = [m for m in current if is_highlight(m)]
    lines.extend(
        [
            "## キャンペーン候補（現在のカタログ）",
            "",
            *[f"- `{m}`" for m in highlighted],
            "",
            "## 次の確認",
            "",
            "- 公式 changelog / pricing / quota ページで期間・制限・データ利用を確認する。",
            "- 低リスクのバルク作業でだけ試し、latency / 品質 / 失敗率を測る。",
            "- 終了日をカレンダーに入れ、既定モデルへ戻す。",
            "",
        ]
    )

    digest = OUT / f"{stamp}-diff.md"
    digest.write_text("\n".join(lines), encoding="utf-8")

    # Keep the newest snapshots and digests only.
    for old in sorted(OUT.glob("*"))[:-KEEP * 2]:
        old.unlink(missing_ok=True)

    print(f"snapshot: {current_path}")
    print(f"digest:   {digest}")
    print(f"added={len(added)} removed={len(removed)} highlighted={len(highlighted)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
