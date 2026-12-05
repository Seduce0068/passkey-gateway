//! Read-only inventory of skills, MCP servers, and versions.
//!
//! Port of `scripts/ai-env-inventory.py`. Never prints secrets: only counts,
//! paths, and exit codes reach the report.

use crate::cmd;
use crate::json;
use crate::paths::Paths;
use crate::time;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const HARNESS_NAMES: [&str; 6] = [
    "opencode",
    "dsh",
    "deepseek harness",
    "gemini",
    "antigravity",
    "muse",
];

const AGENTS_LINE_LIMIT: usize = 200;
const AGENTS_BYTE_LIMIT: usize = 15_360;

#[derive(Debug)]
pub struct Report {
    pub report_path: PathBuf,
    pub skills: usize,
    pub mcp_servers: usize,
    pub warnings: usize,
}

pub fn run(paths: &Paths) -> Result<Report, String> {
    let out = paths.out_rs();
    fs::create_dir_all(&out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let now = time::now_rfc3339();
    let report_path = out.join(format!("{}.md", now.get(0..7).unwrap_or("unknown")));

    let mut warnings: Vec<String> = Vec::new();

    let versions = [
        ("opencode", first_line("opencode", &["--version"])),
        ("dsh", first_line("dsh", &["--version"])),
        ("node", first_line("node", &["--version"])),
        ("python", first_line("python3", &["--version"])),
    ];

    // AGENTS.md size guard.
    let mut agents_rows: Vec<(PathBuf, usize, usize)> = Vec::new();
    let mut agents_paths = vec![paths.agents().join("AGENTS.md")];
    agents_paths.extend(paths.project_agents());
    for path in agents_paths {
        if !path.is_file() {
            continue;
        }
        let Ok(text) = fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&text);
        let lines = text.lines().count();
        let bytes = text.len();
        if lines > AGENTS_LINE_LIMIT || bytes > AGENTS_BYTE_LIMIT {
            warnings.push(format!(
                "AGENTS.md が目安超過: {} ({} 行 / {} B)",
                path.display(),
                lines,
                bytes
            ));
        }
        agents_rows.push((path, lines, bytes));
    }

    // Skills and legacy duplicates.
    let mut by_id: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for base in paths.skill_paths() {
        for id in skill_ids(&base) {
            by_id.entry(id).or_default().push(base.clone());
        }
    }
    let total_skills: usize = by_id.values().map(|v| v.len()).sum();
    let mut legacy = 0usize;
    for (id, bases) in &by_id {
        if bases.len() < 2 {
            continue;
        }
        let canonical = paths.agents().join("skills").join(id);
        let others: Vec<&PathBuf> = bases
            .iter()
            .filter(|base| **base != paths.agents().join("skills"))
            .filter(|base| {
                let path = base.join(id);
                let is_link = fs::symlink_metadata(&path)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false);
                if !is_link {
                    return true;
                }
                match (path.canonicalize(), canonical.canonicalize()) {
                    (Ok(a), Ok(b)) => a != b,
                    _ => true,
                }
            })
            .collect();
        if !others.is_empty() {
            legacy += 1;
        }
    }
    if legacy > 0 {
        warnings.push(format!("旧パスのスキル複製: {legacy} 件"));
    }

    // Broken symlinks under the Antigravity skill directory.
    let antigravity = paths.antigravity_skills();
    let mut broken = 0usize;
    if antigravity.is_dir() {
        if let Ok(entries) = fs::read_dir(&antigravity) {
            for entry in entries.flatten() {
                let path = entry.path();
                let is_link = fs::symlink_metadata(&path)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false);
                if is_link && !path.exists() {
                    broken += 1;
                }
            }
        }
    }
    if broken > 0 {
        warnings.push(format!("壊れたスキル symlink: {broken} 件"));
    }

    // Harness-bound skills: a hit is a migration signal, not a defect.
    let mut harness_bound: Vec<(String, Vec<&'static str>)> = Vec::new();
    let canonical_skills = paths.agents().join("skills");
    if let Ok(entries) = fs::read_dir(&canonical_skills) {
        for entry in entries.flatten() {
            let skill_md = entry.path().join("SKILL.md");
            let Ok(bytes) = fs::read(&skill_md) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes).to_lowercase();
            let hits: Vec<&'static str> = HARNESS_NAMES
                .iter()
                .copied()
                .filter(|name| text.contains(name))
                .collect();
            if !hits.is_empty() {
                let id = entry.file_name().to_string_lossy().to_string();
                harness_bound.push((id, hits));
            }
        }
    }

    // MCP registry.
    let mcp_json = paths.agents().join("mcp.json");
    let (mcp_servers, mcp_ok) = match fs::read_to_string(&mcp_json) {
        Ok(text) => match json::parse(&text) {
            Ok(value) => {
                let servers = match value.get("servers") {
                    Some(json::Value::Object(entries)) => entries.len(),
                    _ => match &value {
                        json::Value::Object(entries) => entries.len(),
                        _ => 0,
                    },
                };
                (servers, true)
            }
            Err(_) => {
                warnings.push("mcp.json を読めない".into());
                (0, false)
            }
        },
        Err(_) => {
            warnings.push("mcp.json を読めない".into());
            (0, false)
        }
    };

    // DSH and opencode MCP checks.
    let dsh_dump = cmd::run(
        "dsh",
        &["--profile", "web", "--dump-config"],
        Duration::from_secs(120),
    );
    let mut dsh_servers = 0usize;
    match dsh_dump {
        Ok(out) if !out.timed_out => {
            dsh_servers = out.stdout.matches("serverName:").count()
                + out.stderr.matches("serverName:").count();
            if out.code != Some(0) {
                warnings.push("dsh --dump-config が失敗".into());
            }
        }
        _ => warnings.push("dsh --dump-config がタイムアウト/実行不可".into()),
    }

    match cmd::run("opencode", &["mcp", "list"], Duration::from_secs(60)) {
        Ok(out) if !out.timed_out => {
            if out.code != Some(0) {
                warnings.push("opencode mcp list が失敗".into());
            }
        }
        _ => warnings.push("opencode mcp list がタイムアウト/実行不可".into()),
    }

    let references = count_md(&paths.agents().join("references"));
    let profiles = count_md(&paths.agents().join("profile"));

    let mut md = String::new();
    md.push_str(&format!("# AI 環境インベントリ {}\n\n", &now[..10.min(now.len())]));
    md.push_str(&format!("Generated: {now}\n\n"));

    md.push_str("## バージョン\n\n| ツール | バージョン |\n| --- | --- |\n");
    for (name, version) in &versions {
        md.push_str(&format!("| {name} | `{version}` |\n"));
    }
    md.push('\n');

    md.push_str("## AGENTS.md\n\n| パス | 行 | バイト |\n| --- | --- | --- |\n");
    for (path, lines, bytes) in &agents_rows {
        md.push_str(&format!("| `{}` | {lines} | {bytes} |\n", path.display()));
    }
    md.push('\n');

    md.push_str("## スキル\n\n");
    md.push_str(&format!("- 総数: {total_skills}\n"));
    md.push_str(&format!("- 旧パスの複製: {legacy}\n"));
    md.push_str(&format!("- 壊れた symlink: {broken}\n"));
    md.push_str(&format!("- ハーネス依存: {}\n\n", harness_bound.len()));

    md.push_str("## MCP\n\n");
    md.push_str(&format!(
        "- レジストリ（`mcp.json`）: {} サーバ（読め{}）\n",
        mcp_servers,
        if mcp_ok { "た" } else { "ず" }
    ));
    md.push_str(&format!("- DSH の `serverName:` 行: {dsh_servers}\n\n"));

    md.push_str("## 参照\n\n");
    md.push_str(&format!("- `~/.agents/references/`: {references} 文書\n"));
    md.push_str(&format!("- `~/.agents/profile/`: {profiles} 文書\n\n"));

    md.push_str("## 警告\n\n");
    if warnings.is_empty() {
        md.push_str("- なし\n");
    } else {
        for warning in &warnings {
            md.push_str(&format!("- {warning}\n"));
        }
    }

    fs::write(&report_path, md).map_err(|e| format!("write {}: {e}", report_path.display()))?;

    Ok(Report {
        report_path,
        skills: total_skills,
        mcp_servers,
        warnings: warnings.len(),
    })
}

fn first_line(program: &str, args: &[&str]) -> String {
    match cmd::run(program, args, Duration::from_secs(30)) {
        Ok(out) if !out.timed_out => {
            let text = if out.stdout.trim().is_empty() {
                out.stderr
            } else {
                out.stdout
            };
            text.lines()
                .next()
                .map(|line| line.trim().to_string())
                .unwrap_or_else(|| "missing".into())
        }
        _ => "missing".into(),
    }
}

fn skill_ids(base: &Path) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let Ok(entries) = fs::read_dir(base) else {
        return ids;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && path.join("SKILL.md").is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                ids.insert(name.to_string());
            }
        }
    }
    ids
}

fn count_md(base: &Path) -> usize {
    let Ok(entries) = fs::read_dir(base) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("md"))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_md_returns_zero_for_missing_dir() {
        assert_eq!(count_md(Path::new("/nonexistent-ai-env-test")), 0);
    }

    #[test]
    fn skill_ids_returns_empty_for_missing_dir() {
        assert!(skill_ids(Path::new("/nonexistent-ai-env-test")).is_empty());
    }
}
