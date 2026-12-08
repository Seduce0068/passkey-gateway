#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = script_root();
    let src = format!("{}/register/pocket-id.env", root);
    let out = args.first().cloned().unwrap_or_else(|| format!("{}/ENCRYPTION_KEY.age", env::var("HOME").unwrap_or_default()));

    if fs::metadata(&src).is_err() {
        eprintln!("ERROR: {} が読めません", src);
        std::process::exit(1);
    }
    // read ENCRYPTION_KEY
    let content = fs::read_to_string(&src).unwrap_or_default();
    let mut key = String::new();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("ENCRYPTION_KEY=") {
            key = rest.to_string();
            break;
        }
    }
    // grep -E '^ENCRYPTION_KEY=' | head -n1 | cut -d= -f2-
    // Our strip gives rest after first =, but if value has = keep. Good.
    if key.is_empty() {
        // maybe line has spaces? try contains
        for line in content.lines() {
            if line.starts_with("ENCRYPTION_KEY=") {
                key = line["ENCRYPTION_KEY=".len()..].to_string();
                break;
            }
        }
    }
    if key.is_empty() {
        eprintln!("ERROR: ENCRYPTION_KEY が見つかりません");
        std::process::exit(1);
    }

    // read passphrases
    // stty -echo
    let _ = Command::new("stty").arg("-echo").status();
    print!("パスフレーズ（12 文字以上）: ");
    let _ = io::stdout().flush();
    let mut pass1 = String::new();
    let _ = io::stdin().read_line(&mut pass1);
    pass1 = pass1.trim_end_matches('\n').trim_end_matches('\r').to_string();
    let _ = Command::new("stty").arg("echo").status();
    eprintln!();

    let _ = Command::new("stty").arg("-echo").status();
    print!("確認のため再入力: ");
    let _ = io::stdout().flush();
    let mut pass2 = String::new();
    let _ = io::stdin().read_line(&mut pass2);
    pass2 = pass2.trim_end_matches('\n').trim_end_matches('\r').to_string();
    let _ = Command::new("stty").arg("echo").status();
    eprintln!();

    if pass1 != pass2 {
        eprintln!("ERROR: 一致しません");
        std::process::exit(1);
    }
    if pass1.len() < 12 {
        eprintln!("ERROR: 短すぎます");
        std::process::exit(1);
    }

    // age --passphrase --output out, stdin plaintext
    let mut child = match Command::new("age")
        .args(["--passphrase", "--output", &out])
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => {
            eprintln!("ERROR: age が必要です（sudo apt install age）");
            std::process::exit(1);
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = write!(stdin, "ENCRYPTION_KEY={}\n", key);
    }
    let status = child.wait();
    if !status.map(|s| s.success()).unwrap_or(false) {
        eprintln!("ERROR: age が必要です（sudo apt install age）");
        std::process::exit(1);
    }
    let _ = Command::new("chmod").args(["600", &out]).status();
    eprintln!("暗号化ファイルを作成: {}", out);
    eprintln!("次に、このファイルをこのマシン以外の媒体（USB・クラウド・パスワードマネージャ）へ移してください。");
    eprintln!("復号: age --decrypt {}", out);
}

fn script_root() -> String {
    let args: Vec<String> = std::env::args().collect();
    let script = args.first().cloned().unwrap_or_default();
    let script_dir = std::path::PathBuf::from(&script).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let root = script_dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    root.display().to_string()
}