#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// 全ローカルGitリポジトリの .gitignore/秘匿ファイル/大ファイル監査（読み取り専用）
// 元: gitignore-audit.sh（std のみ。正規表現は対象パターン専用の判定関数で再現する）

use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

struct Repo {
    path: String,
    remote: String,
    gi: bool,
    gi_count: usize,
    tracked: usize,
    tracked_sens: Vec<String>,
    n_sens: usize,
    tracked_build: Vec<String>,
    n_build: usize,
    untracked_sens: Vec<String>,
    n_untracked_sens: usize,
    big: Vec<(String, u64)>,
    leaked: Vec<(String, String)>,
}

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

fn git(p: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(p).args(args).output();
    match out {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

fn read_text_lossy(path: &Path) -> String {
    let raw = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&raw).into_owned()
}

fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// (^|/)(\.env(\..+)?|\.npmrc|\.pypirc|\.netrc|credentials(\.json)?|secrets?(\.json|\.ya?ml)?|id_(rsa|ed25519|ecdsa)|.*\.(pem|key|p12|pfx|jks|kdbx)|.*\.(token|secret))$
fn sensitive(path: &str) -> bool {
    let base = basename(path).to_lowercase();
    if base.starts_with(".env") && (base == ".env" || base[4..].starts_with('.')) {
        return true;
    }
    if matches!(base.as_str(), ".npmrc" | ".pypirc" | ".netrc" | "credentials" | "credentials.json") {
        return true;
    }
    if matches!(
        base.as_str(),
        "secret" | "secrets" | "secret.json" | "secrets.json" | "secret.yaml" | "secrets.yaml"
            | "secret.yml" | "secrets.yml"
    ) {
        return true;
    }
    if matches!(base.as_str(), "id_rsa" | "id_ed25519" | "id_ecdsa") {
        return true;
    }
    for suffix in [".pem", ".key", ".p12", ".pfx", ".jks", ".kdbx", ".token", ".secret"] {
        if base.ends_with(suffix) {
            return true;
        }
    }
    false
}

/// (^|/)(target|node_modules|dist|build|out|\.venv|venv|__pycache__|\.pytest_cache|\.next|\.turbo|\.cache)(/|$)
fn build_artifact(path: &str) -> bool {
    const NAMES: &[&str] = &[
        "target", "node_modules", "dist", "build", "out", ".venv", "venv", "__pycache__",
        ".pytest_cache", ".next", ".turbo", ".cache",
    ];
    path.split('/').any(|part| NAMES.contains(&part))
}

/// (^|/)(\.DS_Store|Thumbs\.db|\.idea|\.vscode|\.swp|.*~)$
fn junk(path: &str) -> bool {
    let base = basename(path);
    matches!(base.as_str(), ".DS_Store" | "Thumbs.db" | ".idea" | ".vscode" | ".swp") || base.ends_with('~')
}

fn count_run(bytes: &[u8], start: usize, allowed: fn(u8) -> bool) -> usize {
    let mut i = start;
    while i < bytes.len() && allowed(bytes[i]) {
        i += 1;
    }
    i - start
}

fn alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

fn alnum_underscore(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// ghp_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|
/// -----BEGIN [A-Z ]*PRIVATE KEY-----|xox[baprs]-[A-Za-z0-9-]{10,}
fn secret_match(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"ghp_") {
            let n = count_run(b, i + 4, alnum);
            if n >= 30 {
                return Some(text[i..i + 4 + n].to_string());
            }
        }
        if rest.starts_with(b"github_pat_") {
            let n = count_run(b, i + 11, alnum_underscore);
            if n >= 20 {
                return Some(text[i..i + 11 + n].to_string());
            }
        }
        if rest.starts_with(b"sk-") {
            let n = count_run(b, i + 3, alnum);
            if n >= 20 {
                return Some(text[i..i + 3 + n].to_string());
            }
        }
        if rest.starts_with(b"AKIA") {
            let n = count_run(b, i + 4, |c| c.is_ascii_uppercase() || c.is_ascii_digit());
            if n >= 16 {
                return Some(text[i..i + 4 + 16].to_string());
            }
        }
        if rest.starts_with(b"-----BEGIN ") {
            let marker = b"PRIVATE KEY-----";
            let mut j = b.len();
            let mut found = None;
            while j >= i + 11 + marker.len() {
                let start = j - marker.len();
                if b[start..j] == *marker
                    && b[i + 11..start].iter().all(|c| c.is_ascii_uppercase() || *c == b' ')
                {
                    found = Some(j);
                    break;
                }
                j -= 1;
            }
            if let Some(end) = found {
                return Some(text[i..end].to_string());
            }
        }
        if rest.starts_with(b"xox") && b.len() > i + 4 && b"baprs".contains(&b[i + 3]) && b[i + 4] == b'-' {
            let n = count_run(b, i + 5, |c| c.is_ascii_alphanumeric() || c == b'-');
            if n >= 10 {
                return Some(text[i..i + 5 + n].to_string());
            }
        }
        i += 1;
    }
    None
}

