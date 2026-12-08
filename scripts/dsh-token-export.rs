#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// Publish the DSH launch token that Caddy injects into "/".
// The token exists only in the dsh-web-agentrouter startup line, so this reads
// the newest one. An empty or malformed extraction keeps the previous file:
// Caddy injects whatever is here, and a bad value makes DSH reject the launch
// (the "Connect to this Host" screen) even for an authenticated browser.
// 元: dsh-token-export.sh

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::process::Command;

fn run_stdout(cmd: &str, args: &[&str]) -> String {
    match Command::new(cmd).args(args).output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    }
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let unit = env::var("DSH_TOKEN_UNIT").unwrap_or_else(|_| "dsh-web-agentrouter".to_string());
    let out = env::var("DSH_TOKEN_FILE").unwrap_or_else(|_| {
        format!(
            "{}/document/deepseek-harness/default-workspace/passkey-gateway/trial/caddy/dsh-token.txt",
            home
        )
    });

    // 現プロセスの起動以降の行だけを見る（再起動直後に旧トークンを拾わない）
    let start = run_stdout(
        "systemctl",
        &["--user", "show", "-p", "ExecMainStartTimestamp", "--value", &unit],
    );
    let start = start.trim();
    let since = if start.is_empty() {
        String::new()
    } else {
        run_stdout("date", &["-d", start, "-Iseconds"]).trim().to_string()
    };

    let mut args: Vec<&str> = vec!["--user", "-u", &unit];
    if !since.is_empty() {
        args.push("--since");
        args.push(&since);
    }
    args.extend(["--no-pager", "-o", "cat", "--grep", "dsh web:", "-n", "1"]);
    let journal = run_stdout("journalctl", &args);
    let line = journal.lines().last().unwrap_or("");

    if line.is_empty() {
        eprintln!("no launch line for {} yet; keeping the previous token", unit);
        return;
    }

    let token = match line.rsplit_once("token=") {
        Some((_, rest)) => rest,
        None => line,
    };
    let token = match token.find(char::is_whitespace) {
        Some(idx) => &token[..idx],
        None => token,
    };

    // DSH tokens are URL-safe. Reject anything else instead of publishing garbage,
    // and never publish an empty value.
    let url_safe = token
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '~' | '-'));
    if token.is_empty() || !url_safe {
        eprintln!("extracted token failed validation; keeping the previous token");
        return;
    }
    if token.len() < 16 {
        eprintln!("extracted token is implausibly short; keeping the previous token");
        return;
    }

    // Publish in place, never by rename. The Caddy container bind-mounts this exact
    // path, and a bind mount pins the inode it resolved when the container started:
    // `mv` would swap in a new inode that the container never sees, so it would keep
    // serving a stale token forever (observed 2026-12-01: container served a token
    // from two days earlier). Truncating and rewriting keeps the inode stable.
    if !Path::new(&out).exists() {
        eprintln!(
            "token file {} is missing; create it once so the bind mount can see it",
            out
        );
        std::process::exit(1);
    }

    let written = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&out)
        .and_then(|mut file| file.write_all(format!("{}\n", token).as_bytes()));
    if written.is_err() {
        eprintln!("writing {} failed", out);
        std::process::exit(1);
    }
    if fs::set_permissions(&out, fs::Permissions::from_mode(0o600)).is_err() {
        eprintln!("chmod 600 {} failed", out);
    }

    let inode = fs::metadata(&out).map(|m| m.ino()).unwrap_or(0);
    let sha_out = run_stdout("sha256sum", &[&out]);
    let sha = sha_out.split_whitespace().next().unwrap_or("");
    let sha12: String = sha.chars().take(12).collect();
    println!("token published: {} chars, inode={}, sha256={}", token.len(), inode, sha12);
}
