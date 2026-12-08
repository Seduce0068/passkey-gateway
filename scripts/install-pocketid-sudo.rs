#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Pocket ID device flow を sudo PAM に組み込むインストーラ（既定は乾燥実行）
// 前提: /etc/pocketid-sudo.conf に client_id 等を設定済みであること

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};

const CONF: &str = "/etc/pocketid-sudo.conf";
const PAM: &str = "/etc/pam.d/sudo";
const DEST: &str = "/usr/local/sbin/pocketid-sudo";
const HOWDY_LINE: &str = "auth sufficient /usr/lib/security/howdy/pam_howdy.so";
const INSERT_LINE: &str = "auth sufficient pam_exec.so seteuid /usr/local/sbin/pocketid-sudo";

fn main() {
    let apply = env::args().nth(1).as_deref() == Some("--apply");
    let source = script_dir().join("pocketid-sudo");
    let stamp = date_stamp();

    if apply && !is_root() {
        eprintln!("rootで実行してください（sudo）");
        exit(1);
    }
    if !source.is_file() {
        eprintln!("ERROR: {} がありません", source.display());
        exit(1);
    }
    if !Path::new(CONF).is_file() {
        eprintln!("ERROR: {CONF} がありません。pocketid-sudo.conf.example を元に作成してください");
        exit(1);
    }
    let unset_client = fs::read_to_string(CONF)
        .map(|text| text.contains("<CLIENT_ID>"))
        .unwrap_or(false);
    if unset_client {
        eprintln!(
            "ERROR: client_id が未設定です（<CLIENT_ID>）。Pocket IDで公開クライアントを作成して設定してください"
        );
        exit(1);
    }
    let python_ready = Command::new("python3")
        .args(["-c", "import jwt, cryptography"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !python_ready {
        eprintln!("ERROR: python3-jwt / cryptography が必要です");
        exit(1);
    }

    println!("== 1. 配置計画 ==");
    println!("  install -o root -g root -m 0700 {} {DEST}", source.display());
    println!("  backup: {PAM} -> {PAM}.bak-{stamp}");
    println!("  add: {INSERT_LINE} (pam_howdyの直後)");

    if !apply {
        println!("乾燥実行のみ。--apply で実行してください。");
        return;
    }

    checked(
        Command::new("install")
            .args(["-o", "root", "-g", "root", "-m", "0700"])
            .arg(&source)
            .arg(DEST),
    );
    checked(Command::new("cp").args(["-a", PAM, &format!("{PAM}.bak-{stamp}")]));
    if let Err(message) = update_pam() {
        eprintln!("{message}");
        exit(1);
    }
    println!("  PAM updated (face -> passkey -> password)");
    println!("== 2. 設定確認 ==");
    show_pam_lines();
    println!("== 3. テスト方法 ==");
    println!("  別ターミナルで: sudo -k; sudo true");
    println!("  → URL/コードが表示されるのでスマホでパスキー承認");
}

fn script_dir() -> PathBuf {
    let script = env::var("RUST_SCRIPT_PATH")
        .ok()
        .or_else(|| env::args().next())
        .unwrap_or_default();
    PathBuf::from(script)
        .parent()
        .map(|parent| parent.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim() == "0")
        .unwrap_or(false)
}

fn date_stamp() -> String {
    Command::new("date")
        .arg("+%Y%m%d-%H%M%S")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_else(|_| "00000000-000000".to_string())
}

fn checked(command: &mut Command) {
    match command.status() {
        Ok(status) if status.success() => {}
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("install-pocketid-sudo: {error}");
            exit(127);
        }
    }
}

fn update_pam() -> Result<(), String> {
    let content = fs::read_to_string(PAM).map_err(|error| error.to_string())?;
    let mut lines: Vec<String> = content.lines().map(|line| line.to_string()).collect();
    lines.retain(|line| !line.contains("pocketid-sudo"));
    let index = lines
        .iter()
        .position(|line| line.contains(HOWDY_LINE))
        .ok_or_else(|| "pam_howdy line not found".to_string())?;
    lines.insert(index + 1, INSERT_LINE.to_string());
    fs::write(PAM, lines.join("\n") + "\n").map_err(|error| error.to_string())
}

fn show_pam_lines() {
    if let Ok(content) = fs::read_to_string(PAM) {
        for (index, line) in content.lines().enumerate() {
            if line.contains("pam_exec") || line.contains("pam_howdy") {
                println!("  {}:{}", index + 1, line);
            }
        }
    }
}
