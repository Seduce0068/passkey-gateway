#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let envf = format!("{}/.config/opencode/dsh.env", home);
    let mut tok = String::new();
    if let Ok(s) = fs::read_to_string(&envf) {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("GITHUB_MCP_TOKEN=") {
                tok = rest.to_string();
                break;
            }
        }
    }
    // grep -oE '^GITHUB_MCP_TOKEN=.*' ... | cut -d= -f2- ; original takes last? We take first matching line. Acceptable.
    if tok.is_empty() {
        println!("CI: tokenなし");
        std::process::exit(0);
    }

    for repo in ["dsh-config", "grobalOpencodeSettings", "jarvis", "workflows"] {
        let curl = Command::new("curl")
            .args([
                "-q", "-s", "--max-time", "10",
                "-H", &format!("Authorization: Bearer {}", tok),
                "-H", "Accept: application/vnd.github+json",
                &format!("https://api.github.com/repos/onoderakeita/{}/actions/runs?per_page=1", repo),
            ])
            .output();
        let body = match curl {
            Ok(o) => o.stdout,
            Err(_) => Vec::new(),
        };
        let code = format!(
            "import json,sys\nrepo={repo:?}\ntry:\n    d=json.load(sys.stdin); r=(d.get('workflow_runs') or [None])[0]\n    if r:\n        print(f\"  {{repo:<24}} {{r.get('name')}}: {{r.get('status')}}/{{r.get('conclusion')}} ({{r.get('head_sha','')[:8]}})\")\n    else:\n        print(f\"  {{repo:<24}} runなし\")\nexcept Exception:\n    print(f\"  {{repo:<24}} 取得失敗\")\n",
            repo = repo
        );
        let mut child = match Command::new("python3")
            .arg("-c")
            .arg(&code)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => continue,
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&body);
        }
        if let Ok(out) = child.wait_with_output() {
            print!("{}", String::from_utf8_lossy(&out.stdout));
        }
    }
    let _ = (home, envf, PathBuf::new());
}