//! Weekly AI-environment signals: releases and issues via `gh`.
//!
//! Read-only. Writes a Markdown digest under `~/.local/share/ai-env-review-rs/signals/`.
//! The Python predecessor lives at `scripts/ai-env-signal-scan.py`.

use crate::cmd;
use crate::json::Value;
use crate::paths::Paths;
use crate::time;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const REPOS: [&str; 3] = [
    "sst/opencode",
    "deepseek-ai/deepseek-harness",
    "modelcontextprotocol/modelcontextprotocol",
];

const ISSUE_QUERIES: [(&str, &str); 3] = [
    ("sst/opencode", "best practice"),
    ("sst/opencode", "anti-pattern"),
    (
        "modelcontextprotocol/modelcontextprotocol",
        "best practice",
    ),
];

pub struct Report {
    pub path: PathBuf,
    pub releases: usize,
    pub issues: usize,
}

pub fn run(paths: &Paths) -> Result<Report, String> {
    let out_dir = paths.home.join(".local/share/ai-env-review-rs/signals");
    fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;

    let now = time::now_rfc3339();
    let stamp = time::week_stamp();
    let path = out_dir.join(format!("{stamp}.md"));

    let mut lines = vec![
        format!("# Weekly AI environment signals {stamp}"),
        String::new(),
        format!("Generated: {now}"),
        String::new(),
        "## Releases".to_string(),
        String::new(),
    ];

    let mut release_count = 0;
    for repo in REPOS {
        lines.push(format!("### {repo}"));
        lines.push(String::new());
        match gh_json(&[
            "release", "list", "-R", repo, "--limit", "5", "--json",
            "tagName,name,publishedAt,isPrerelease",
        ]) {
            Ok(Value::Array(items)) if !items.is_empty() => {
                for item in &items {
                    let tag = text(item, "tagName");
                    let date = text(item, "publishedAt");
                    let date = date.get(0..10).unwrap_or(&date);
                    let prerelease = matches!(item.get("isPrerelease"), Some(Value::Bool(true)));
                    let name = text(item, "name");
                    let suffix = if prerelease { " (pre-release)" } else { "" };
                    lines.push(format!("- `{tag}` {date}{suffix} — {name}"));
                    release_count += 1;
                }
            }
            Ok(_) => lines.push("- no releases".to_string()),
            Err(e) => lines.push(format!("- ERROR: {e}")),
        }
        lines.push(String::new());
    }

    lines.push("## Issues / Discussions".to_string());
    lines.push(String::new());
    let mut issue_count = 0;
    for (repo, query) in ISSUE_QUERIES {
        lines.push(format!("### {repo} — {query}"));
        lines.push(String::new());
        match gh_json(&[
            "issue", "list", "-R", repo, "--search", query, "--limit", "3", "--json",
            "title,url,updatedAt",
        ]) {
            Ok(Value::Array(items)) if !items.is_empty() => {
                for item in &items {
                    let title = text(item, "title");
                    let url = text(item, "url");
                    let date = text(item, "updatedAt");
                    let date = date.get(0..10).unwrap_or(&date);
                    lines.push(format!("- {title} — {url} ({date})"));
                    issue_count += 1;
                }
            }
            Ok(_) => lines.push("- no results".to_string()),
            Err(e) => {
                if e.contains("disabled issues") {
                    lines.push("- issues disabled".to_string());
                } else {
                    lines.push(format!("- ERROR: {e}"));
                }
            }
        }
        lines.push(String::new());
    }

    lines.push("## Triage".to_string());
    lines.push(String::new());
    for item in [
        "- [ ] 公式の変更を確認した",
        "- [ ] コミュニティの主張を一次情報で裏付けした",
        "- [ ] 0〜3 件に絞り、`docs/ai-env-improvement-log.md` に記録した",
        "- [ ] 週次では採用を決めず、watch / test / reject のいずれかにした",
        "- [ ] セキュリティ・認証・決済・データ破壊はセキュリティレビューへ回した",
        "- [ ] キャンペーン枠は低リスク作業だけに限定し、終了日を決めた",
    ] {
        lines.push(item.to_string());
    }
    lines.push(String::new());

    fs::write(&path, lines.join("\n")).map_err(|e| format!("write {}: {e}", path.display()))?;

    Ok(Report {
        path,
        releases: release_count,
        issues: issue_count,
    })
}

fn text(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn gh_json(args: &[&str]) -> Result<Value, String> {
    let output = cmd::run("gh", args, Duration::from_secs(60))?;
    if output.code != Some(0) {
        let detail = if output.stderr.is_empty() {
            &output.stdout
        } else {
            &output.stderr
        };
        return Err(detail.trim().chars().take(200).collect());
    }
    crate::json::parse(&output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_reads_a_string_field() {
        let v = Value::Object(vec![("tagName".to_string(), Value::String("v1".into()))]);
        assert_eq!(text(&v, "tagName"), "v1");
    }

    #[test]
    fn text_returns_empty_for_missing() {
        let v = Value::Object(Vec::new());
        assert_eq!(text(&v, "nope"), "");
    }
}
