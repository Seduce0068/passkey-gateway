#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// ゲート一式をシステムサービスへ移行し、dockerグループ依存を外す。
// 使い方（rootで実行）:
//   sudo migrate-to-system-service.rs [--remove-docker-group]

use std::env;
use std::fs;
use std::process::{Command, Stdio, exit};
use std::thread::sleep;
use std::time::Duration;

const PUBLIC_HOST: &str = "app.serpent.pp.ua";
const UNIT_PATH: &str = "/etc/systemd/system/dsh-passkey-stack.service";

fn main() {
    if !is_root() {
        eprintln!("rootで実行してください");
        exit(1);
    }
    let home = env::var("HOME").unwrap_or_default();
    let user = env::var("USER").unwrap_or_default();
    let root = format!("{home}/document/deepseek-harness/default-workspace/passkey-gateway");
    let remove_docker = env::args().nth(1).as_deref() == Some("--remove-docker-group");

    println!("=== 1. helper を更新 ===");
    checked(
        Command::new("install")
            .args(["-o", "root", "-g", "root", "-m", "0700"])
            .arg(format!("{root}/scripts/root-helper.sh"))
            .arg("/usr/local/sbin/dsh-root-helper"),
    );

    println!("=== 2. システムunitを作成 ===");
    let unit = format!(
        "[Unit]\n\
         Description=DSH passkey gate stack (Pocket ID + entry Caddy + auth gates)\n\
         After=network-online.target docker.service\n\
         Wants=network-online.target docker.service\n\
         \n\
         [Service]\n\
         Type=oneshot\n\
         RemainAfterExit=yes\n\
         ExecStart={root}/scripts/start-gate-stack.sh\n\
         TimeoutStartSec=300\n\
         SuccessExitStatus=0\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n"
    );
    if let Err(error) = fs::write(UNIT_PATH, unit) {
        eprintln!("migrate-to-system-service: {error}");
        exit(1);
    }
    checked(Command::new("systemctl").arg("daemon-reload"));
    checked(
        Command::new("systemctl")
            .args(["enable", "dsh-passkey-stack.service"])
            .stdout(Stdio::null()),
    );

    println!("=== 3. user unit を停止・無効化 ===");
    let _ = user_systemctl(&user, &["stop", "dsh-passkey-stack.service"]);
    let _ = user_systemctl(&user, &["disable", "dsh-passkey-stack.service"]);

    println!("=== 4. システムunitで起動 ===");
    let started = Command::new("systemctl")
        .args(["start", "dsh-passkey-stack.service"])
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !started {
        println!("失敗: user unit へ戻します");
        match user_systemctl(&user, &["enable", "--now", "dsh-passkey-stack.service"]) {
            Ok(status) if status.success() => {}
            Ok(status) => exit(status.code().unwrap_or(1)),
            Err(error) => {
                eprintln!("migrate-to-system-service: {error}");
                exit(127);
            }
        }
        exit(1);
    }

    let mut ok = false;
    for second in 1..=60 {
        let a = http_code("http://127.0.0.1:14180/ping", 2);
        let b = http_code("http://127.0.0.1:14181/ping", 2);
        let c = http_code("http://127.0.0.1:14182/ping", 2);
        if format!("{a}{b}{c}") == "200200200" {
            ok = true;
            println!("復旧: {second}s");
            break;
        }
        sleep(Duration::from_secs(1));
    }
    if !ok {
        println!("検証失敗: ロールバックします");
        let _ = Command::new("systemctl")
            .args(["stop", "dsh-passkey-stack.service"])
            .status();
        let _ = user_systemctl(&user, &["enable", "--now", "dsh-passkey-stack.service"]);
        exit(1);
    }

    println!("=== 5. 入口確認 ===");
    for url in [
        format!("https://{PUBLIC_HOST}/"),
        format!("https://{PUBLIC_HOST}:8445/"),
        format!("https://{PUBLIC_HOST}:8443/.well-known/openid-configuration"),
    ] {
        println!("  {:<62} -> {}", url, http_code(&url, 8));
    }

    if remove_docker {
        println!("=== 6. {user} を docker グループから外す ===");
        checked(Command::new("gpasswd").args(["-d", &user, "docker"]));
        println!("※ 反映には再ログイン（または newgrp）が必要。旧シェルでは docker が使える場合があります。");
    }
    println!("完了。再起動後はシステムunitが自動起動します。");
}

fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim() == "0")
        .unwrap_or(false)
}

fn checked(command: &mut Command) {
    match command.status() {
        Ok(status) if status.success() => {}
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("migrate-to-system-service: {error}");
            exit(127);
        }
    }
}

fn user_systemctl(user: &str, args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    Command::new("sudo")
        .args(["-u", user, "XDG_RUNTIME_DIR=/run/user/1000", "systemctl", "--user"])
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
}

fn http_code(url: &str, max_time: u32) -> String {
    let output = Command::new("curl")
        .args([
            "-q",
            "--noproxy",
            "*",
            "-s",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "--max-time",
            &max_time.to_string(),
        ])
        .arg(url)
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}
