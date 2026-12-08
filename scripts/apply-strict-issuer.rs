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
    let log = format!("{}/docs/strict-issuer-apply.log", root);
    let trial = format!("{}/trial", root);
    if env::set_current_dir(&trial).is_err() {
        std::process::exit(1);
    }

    // backup latest compose.trial.yaml.bak-*
    let backup = latest_backup("compose.trial.yaml.bak-");

    let mut logf = OpenOptions::new().create(true).append(true).open(&log).unwrap();

    macro_rules! L {
        ($($arg:tt)*) => { let _ = writeln!(logf, $($arg)*); }
    }

    L!("apply-strict-issuer start {}", run_date(&["-Is"]));

    // 1) config change
    if let Ok(s) = fs::read_to_string("compose.trial.yaml") {
        let s = s
            .replace("      - --oidc-issuer-url=http://127.0.0.1:14111\n", "      - --oidc-issuer-url=https://app.serpent.pp.ua\n")
            .replace("      - --insecure-oidc-skip-issuer-verification=true\n", "")
            .replace("      - --oidc-jwks-url=http://127.0.0.1:14111/.well-known/jwks.json\n", "      - --oidc-jwks-url=https://app.serpent.pp.ua/.well-known/jwks.json\n");
        let _ = fs::write("compose.trial.yaml", s);
        L!("config rewritten");
    }

    // config validate
    let cfg_ok = Command::new("docker")
        .args(["compose", "-p", "dsh-passkey-trial", "--project-directory", &trial, "-f", "compose.trial.yaml", "-f", "compose.trial.override.yaml", "config", "--quiet"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !cfg_ok {
        L!("FAIL config invalid; restoring");
        if let Some(b) = &backup {
            let _ = fs::copy(b, "compose.trial.yaml");
        }
        up(&trial, &["oauth2-proxy", "oauth2-proxy-agent"]);
        std::process::exit(1);
    }

    // 2) staging gate
    up(&trial, &["oauth2-proxy"]);
    if !wait_ping(14180) {
        L!("FAIL staging gate; restoring");
        if let Some(b) = &backup {
            let _ = fs::copy(b, "compose.trial.yaml");
        }
        up(&trial, &["oauth2-proxy"]);
        std::process::exit(1);
    }
    L!("staging gate OK");

    // 3) agent gate
    up(&trial, &["oauth2-proxy-agent"]);
    if !wait_ping(14181) {
        L!("FAIL agent gate; restoring");
        if let Some(b) = &backup {
            let _ = fs::copy(b, "compose.trial.yaml");
        }
        up(&trial, &["oauth2-proxy", "oauth2-proxy-agent"]);
        std::process::exit(1);
    }
    L!("agent gate OK");

    let code = curl_code("http://127.0.0.1:14445/");
    if code == "302" {
        L!("entry 8445 OK");
    } else {
        L!("WARN entry 8445 unexpected");
    }

    L!("apply-strict-issuer done {}", run_date(&["-Is"]));
}

fn up(trial: &str, services: &[&str]) {
    let mut cmd = Command::new("docker");
    cmd.args(["compose", "-p", "dsh-passkey-trial", "--project-directory", trial, "-f", "compose.trial.yaml", "-f", "compose.trial.override.yaml", "up", "-d", "--force-recreate"]);
    for s in services {
        cmd.arg(s);
    }
    let _ = cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

fn wait_ping(port: u16) -> bool {
    for _ in 0..40 {
        let code = curl_code(&format!("http://127.0.0.1:{}/ping", port));
        if code == "200" {
            return true;
        }
        thread::sleep(Duration::from_secs(1));
    }
    false
}

fn curl_code(url: &str) -> String {
    Command::new("curl")
        .args(["-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "2", url])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn latest_backup(prefix: &str) -> Option<String> {
    let mut best: Option<(String, std::time::SystemTime)> = None;
    if let Ok(rd) = fs::read_dir(".") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(prefix) {
                let mt = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                if best.as_ref().map(|b| mt > b.1).unwrap_or(true) {
                    best = Some((name, mt));
                }
            }
        }
    }
    best.map(|b| b.0)
}

fn run_date(fmt: &[&str]) -> String {
    Command::new("date").args(fmt).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}