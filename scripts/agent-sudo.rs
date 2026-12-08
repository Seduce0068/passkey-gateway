#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::Write;
use std::process::Command;
use std::thread;
use std::time::Duration;

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: agent-sudo.sh <urlfile> -- <command...>");
        std::process::exit(1);
    }
    let urlfile = args.remove(0);
    if args.first().map(|s| s.as_str()) == Some("--") {
        args.remove(0);
    }
    let start = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let _ = fs::remove_file(&urlfile);

    // cmd=$(printf '%q ' "$@")
    let qout = Command::new("bash")
        .arg("-c")
        .arg("printf '%q ' \"$@\"")
        .arg("bash")
        .args(&args)
        .output();
    let cmd = match qout {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => String::new(),
    };

    let mut child = match Command::new("script")
        .args(["-qec", &format!("sudo -k -- {}", cmd), "/dev/null"])
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            std::process::exit(1);
        }
    };

    let mut url = String::new();
    for _ in 0..40 {
        let path = "/run/pocketid-sudo/latest";
        if let Ok(meta) = fs::metadata(path) {
            if let Ok(mtime) = meta.modified() {
                let m = mtime.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                if m >= start {
                    let _ = fs::copy(path, &urlfile);
                    if let Ok(content) = fs::read_to_string(path) {
                        url = content.lines().next().unwrap_or("").to_string();
                    }
                    break;
                }
            }
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        thread::sleep(Duration::from_secs(1));
    }

    let status = child.wait();
    let rc = status.ok().and_then(|s| s.code()).unwrap_or(1);

    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&urlfile)
        .ok();
    if let Some(fh) = f.as_mut() {
        let _ = writeln!(fh, "rc={}", rc);
        if !url.is_empty() {
            let _ = writeln!(fh, "url={}", url);
        }
    }
    std::process::exit(rc);
}