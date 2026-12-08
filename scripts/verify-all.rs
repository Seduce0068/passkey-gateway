#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// 全ゲートの一括検証（読み取り専用・失敗時のみ非0）

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{home}/document/deepseek-harness/default-workspace/passkey-gateway");
    let jarvis = format!("{home}/ドキュメント/作業用/jarvis/jarvis");
    let mut fail = false;
    println!("== verify-all ==");

    // 1) 健康
    let health = Command::new(format!("{root}/scripts/health-report.sh"))
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
        .unwrap_or_default();
    let summary = health
        .lines()
        .filter(|line| line.contains("SUMMARY"))
        .collect::<Vec<_>>()
        .join("\n");
    let fail_count = extract_number(&summary, "fail=").unwrap_or(1);
    line("health", &summary);
    if fail_count != 0 {
        fail = true;
    }

    // 1b) Caddy の無停止反映経路（情報。admin socket 未提供なら再起動が必要）
    match Command::new(format!("{root}/scripts/gate-reload.sh"))
        .arg("--check")
        .output()
    {
        Ok(output) if output.status.success() => line("caddy reload", "OK"),
        Ok(output) => {
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            line("caddy reload", combined.lines().last().unwrap_or(""));
        }
        Err(_) => line("caddy reload", ""),
    }

    // 2) selftest
    if script_ok(&format!("{root}/scripts/selftest.sh")) {
        line("selftest", "PASS");
    } else {
        line("selftest", "FAIL");
        fail = true;
    }
    // 3) backup verify
    if script_ok(&format!("{root}/scripts/verify-backup.sh")) {
        line("backup verify", "PASS");
    } else {
        line("backup verify", "FAIL");
        fail = true;
    }
    // 4) security scan
    if script_ok(&format!("{root}/scripts/security-scan-home.sh")) {
        line("security scan", "PASS");
    } else {
        line("security scan", "FAIL");
        fail = true;
    }
    // 5) advisory
    if script_ok(&format!("{root}/scripts/advisory-check.sh")) {
        line("advisory check", "PASS");
    } else {
        line("advisory check", "ATTENTION");
    }
    // 6) deploy drift（情報）
    let drift = format!("{jarvis}/infra/scripts/check-deploy-drift.sh");
    if is_executable(&drift) {
        // env は root:root 0600 のため、非 root では内容を検査できず drift 側が
        // fail-closed で E_ENV_UNREADABLE（DANGER）を返す。誤解を避けて明示する。
        let combined = Command::new("bash")
            .arg(&drift)
            .output()
            .map(|output| {
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                )
            })
            .unwrap_or_default();
        if combined.contains("E_ENV_UNREADABLE") {
            line("jarvis deploy drift", "skipped (root required: env is 0600)");
        } else {
            line("jarvis deploy drift", combined.lines().last().unwrap_or(""));
        }
    } else {
        line("jarvis deploy drift", "n/a");
    }
    // 6b) CI（情報）
    let ci = format!("{root}/scripts/ci-status.sh");
    if is_executable(&ci) {
        if let Ok(output) = Command::new(&ci).output() {
            for text in String::from_utf8_lossy(&output.stdout).lines() {
                if !text.is_empty() {
                    line("ci", text.trim_start_matches(' '));
                }
            }
        }
    }

    // 7) repositories
    for repo in [
        format!("{home}/document/deepseek-harness/default-workspace/dsh-config-export"),
        jarvis.clone(),
        format!("{home}/.config/opencode"),
    ] {
        let name = Path::new(&repo)
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        let uncommitted = Command::new("git")
            .args(["-C", &repo, "status", "--porcelain"])
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).lines().count())
            .unwrap_or(0);
        let unpushed = Command::new("git")
            .args(["-C", &repo, "rev-list", "--count", "@{u}..HEAD"])
            .stderr(Stdio::null())
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .unwrap_or_default();
        line(
            &format!("repo {name}"),
            &format!("uncommitted={uncommitted} unpushed={unpushed}"),
        );
    }
    // 8) timers
    let timers = Command::new("systemctl")
        .args(["--user", "list-timers", "--all", "--no-pager"])
        .stderr(Stdio::null())
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter(|line| line.contains("dsh-"))
                .count()
        })
        .unwrap_or(0);
    line("timers", &format!("{timers} active dsh-*"));

    println!(
        "== RESULT: {} (fail={}) ==",
        if fail { "FAIL" } else { "PASS" },
        if fail { 1 } else { 0 }
    );
    std::process::exit(if fail { 1 } else { 0 });
}

fn line(label: &str, value: &str) {
    println!("  {label:<22} {value}");
}

fn script_ok(path: &str) -> bool {
    Command::new(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn is_executable(path: &str) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

// sed -E 's/.*KEY=([0-9]+).*/\1/' の最小再現。
fn extract_number(text: &str, key: &str) -> Option<i64> {
    let position = text.find(key)?;
    let digits: String = text[position + key.len()..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}
