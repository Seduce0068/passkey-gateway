#!/usr/bin/env python3
"""Read-only inventory for the AI environment (opencode / DSH / skills / MCP).

Writes a Markdown report under ~/.local/share/ai-env-review/.
No secrets are printed or written.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
from datetime import datetime
from pathlib import Path

HOME = Path.home()
AGENTS = HOME / ".agents"
OPENCODE = HOME / ".config/opencode"
DSH = HOME / ".dsh"
DSH_AR = HOME / ".dsh-agentrouter"
OUT = HOME / ".local/share/ai-env-review"

SKILL_PATHS = [
    AGENTS / "skills",
    OPENCODE / "skills",
    HOME / ".claude/skills",
]
ANTIGRAVITY = HOME / ".gemini/config/skills"
PROJECT_AGENTS = [
    Path("/home/<user>/ドキュメント/作業用/userscript/userscript/AGENTS.md"),
    Path("/home/<user>/ドキュメント/作業用/Policy_discussion_casualconversation/AGENTS.md"),
]

warnings: list[str] = []


def run(cmd: list[str], timeout: int = 60):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)


def first_line(cmd: list[str]) -> str:
    try:
        p = run(cmd, timeout=30)
        text = (p.stdout or p.stderr).strip()
        return text.splitlines()[0] if text else "missing"
    except Exception:
        return "missing"


def size(path: Path) -> tuple[int, int]:
    text = path.read_text(errors="replace")
    return len(text.splitlines()), len(text.encode())


def skill_ids(path: Path) -> set[str]:
    if not path.is_dir():
        return set()
    return {
        p.name
        for p in path.iterdir()
        if p.is_dir() and (p / "SKILL.md").is_file()
    }


def count_files(path: Path, pattern: str) -> int:
    if not path.is_dir():
        return 0
    return len(list(path.glob(pattern)))


def main() -> int:
    now = datetime.now().astimezone()
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"{now.strftime('%Y-%m')}.md"

    versions = {
        "opencode": first_line(["opencode", "--version"]),
        "dsh": first_line(["dsh", "--version"]),
        "node": first_line(["node", "--version"]),
        "python": first_line(["python3", "--version"]),
    }

    agents_sizes = {}
    for p in [AGENTS / "AGENTS.md", OPENCODE / "AGENTS.md"] + PROJECT_AGENTS:
        if p.exists():
            agents_sizes[str(p)] = size(p)

    for p, (lines, nbytes) in agents_sizes.items():
        if lines > 200 or nbytes > 15360:
            warnings.append(f"AGENTS.md が目安超過: {p} ({lines} 行 / {nbytes} B)")

    skills = {str(p): skill_ids(p) for p in SKILL_PATHS}
    all_ids: dict[str, list[str]] = {}
    for base, ids in skills.items():
        for skill_id in ids:
            all_ids.setdefault(skill_id, []).append(base)
    overlaps = {k: v for k, v in all_ids.items() if len(v) > 1}
    legacy: dict[str, list[str]] = {}
    for skill_id, bases in overlaps.items():
        canonical = AGENTS / "skills" / skill_id
        others = []
        for base in bases:
            if Path(base) == AGENTS / "skills":
                continue
            p = Path(base) / skill_id
            if p.is_symlink() and p.resolve() == canonical.resolve():
                continue
            others.append(base)
        if others:
            legacy[skill_id] = others
    if legacy:
        warnings.append(f"旧パスのスキル複製: {len(legacy)} 件")

    symlinks = list(ANTIGRAVITY.glob("*")) if ANTIGRAVITY.is_dir() else []
    broken_links = [p for p in symlinks if p.is_symlink() and not p.exists()]
    if broken_links:
        warnings.append(f"壊れたスキル symlink: {len(broken_links)} 件")

    # Portability heuristic: skills that mention a specific harness.
    # A hit is not a defect; it marks an asset that may need an adapter on migration.
    harness_names = ("opencode", "dsh", "deepseek harness", "gemini", "antigravity", "muse")
    canonical_skill_files = list((AGENTS / "skills").glob("*/SKILL.md"))
    harness_bound = []
    for p in canonical_skill_files:
        text = p.read_text(errors="replace").lower()
        hits = [name for name in harness_names if name in text]
        if hits:
            harness_bound.append((p.parent.name, hits))
    references_count = count_files(AGENTS / "references", "*.md")
    profile_count = count_files(AGENTS / "profile", "*.md")

    try:
        registry = json.loads((AGENTS / "mcp.json").read_text())
        mcp_count = len(registry.get("servers", registry))
    except Exception:
        mcp_count = -1
        warnings.append("mcp.json を読めない")

    dsh_rc = None
    dsh_servers = None
    try:
        p = run(["dsh", "--profile", "web", "--dump-config"], timeout=120)
        dsh_rc = p.returncode
        dsh_servers = (p.stdout + p.stderr).count("serverName:")
        if dsh_rc != 0:
            warnings.append("dsh --dump-config が失敗")
    except Exception:
        warnings.append("dsh --dump-config がタイムアウト/実行不可")

    opencode_rc = None
    try:
        p = run(["opencode", "mcp", "list"], timeout=60)
        opencode_rc = p.returncode
        if opencode_rc != 0:
            warnings.append("opencode mcp list が失敗")
    except Exception:
        warnings.append("opencode mcp list がタイムアウト/実行不可")

    unpinned = []
    for p in [OPENCODE / "opencode.jsonc", DSH / "profiles/web/cordis.patch.yml", AGENTS / "mcp.json"]:
        if p.exists() and "@latest" in p.read_text(errors="replace"):
            unpinned.append(str(p))
    if unpinned:
        warnings.append(f"@latest の未固定参照: {len(unpinned)} ファイル")

    broken_refs = []
    settings = AGENTS / "AGENTS.md"
    if settings.exists():
        for ref in set(re.findall(r"references/[a-z0-9-]+\.md", settings.read_text(errors="replace"))):
            if not (AGENTS / ref).is_file():
                broken_refs.append(ref)
    if broken_refs:
        warnings.append(f"AGENTS.md の参照切れ: {len(broken_refs)} 件")

    backups = 0
    for base in [AGENTS, OPENCODE, DSH, DSH_AR]:
        if base.is_dir():
            backups += len(list(base.rglob("*.bak*")))
    if backups:
        warnings.append(f"バックアップ/一時ファイル: {backups} 件")

    plugins_dir = OPENCODE / "plugin" if (OPENCODE / "plugin").is_dir() else OPENCODE / "plugins"
    plugins = sorted(p.name for p in plugins_dir.iterdir()) if plugins_dir.is_dir() else []

    commands = count_files(OPENCODE / "commands", "*.md")
    agents = count_files(OPENCODE / "agents", "*.md")

    lines = [
        f"# AI environment inventory {now.strftime('%Y-%m')}",
        "",
        f"Generated: {now.isoformat()}",
        "",
        "## Versions",
        "",
        "| Tool | Version |",
        "| --- | --- |",
    ]
    for k, v in versions.items():
        lines.append(f"| {k} | {v} |")
    lines += ["", "## Context budget", "", "| File | Lines | Bytes |", "| --- | --- | --- |"]
    for p, (nlines, nbytes) in agents_sizes.items():
        lines.append(f"| {p} | {nlines} | {nbytes} |")
    lines += ["", "## Skills", "", f"- paths: {len(skills)}", f"- unique IDs: {len(all_ids)}", f"- legacy copies: {len(legacy)}"]
    for skill_id, bases in sorted(legacy.items()):
        lines.append(f"  - `{skill_id}`: {', '.join(bases)}")
    lines += ["", f"- Antigravity entries: {len(symlinks)}", f"- broken symlinks: {len(broken_links)}"]
    lines += [
        "",
        "## Portability",
        "",
        f"- canonical skills: {len(canonical_skill_files)}",
        f"- skills mentioning a harness: {len(harness_bound)} (heuristic; add an adapter on migration)",
        f"- references: {references_count} files",
        f"- profile docs: {profile_count} files",
        f"- legacy skill copies: {len(legacy)}",
    ]
    for skill_id, hits in sorted(harness_bound):
        lines.append(f"  - `{skill_id}`: {', '.join(hits)}")
    lines += ["", "## MCP", "", f"- registry servers: {mcp_count}", f"- dsh web servers: {dsh_servers} (rc={dsh_rc})", f"- opencode mcp list rc: {opencode_rc}"]
    lines += ["", "## Plugins / commands / agents", "", f"- plugins: {len(plugins)}"]
    for name in plugins:
        lines.append(f"  - {name}")
    lines += [f"- commands: {commands}", f"- agents: {agents}"]
    lines += ["", "## Drift / anti-patterns", ""]
    if warnings:
        for w in warnings:
            lines.append(f"- WARN: {w}")
    else:
        lines.append("- none")
    lines += [
        "",
        "## Quarterly scorecard (starter set; replace with the Dimension Brief)",
        "",
        "| Dimension | Score 1-5 | Evidence |",
        "| --- | --- | --- |",
        "| 快適さ |  |  |",
        "| 美しさ |  |  |",
        "| 整頓性 |  |  |",
        "| 効率性 |  |  |",
        "| 機能性 |  |  |",
        "| プラグイン |  |  |",
        "| 設定 |  |  |",
        "| 品質 |  |  |",
        "| 公式ベストプラクティス |  |  |",
        "| コミュニティ |  |  |",
        "| 乖離 / アンチパターン |  |  |",
        "| 可搬性（ハーネス非依存） |  |  |",
        "| 脱出性（移行・復元） |  |  |",
        "",
    ]
    path.write_text("\n".join(lines))
    print(f"report: {path}")
    print(f"warnings: {len(warnings)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
