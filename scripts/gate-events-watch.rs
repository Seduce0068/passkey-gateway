#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// ゲート系コンテナの生成・停止・削除を永続ログに残し、停止時に通知する。
//
// 目的: `docker compose down` や `up -d --force-recreate` のような
// 「入口 Caddy が数秒〜数十秒消える」操作を事後に追跡できるようにする。
// Caddyfile だけの変更は `scripts/gate-reload.sh`（無停止）を使い、この経路を踏まない。
// 元: gate-events-watch.sh

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn script_root() -> PathBuf {
    let arg0 = env::args_os().next().unwrap_or_default();
    let path = PathBuf::from(arg0);
    let absolute = if path.is_absolute() {
        path
    } else {
        env::current_dir().unwrap_or_default().join(path)
    };
    let parent = absolute.parent().map(Path::to_path_buf).unwrap_or_default();
    fs::canonicalize(parent.join("..")).unwrap_or(parent)
}

fn date_is() -> String {
    match Command::new("date").arg("-Is").output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

fn is_executable(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn log_line(log: &str, text: &str) {
    if let Ok(meta) = fs::metadata(log) {
        if meta.len() > 524288 {
            let _ = fs::rename(log, format!("{}.1", log));
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(file, "{}", text);
    }
}

fn main() {
    let root = script_root();
    let log = env::var("GATE_EVENTS_LOG")
        .unwrap_or_else(|_| root.join("docs/gate-events.log").to_string_lossy().into_owned());
    let notify = env::var("GATE_EVENTS_NOTIFY")
        .unwrap_or_else(|_| format!("{}/.local/bin/dsh-notify.sh", env::var("HOME").unwrap_or_default()));
    let projects = env::var("GATE_EVENTS_PROJECTS")
        .unwrap_or_else(|_| "dsh-passkey-login dsh-passkey-trial dsh-passkey-register".to_string());

    let mut args: Vec<String> = vec!["events".into(), "--filter".into(), "type=container".into()];
    for project in projects.split_whitespace() {
        args.push("--filter".into());
        args.push(format!("label=com.docker.compose.project={}", project));
    }
    args.push("--format".into());
    args.push(
        "{{.Time}} {{.Action}} {{.Actor.Attributes.name}} project={{index .Actor.Attributes \"com.docker.compose.project\"}} exit={{.Actor.Attributes.exitCode}}"
            .into(),
    );

    log_line(&log, &format!("watcher started pid={} at {}", std::process::id(), date_is()));

    let mut status = 1;
    if let Ok(mut child) = Command::new("docker")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(stdout) = child.stdout.take() {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                log_line(&log, &line);
                let stopped = [" die ", " kill ", " destroy ", " stop "]
                    .iter()
                    .any(|marker| line.contains(marker));
                if stopped && is_executable(&notify) {
                    // 通知は固定タイトル（dsh-notify 側のクールダウンで連続分を 1 通に畳む）
                    let _ = Command::new(&notify)
                        .arg("DSH gate container stopped")
                        .arg("high")
                        .arg(format!(
                            "{} — 意図した操作か確認してください（設定変更なら scripts/gate-reload.sh）",
                            line
                        ))
                        .status();
                }
            }
        }
        status = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
    }

    log_line(&log, &format!("docker events ended at {} (exit={})", date_is(), status));
    std::process::exit(1);
}
