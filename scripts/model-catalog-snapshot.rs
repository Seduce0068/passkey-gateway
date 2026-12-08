#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Snapshot the opencode model catalog and report changes.
//
// Read-only. Writes under ~/.local/share/ai-env-review/models/.
// The digest highlights free / flash / preview / trial / unlimited models,
// which are the usual signals for temporary campaigns.
//
// No secrets are read or written. Judgment is left to the weekly Triage.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const HIGHLIGHT: [&str; 7] = [
    "free",
    "flash",
    "preview",
    "trial",
    "unlimited",
    "beta",
    "experimental",
];
const KEEP: usize = 30;

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let out = PathBuf::from(format!("{home}/.local/share/ai-env-review/models"));
    let now_stamp = command_text("date", &["+%Y-%m-%d-%H%M%S"]);
    let now_iso = command_text("date", &["+%Y-%m-%dT%H:%M:%S%:z"]);

    if let Err(error) = fs::create_dir_all(&out) {
        eprintln!("model-catalog-snapshot: {error}");
        std::process::exit(1);
    }

    let mut snapshots: Vec<PathBuf> = fs::read_dir(&out)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().map(|ext| ext == "txt").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    snapshots.sort();

    let current = run_models();
    let previous: BTreeSet<String> = snapshots
        .last()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|text| text.lines().map(|line| line.to_string()).collect())
        .unwrap_or_default();

    let current_set: BTreeSet<String> = current.iter().cloned().collect();
    let added: Vec<String> = current_set.difference(&previous).cloned().collect();
    let removed: Vec<String> = previous.difference(&current_set).cloned().collect();

    let current_path = out.join(format!("{now_stamp}.txt"));
    if let Err(error) = fs::write(&current_path, current.join("\n") + "\n") {
        eprintln!("model-catalog-snapshot: {error}");
        std::process::exit(1);
    }

    let mut by_provider: Vec<(String, usize)> = Vec::new();
    for model in &added {
        let name = provider(model);
        match by_provider.iter_mut().find(|(known, _)| *known == name) {
            Some((_, count)) => *count += 1,
            None => by_provider.push((name, 1)),
        }
    }
    by_provider.sort_by(|a, b| b.1.cmp(&a.1));

    let previous_name = snapshots
        .last()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "なし".to_string());

    let mut lines: Vec<String> = vec![
        format!("# モデルカタログ差分 {now_stamp}"),
        String::new(),
        format!("Generated: {now_iso}"),
        String::new(),
        format!("- 現在: {} モデル", current.len()),
        format!("- 前回: {} モデル（{previous_name}）", previous.len()),
        format!("- 追加: {} / 削除: {}", added.len(), removed.len()),
        String::new(),
    ];
    if !by_provider.is_empty() {
        lines.push("## 追加のプロバイダ別".to_string());
        lines.push(String::new());
        for (name, count) in &by_provider {
            lines.push(format!("- `{name}`: {count}"));
        }
        lines.push(String::new());
    }
    lines.extend(diff_lines(&added, &removed));

    let highlighted: Vec<&String> = current.iter().filter(|model| is_highlight(model)).collect();
    lines.push("## キャンペーン候補（現在のカタログ）".to_string());
    lines.push(String::new());
    for model in &highlighted {
        lines.push(format!("- `{model}`"));
    }
    lines.push(String::new());
    lines.push("## 次の確認".to_string());
    lines.push(String::new());
    lines.push("- 公式 changelog / pricing / quota ページで期間・制限・データ利用を確認する。".to_string());
    lines.push("- 低リスクのバルク作業でだけ試し、latency / 品質 / 失敗率を測る。".to_string());
    lines.push("- 終了日をカレンダーに入れ、既定モデルへ戻す。".to_string());
    lines.push(String::new());

    let digest = out.join(format!("{now_stamp}-diff.md"));
    if let Err(error) = fs::write(&digest, lines.join("\n")) {
        eprintln!("model-catalog-snapshot: {error}");
        std::process::exit(1);
    }

    // Keep the newest snapshots and digests only.
    let mut entries: Vec<PathBuf> = fs::read_dir(&out)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    entries.sort();
    if entries.len() > KEEP * 2 {
        for old in &entries[..entries.len() - KEEP * 2] {
            let _ = fs::remove_file(old);
        }
    }

    println!("snapshot: {}", current_path.display());
    println!("digest:   {}", digest.display());
    println!(
        "added={} removed={} highlighted={}",
        added.len(),
        removed.len(),
        highlighted.len()
    );
}

fn command_text(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default()
}

fn run_models() -> Vec<String> {
    // Python 版の timeout=120 を timeout(1) で再現する。
    let output = match Command::new("timeout").args(["120", "opencode", "models"]).output() {
        Ok(output) => output,
        Err(error) => {
            eprintln!("opencode models failed: {error}");
            std::process::exit(1);
        }
    };
    if !output.status.success() {
        let text = if output.stderr.is_empty() {
            String::from_utf8_lossy(&output.stdout).to_string()
        } else {
            String::from_utf8_lossy(&output.stderr).to_string()
        };
        let detail = text.trim().lines().last().unwrap_or("unknown error");
        eprintln!("opencode models failed: {detail}");
        std::process::exit(1);
    }
    let mut models = BTreeSet::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            models.insert(trimmed.to_string());
        }
    }
    models.into_iter().collect()
}

fn provider(model: &str) -> String {
    match model.split_once('/') {
        Some((name, _)) => name.to_string(),
        None => "(none)".to_string(),
    }
}

fn is_highlight(model: &str) -> bool {
    let lower = model.to_lowercase();
    HIGHLIGHT.iter().any(|word| lower.contains(word))
}

fn diff_lines(added: &[String], removed: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    for (label, items) in [("追加", added), ("削除", removed)] {
        lines.push(format!("### {label}（{}）", items.len()));
        lines.push(String::new());
        if items.is_empty() {
            lines.push("- なし".to_string());
            lines.push(String::new());
            continue;
        }
        for model in items {
            let mark = if is_highlight(model) { " **campaign?**" } else { "" };
            lines.push(format!("- `{model}`{mark}"));
        }
        lines.push(String::new());
    }
    lines
}
