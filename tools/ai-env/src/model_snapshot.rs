//! Snapshot the opencode model catalogue and report changes.
//!
//! Read-only. Writes under `~/.local/share/ai-env-review-rs/models/` so the
//! Rust binary can run beside the legacy Python during the parallel period.
//! The digest highlights free / flash / preview / trial / unlimited models,
//! which are the usual signals for temporary campaigns.

use crate::cmd;
use crate::paths::Paths;
use crate::time;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const HIGHLIGHT: [&str; 7] = [
    "free",
    "flash",
    "preview",
    "trial",
    "unlimited",
    "beta",
    "experimental",
];

pub const KEEP: usize = 30;

#[derive(Debug, Default)]
pub struct Report {
    pub snapshot_path: PathBuf,
    pub digest_path: PathBuf,
    pub added: usize,
    pub removed: usize,
    pub highlighted: usize,
}

pub fn run(paths: &Paths) -> Result<Report, String> {
    let out = paths.out_rs().join("models");
    fs::create_dir_all(&out).map_err(|e| format!("create {}: {e}", out.display()))?;

    let current = fetch_models()?;
    let previous = previous_snapshot(&out)?;

    let current_set: BTreeSet<String> = current.iter().cloned().collect();
    let previous_set: BTreeSet<String> = previous
        .as_ref()
        .map(|(_, models)| models.iter().cloned().collect())
        .unwrap_or_default();

    let added: Vec<String> = current_set.difference(&previous_set).cloned().collect();
    let removed: Vec<String> = previous_set.difference(&current_set).cloned().collect();

    let now = time::now_rfc3339();
    let stamp = stamp_from(&now);
    let snapshot_path = out.join(format!("{stamp}.txt"));
    let mut body = current.join("\n");
    body.push('\n');
    fs::write(&snapshot_path, body)
        .map_err(|e| format!("write {}: {e}", snapshot_path.display()))?;

    let by_provider = count_by_provider(&added);
    let highlighted: Vec<&String> = current.iter().filter(|m| is_highlight(m)).collect();
    let digest = build_digest(
        &stamp,
        &now,
        &current,
        &previous,
        &added,
        &removed,
        &by_provider,
        &highlighted,
    );
    let digest_path = out.join(format!("{stamp}-diff.md"));
    fs::write(&digest_path, digest).map_err(|e| format!("write {}: {e}", digest_path.display()))?;

    prune(&out)?;

    Ok(Report {
        snapshot_path,
        digest_path,
        added: added.len(),
        removed: removed.len(),
        highlighted: highlighted.len(),
    })
}

fn fetch_models() -> Result<Vec<String>, String> {
    let out = cmd::run("opencode", &["models"], Duration::from_secs(120))?;
    if out.timed_out {
        return Err("opencode models timed out after 120s".into());
    }
    if out.code != Some(0) {
        let detail = if !out.stderr.trim().is_empty() {
            out.stderr
        } else {
            out.stdout
        };
        let last = detail.lines().last().unwrap_or("unknown error");
        return Err(format!("opencode models failed: {last}"));
    }
    let mut models: BTreeSet<String> = out
        .stdout
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    models.retain(|m| !m.is_empty());
    Ok(models.into_iter().collect())
}

fn previous_snapshot(out: &Path) -> Result<Option<(PathBuf, Vec<String>)>, String> {
    let mut snapshots: Vec<PathBuf> = fs::read_dir(out)
        .map_err(|e| format!("read {}: {e}", out.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("txt"))
        .collect();
    snapshots.sort();
    let Some(last) = snapshots.pop() else {
        return Ok(None);
    };
    let text = fs::read(&last).map_err(|e| format!("read {}: {e}", last.display()))?;
    let models: Vec<String> = String::from_utf8_lossy(&text)
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    Ok(Some((last, models)))
}

pub fn provider(model: &str) -> &str {
    match model.split_once('/') {
        Some((name, _)) => name,
        None => "(none)",
    }
}

pub fn is_highlight(model: &str) -> bool {
    let low = model.to_lowercase();
    HIGHLIGHT.iter().any(|word| low.contains(word))
}

fn count_by_provider(added: &[String]) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for model in added {
        *counts.entry(provider(model).to_string()).or_default() += 1;
    }
    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows
}

