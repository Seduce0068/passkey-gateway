#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::process::Command;
use std::thread;
use std::time::Duration;

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let log = format!("{}/docs/bind-loopback.log", root);
    let trial = format!("{}/trial", root);
    if env::set_current_dir(&trial).is_err() {
        std::process::exit(1);
    }
    let backup = latest_backup("caddy/Caddyfile.staging.prebind-");
    let mut logf = OpenOptions::new().create(true).append(true).open(&log).unwrap();
    macro_rules! L { ($($a:tt)*) => { let _ = writeln!(logf, $($a)*); } }

    L!("bind-loopback2 start {}", run_date(&["-Is"]));

    let cf = "caddy/Caddyfile.staging";
    if let Ok(s) = fs::read_to_string(cf) {
        let mut s = s;
        if !s.contains("bind 127.0.0.1") {
            s = s.replace(":18888 {\n", ":18888 {\n\tbind 127.0.0.1\n");
            s = s.replace(":18889 {\n", ":18889 {\n\tbind 127.0.0.1\n");
        }
        let _ = fs::write(cf, s);
        L!("bind directives inserted");
    }

    let validate_ok = Command::new("docker")
        .args(["run", "--rm", "--network", "none", "-v", &format!("{}/trial/caddy:/etc/caddy:ro", root), "-e", "DSH_WEB_UPSTREAM=http://127.0.0.1:3080", "-e", "DSH_AGENT_UPSTREAM=http://127.0.0.1:3081", "docker.io/library/caddy:2.11.9@sha256:0c2243efcf437ab7f7a978f1027fcf0d4f9be8a75df27b1b3fbc5dbe0ffa8cf0", "caddy", "validate", "--config", "/etc/caddy/Caddyfile.staging", "--adapter", "caddyfile"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !validate_ok {
        L!("FAIL validate; restoring");
        if let Some(b) = &backup {
            let _ = fs::copy(b, cf);
        }
        std::process::exit(1);
    }
    L!("validate OK");

    recreate(&root);
    let wait_entry = || -> bool {
        for _ in 0..30 {
            let code = curl_code("http://127.0.0.1:14445/");
            if code == "302" { return true; }
            thread::sleep(Duration::from_secs(1));
        }
        false
    };
    if !wait_entry() {
        L!("FAIL entry; restoring");
        if let Some(b) = &backup {
            let _ = fs::copy(b, cf);
        }
        recreate(&root);
        if wait_entry() {
            L!("rolled back and entry OK");
        }
        std::process::exit(1);
    }
    L!("entry OK");
    if let Ok(out) = Command::new("ss").args(["-lntH"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 4 {
                let f = fields[3];
                if f.ends_with(":18888") || f.ends_with(":18889") {
                    let _ = writeln!(logf, "  listener {}", f);
                }
            }
        }
    }
    L!("bind-loopback2 done {}", run_date(&["-Is"]));
}

fn recreate(root: &str) {
    let trial = format!("{}/trial", root);
    let _ = Command::new("docker")
        .args(["compose", "-p", "dsh-passkey-trial", "--project-directory", &trial, "-f", "compose.trial.yaml", "-f", "compose.trial.override.yaml", "up", "-d", "--force-recreate", "caddy"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

fn latest_backup(prefix: &str) -> Option<String> {
    let mut best: Option<(String, std::time::SystemTime)> = None;
    let dirpart = std::path::Path::new(prefix).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let fileprefix = std::path::Path::new(prefix).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let searchdir = if dirpart.as_os_str().is_empty() { std::path::PathBuf::from(".") } else { dirpart.clone() };
    if let Ok(rd) = fs::read_dir(&searchdir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(&fileprefix) {
                let rel = if dirpart.as_os_str().is_empty() { name } else { format!("{}/{}", dirpart.display(), name) };
                let mt = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                if best.as_ref().map(|b| mt > b.1).unwrap_or(true) {
                    best = Some((rel, mt));
                }
            }
        }
    }
    best.map(|b| b.0)
}

fn curl_code(url: &str) -> String {
    Command::new("curl").args(["-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "2", url]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn run_date(fmt: &[&str]) -> String {
    Command::new("date").args(fmt).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}