/// Python の Path 並び順（パーツ単位の辞書順）に合わせる。
fn path_sort_key(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| match c {
            Component::RootDir => "/".to_string(),
            Component::Normal(s) => s.to_string_lossy().into_owned(),
            Component::CurDir => ".".to_string(),
            Component::ParentDir => "..".to_string(),
            Component::Prefix(p) => p.as_os_str().to_string_lossy().into_owned(),
        })
        .collect()
}

fn join_fmt(items: &[String], fmt: fn(&str) -> String) -> String {
    items.iter().map(|s| fmt(s)).collect::<Vec<_>>().join(", ")
}

fn main() {
    let home = home();
    let out_path = home
        .join("document/deepseek-harness/default-workspace/passkey-gateway")
        .join("docs/gitignore-audit-2026-11-09.md");

    let bases = [
        home.clone(),
        home.join("ドキュメント/作業用"),
        home.join("ドキュメント/作業用/rustscript"),
        home.join("ドキュメント/作業用/userscript"),
        home.join("ドキュメント/作業用/jarvis"),
        home.join("ドキュメント/作業用/opencode_opencoderust/opencoderust"),
        home.join(".config"),
        home.join(".openclaw"),
        home.join(".codex"),
        home.join("repos/onoderakeita"),
    ];

    let mut seen: Vec<PathBuf> = Vec::new();
    let mut cands: Vec<PathBuf> = Vec::new();
    for base in &bases {
        if !base.exists() {
            continue;
        }
        let mut entries: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = fs::read_dir(base) {
            entries.extend(rd.flatten().map(|e| e.path()));
        }
        for entry in entries.clone() {
            if entry.is_dir() {
                if let Ok(rd) = fs::read_dir(&entry) {
                    entries.extend(rd.flatten().map(|e| e.path()));
                }
            }
        }
        for p in entries {
            if p.join(".git").exists() {
                let real = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
                if seen.contains(&real) {
                    continue;
                }
                seen.push(real);
                if !cands.contains(&p) {
                    cands.push(p);
                }
            }
        }
    }
    cands.sort_by(|a, b| path_sort_key(a).cmp(&path_sort_key(b)));

    let home_prefix = format!("{}/", home.display());
    let mut rows: Vec<Repo> = Vec::new();
    for p in &cands {
        let name = p.display().to_string().replace(&home_prefix, "");
        let gi_path = p.join(".gitignore");
        let mut gi_lines: Vec<String> = Vec::new();
        if gi_path.exists() {
            gi_lines = read_text_lossy(&gi_path)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .collect();
        }
        let tracked: Vec<String> =
            git(p, &["ls-files"]).lines().map(|l| l.to_string()).collect();
        let tracked_sens: Vec<String> = tracked.iter().filter(|f| sensitive(f)).cloned().collect();
        let tracked_build: Vec<String> =
            tracked.iter().filter(|f| build_artifact(f)).cloned().collect();
        let _tracked_junk: Vec<String> = tracked.iter().filter(|f| junk(f)).cloned().collect();
        let untracked_sens: Vec<String> = git(p, &["ls-files", "--others", "--exclude-standard"])
            .lines()
            .filter(|f| sensitive(f))
            .map(|f| f.to_string())
            .collect();

        // 大きい追跡ファイル（>1MiB）
        let mut big: Vec<(String, u64)> = Vec::new();
        let tree = Command::new("git")
            .arg("-C")
            .arg(p)
            .args(["ls-tree", "-r", "-l", "HEAD"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        for line in tree.lines() {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            let Some(size_token) = tokens.get(3) else { continue };
            let Ok(size) = size_token.parse::<u64>() else { continue };
            let Some((_, file)) = line.split_once('\t') else { continue };
            if size > 1024 * 1024 {
                big.push((file.to_string(), size));
            }
        }

        // 追跡ファイルの秘匿値スキャン（テキストのみ・最大20ファイル）
        let mut leaked: Vec<(String, String)> = Vec::new();
        for f in tracked.iter().take(400) {
            let fp = p.join(f);
            if !fp.is_file() {
                continue;
            }
            if fp.metadata().map(|m| m.len() > 512 * 1024).unwrap_or(true) {
                continue;
            }
            let text = read_text_lossy(&fp);
            if let Some(m) = secret_match(&text) {
                let short: String = m.chars().take(8).collect();
                leaked.push((f.clone(), format!("{}...", short)));
            }
            if leaked.len() >= 5 {
                break;
            }
        }

        rows.push(Repo {
            path: name,
            remote: git(p, &["remote", "get-url", "origin"]),
            gi: !gi_lines.is_empty(),
            gi_count: gi_lines.len(),
            tracked: tracked.len(),
            tracked_sens: tracked_sens.iter().take(5).cloned().collect(),
            n_sens: tracked_sens.len(),
            tracked_build: tracked_build.iter().take(5).cloned().collect(),
            n_build: tracked_build.len(),
            untracked_sens: untracked_sens.iter().take(5).cloned().collect(),
            n_untracked_sens: untracked_sens.len(),
            big,
            leaked,
        });
    }

    // グローバル設定
    let glob_excl = Command::new("git")
        .args(["config", "--global", "core.excludesFile"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let now = Command::new("date")
        .arg("+%Y-%m-%d %H:%M")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("# .gitignore 監査レポート（{}）\n", now));
    lines.push(format!("- ローカルGitリポジトリ: **{}件**", rows.len()));
    lines.push(format!(
        "- グローバル core.excludesFile: `{}`",
        if glob_excl.is_empty() { "(未設定)" } else { &glob_excl }
    ));
    let missing = rows.iter().filter(|r| !r.gi).count();
    lines.push(format!("- `.gitignore` なし: **{}件**", missing));
    lines.push(String::new());
    lines.push("## 1. 重大（追跡されている秘匿系ファイル）\n".to_string());
    let crit: Vec<&Repo> = rows.iter().filter(|r| r.n_sens > 0 || !r.leaked.is_empty()).collect();
    if crit.is_empty() {
        lines.push("- なし（追跡されている秘匿ファイル・秘匿値は検出されず）".to_string());
    } else {
        lines.push("| リポジトリ | 追跡秘匿ファイル | 内容の秘匿値 |".to_string());
        lines.push("|---|---|---|".to_string());
        for r in &crit {
            let sens = if r.tracked_sens.is_empty() {
                "-".to_string()
            } else {
                join_fmt(&r.tracked_sens, |x| format!("`{}`", x))
            };
            let leak = if r.leaked.is_empty() {
                "-".to_string()
            } else {
                join_fmt(&r.leaked.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), |x| format!("`{}`", x))
            };
            lines.push(format!("| `{}` | {} | {} |", r.path, sens, leak));
        }
    }
    lines.push(String::new());
    lines.push("## 2. 警告（未追跡だがignoreされていない秘匿ファイル）\n".to_string());
    let warn: Vec<&Repo> = rows.iter().filter(|r| r.n_untracked_sens > 0).collect();
    if warn.is_empty() {
        lines.push("- なし".to_string());
    } else {
        for r in &warn {
            lines.push(format!(
                "- `{}`: {} → `.gitignore` 追加推奨",
                r.path,
                join_fmt(&r.untracked_sens, |x| format!("`{}`", x))
            ));
        }
    }
    lines.push(String::new());
    lines.push("## 3. ビルド成果物が追跡されているリポジトリ\n".to_string());
    let bd: Vec<&Repo> = rows.iter().filter(|r| r.n_build > 0).collect();
    if bd.is_empty() {
        lines.push("- なし".to_string());
    } else {
        for r in &bd {
            lines.push(format!(
                "- `{}`: {}件（例: {}）",
                r.path,
                r.n_build,
                join_fmt(&r.tracked_build, |x| format!("`{}`", x))
            ));
        }
    }
    lines.push(String::new());
    lines.push("## 4. 巨大ファイル（追跡・>1MiB）\n".to_string());
    let bigrows: Vec<&Repo> = rows.iter().filter(|r| !r.big.is_empty()).collect();
    if bigrows.is_empty() {
        lines.push("- なし".to_string());
    } else {
        for r in &bigrows {
            let ex = r
                .big
                .iter()
                .map(|(f, s)| format!("`{}` ({}KiB)", f, s / 1024))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!("- `{}`: {}", r.path, ex));
        }
    }
    lines.push(String::new());
    lines.push("## 5. .gitignoreがないリポジトリ\n".to_string());
    for r in rows.iter().filter(|r| !r.gi) {
        lines.push(format!(
            "- `{}`（追跡{}件, remote={}）",
            r.path,
            r.tracked,
            if r.remote.is_empty() { "なし" } else { &r.remote }
        ));
    }
    if missing == 0 {
        lines.push("- なし".to_string());
    }
    lines.push(String::new());
    lines.push("## 6. リポジトリ別 概要\n".to_string());
    lines.push("| リポジトリ | .gitignore | 行数 | 追跡 | 追跡秘匿 | 追跡ビルド | 未ignore秘匿 |".to_string());
    lines.push("|---|---|---|---|---|---|---|".to_string());
    let mut sorted: Vec<&Repo> = rows.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    for r in sorted {
        lines.push(format!(
            "| `{}` | {} | {} | {} | {} | {} | {} |",
            r.path,
            if r.gi { "✓" } else { "**✗**" },
            r.gi_count,
            r.tracked,
            r.n_sens,
            r.n_build,
            r.n_untracked_sens
        ));
    }

    let _ = fs::write(&out_path, format!("{}\n", lines.join("\n")));
    println!("  report: {}", out_path.display());
    println!(
        "  repos={} missing_gitignore={} critical={} warn={}",
        rows.len(),
        missing,
        crit.len(),
        warn.len()
    );
}