fn stamp_from(rfc3339: &str) -> String {
    // 2026-12-06T03:08:00+09:00 -> 2026-12-06-030800
    let date = rfc3339.get(0..10).unwrap_or("0000-00-00");
    let time_part = rfc3339.get(11..19).unwrap_or("000000");
    format!("{date}-{}", time_part.replace(':', ""))
}

#[allow(clippy::too_many_arguments)]
fn build_digest(
    stamp: &str,
    now: &str,
    current: &[String],
    previous: &Option<(PathBuf, Vec<String>)>,
    added: &[String],
    removed: &[String],
    by_provider: &[(String, usize)],
    highlighted: &[&String],
) -> String {
    let prev_name = previous
        .as_ref()
        .and_then(|(path, _)| path.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("なし");
    let prev_len = previous.as_ref().map(|(_, m)| m.len()).unwrap_or(0);

    let mut out = String::new();
    out.push_str(&format!("# モデルカタログ差分 {stamp}\n\n"));
    out.push_str(&format!("Generated: {now}\n\n"));
    out.push_str(&format!("- 現在: {} モデル\n", current.len()));
    out.push_str(&format!("- 前回: {prev_len} モデル（{prev_name}）\n"));
    out.push_str(&format!("- 追加: {} / 削除: {}\n\n", added.len(), removed.len()));

    if !by_provider.is_empty() {
        out.push_str("## 追加のプロバイダ別\n\n");
        for (name, count) in by_provider {
            out.push_str(&format!("- `{name}`: {count}\n"));
        }
        out.push('\n');
    }

    for (label, items) in [("追加", added), ("削除", removed)] {
        out.push_str(&format!("### {label}（{}）\n\n", items.len()));
        if items.is_empty() {
            out.push_str("- なし\n\n");
            continue;
        }
        for model in items {
            let mark = if is_highlight(model) {
                " **campaign?**"
            } else {
                ""
            };
            out.push_str(&format!("- `{model}`{mark}\n"));
        }
        out.push('\n');
    }

    out.push_str("## キャンペーン候補（現在のカタログ）\n\n");
    for model in highlighted {
        out.push_str(&format!("- `{model}`\n"));
    }
    out.push_str("\n## 次の確認\n\n");
    out.push_str("- 公式 changelog / pricing / quota ページで期間・制限・データ利用を確認する。\n");
    out.push_str("- 低リスクのバルク作業でだけ試し、latency / 品質 / 失敗率を測る。\n");
    out.push_str("- 終了日をカレンダーに入れ、既定モデルへ戻す。\n");
    out
}

fn prune(out: &Path) -> Result<(), String> {
    let mut files: Vec<PathBuf> = fs::read_dir(out)
        .map_err(|e| format!("read {}: {e}", out.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    files.sort();
    let keep = KEEP * 2;
    if files.len() > keep {
        for old in &files[..files.len() - keep] {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_splits_on_first_slash() {
        assert_eq!(provider("opencode-go/deepseek-v4"), "opencode-go");
        assert_eq!(provider("nvidia/foo/bar"), "nvidia");
        assert_eq!(provider("bare"), "(none)");
    }

    #[test]
    fn highlight_matches_case_insensitively() {
        assert!(is_highlight("opencode-go/Free-Model"));
        assert!(is_highlight("x/flash-preview"));
        assert!(!is_highlight("x/steady"));
    }

    #[test]
    fn stamp_removes_colons() {
        assert_eq!(stamp_from("2026-12-06T03:08:00+09:00"), "2026-12-06-030800");
    }
}
