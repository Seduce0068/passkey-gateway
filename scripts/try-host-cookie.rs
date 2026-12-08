#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// __Host- Cookie 接頭辞を試す / 戻す。
//   try-host-cookie.rs apply    接頭辞を付けて再作成（ブラウザでログイン確認）
//   try-host-cookie.rs revert   元の名前に戻す（即復旧）
//   try-host-cookie.rs status   現在の設定とコンテナの実値を表示

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

const AGENT_COOKIE: &str = "--cookie-name=dsh-passkey-agent";
const CODE_COOKIE: &str = "--cookie-name=dsh-passkey-code";
const HOST_AGENT_COOKIE: &str = "--cookie-name=__Host-dsh-passkey-agent";
const HOST_CODE_COOKIE: &str = "--cookie-name=__Host-dsh-passkey-code";

fn main() {
    let script = env::args().next().unwrap_or_default();
    let trial = script_dir().parent().unwrap_or(Path::new(".")).join("trial");
    let compose = trial.join("compose.trial.yaml");
    let command = env::args().nth(1).unwrap_or_else(|| "status".to_string());
    match command.as_str() {
        "apply" => apply(&compose, &trial, &script),
        "revert" => revert(&compose, &trial),
        "status" => status(&compose),
        _ => {
            eprintln!("usage: {script} {{apply|revert|status}}");
            std::process::exit(2);
        }
    }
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

fn apply(compose: &Path, trial: &Path, script: &str) {
    let backup = format!("{}.cookiebak", compose.display());
    checked(Command::new("cp").arg("-a").arg(compose).arg(&backup));
    let text = read_compose(compose);
    let updated = text
        .replace(AGENT_COOKIE, HOST_AGENT_COOKIE)
        .replace(CODE_COOKIE, HOST_CODE_COOKIE);
    write_compose(compose, &updated);
    compose_up(trial);
    sleep(Duration::from_secs(6));
    eprintln!("適用しました: {}", cookie_names(compose));
    eprintln!();
    eprintln!("次の 2 点をブラウザで確認してください:");
    eprintln!("  1. https://app.serpent.pp.ua/ にパスキーでログインできる");
    eprintln!("  2. https://code.serpent.pp.ua/ にパスキーでログインできる");
    eprintln!();
    eprintln!("問題があれば即戻してください: {script} revert");
}

fn revert(compose: &Path, trial: &Path) {
    let backup = format!("{}.cookiebak", compose.display());
    if Path::new(&backup).is_file() {
        checked(Command::new("cp").arg("-a").arg(&backup).arg(compose));
    } else {
        let text = read_compose(compose);
        let updated = text
            .replace(HOST_AGENT_COOKIE, AGENT_COOKIE)
            .replace(HOST_CODE_COOKIE, CODE_COOKIE);
        write_compose(compose, &updated);
    }
    compose_up(trial);
    sleep(Duration::from_secs(6));
    eprintln!("戻しました: {}", cookie_names(compose));
}

fn status(compose: &Path) {
    eprintln!("設定: {}", cookie_names(compose));
    for container in ["oauth2-proxy-agent", "oauth2-proxy-code"] {
        eprint!("  {container:<24} ");
        let output = Command::new("docker")
            .args([
                "inspect",
                &format!("dsh-passkey-trial-{container}-1"),
                "--format",
                "{{range .Config.Cmd}}{{println .}}{{end}}",
            ])
            .stderr(Stdio::null())
            .output();
        let text = match output {
            Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).to_string(),
            _ => String::new(),
        };
        let matches = cookie_matches(&text);
        if matches.is_empty() {
            eprintln!("未起動");
        } else {
            for value in matches {
                eprintln!("{value}");
            }
        }
    }
}

fn compose_up(trial: &Path) {
    checked(
        Command::new("docker")
            .current_dir(trial)
            .args([
                "compose",
                "-f",
                "compose.trial.yaml",
                "-f",
                "compose.trial.override.yaml",
                "up",
                "-d",
                "oauth2-proxy-agent",
                "oauth2-proxy-code",
            ])
            .stdout(Stdio::null()),
    );
}

fn read_compose(compose: &Path) -> String {
    match fs::read_to_string(compose) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("try-host-cookie: {error}");
            std::process::exit(1);
        }
    }
}

fn write_compose(compose: &Path, text: &str) {
    if let Err(error) = fs::write(compose, text) {
        eprintln!("try-host-cookie: {error}");
        std::process::exit(1);
    }
}

// grep -o -- '--cookie-name=[A-Za-z0-9_-]*' 相当。
fn cookie_matches(text: &str) -> Vec<String> {
    const NEEDLE: &str = "--cookie-name=";
    let mut matches = Vec::new();
    let mut rest = text;
    while let Some(position) = rest.find(NEEDLE) {
        let tail = &rest[position + NEEDLE.len()..];
        let end = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(tail.len());
        matches.push(format!("{NEEDLE}{}", &tail[..end]));
        rest = &tail[end..];
    }
    matches
}

// sed 's/.*=//' | paste -sd, -
fn cookie_names(compose: &Path) -> String {
    let text = fs::read_to_string(compose).unwrap_or_default();
    cookie_matches(&text)
        .iter()
        .map(|value| value.rsplit('=').next().unwrap_or_default().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn checked(command: &mut Command) {
    match command.status() {
        Ok(status) if status.success() => {}
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("try-host-cookie: {error}");
            std::process::exit(127);
        }
    }
}
