#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut apply = 0i32;
    if args.first().map(|s| s.as_str()) == Some("--apply") {
        apply = 1;
    }
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let ts = run_date(&["+%Y%m%d-%H%M%S"]);

    if apply == 1 {
        let uid = run_output("id", &["-u"]).trim().to_string();
        if uid != "0" {
            eprintln!("rootで実行してください");
            std::process::exit(1);
        }
    }

    let run = |apply: i32, cmd_str: &str, f: &dyn Fn() -> bool| {
        if apply == 1 {
            print!("+ {}\n", cmd_str);
            let _ = f();
        } else {
            println!("DRY: {}", cmd_str);
        }
    };

    println!("== 1. SMART月次タイマー ==");
    run(apply, &format!("install -o root -g root -m 0700 {}/scripts/dsh-smart-check.sh /usr/local/sbin/dsh-smart-check", root), &|| {
        Command::new("install").args(["-o","root","-g","root","-m","0700",&format!("{}/scripts/dsh-smart-check.sh",root),"/usr/local/sbin/dsh-smart-check"]).status().map(|s|s.success()).unwrap_or(false)
    });
    run(apply, &format!("install -o root -g root -m 0644 {}/systemd/dsh-smart-check.service /etc/systemd/system/dsh-smart-check.service", root), &|| {
        Command::new("install").args(["-o","root","-g","root","-m","0644",&format!("{}/systemd/dsh-smart-check.service",root),"/etc/systemd/system/dsh-smart-check.service"]).status().map(|s|s.success()).unwrap_or(false)
    });
    run(apply, &format!("install -o root -g root -m 0644 {}/systemd/dsh-smart-check.timer /etc/systemd/system/dsh-smart-check.timer", root), &|| {
        Command::new("install").args(["-o","root","-g","root","-m","0644",&format!("{}/systemd/dsh-smart-check.timer",root),"/etc/systemd/system/dsh-smart-check.timer"]).status().map(|s|s.success()).unwrap_or(false)
    });
    if apply == 1 {
        let _ = Command::new("systemctl").arg("daemon-reload").status();
        let _ = Command::new("systemctl").args(["enable","--now","dsh-smart-check.timer"]).status();
        let _ = Command::new("systemctl").args(["start","dsh-smart-check.service"]).status();
    }

    println!("== 2. バックアップKEEP=14（root-helper） ==");
    run(apply, &format!("cp -a /usr/local/sbin/dsh-root-helper /usr/local/sbin/dsh-root-helper.bak-{}", ts), &|| {
        Command::new("cp").args(["-a","/usr/local/sbin/dsh-root-helper",&format!("/usr/local/sbin/dsh-root-helper.bak-{}",ts)]).status().map(|s|s.success()).unwrap_or(false)
    });
    run(apply, &format!("install -o root -g root -m 0700 {}/scripts/root-helper.sh /usr/local/sbin/dsh-root-helper", root), &|| {
        Command::new("install").args(["-o","root","-g","root","-m","0700",&format!("{}/scripts/root-helper.sh",root),"/usr/local/sbin/dsh-root-helper"]).status().map(|s|s.success()).unwrap_or(false)
    });

    println!("== 3. QPM3自動アップグレード停止（cronバックアップ） ==");
    if apply == 1 {
        let cron = "/etc/cron.d/qpm3cronjob";
        let _ = Command::new("cp").args(["-a", cron, &format!("{}.bak-{}", cron, ts)]).status();
        // check grep
        let grep_out = Command::new("grep").args(["-q", "^# .*--upgrade --auto", cron]).status();
        if grep_out.map(|s| s.success()).unwrap_or(false) {
            println!("  既に停止済み");
        } else {
            // sed -E -i 's@^(2 \*/2 \* \* \* root sleep.*--upgrade --auto.*)$@# [disabled 2026-11-11: vendor auto-upgrade -> manual monthly] \1@'
            let _ = Command::new("sed").args(["-E", "-i", "s@^(2 \\*/2 \\* \\* \\* root sleep.*--upgrade --auto.*)$@# [disabled 2026-11-11: vendor auto-upgrade -> manual monthly] \\1@", cron]).status();
            println!("  自動アップグレード行をコメントアウト");
        }
    } else {
        println!("DRY: qpm3cronjobの --upgrade --auto 行をコメントアウト");
    }

    println!("== 4. QPM3待受18555の遮断 ==");
    if apply == 1 {
        let already = if let Ok(o) = Command::new("ufw").arg("status").output() {
            let s = String::from_utf8_lossy(&o.stdout);
            s.lines().any(|l| l.trim_start().starts_with("18555/tcp") && l.contains("DENY"))
        } else { false };
        if already {
            println!("  既にDENY");
        } else {
            let _ = Command::new("ufw").args(["deny", "18555/tcp"]).status();
            println!("  ufw deny追加");
        }
    } else {
        println!("DRY: ufw deny 18555/tcp");
    }

    println!("== 5. 確認 ==");
    if apply == 1 {
        let _ = Command::new("systemctl").args(["list-timers","dsh-smart-check.timer","--no-pager"]).status();
        let _ = Command::new("systemctl").args(["is-enabled","dsh-smart-check.timer"]).status();
        let _ = Command::new("systemctl").args(["is-active","dsh-smart-check.timer"]).status();
        // ls smart logs
        let _ = Command::new("bash").arg("-c").arg("ls -1t /var/log/dsh-smart/smart-*.txt 2>/dev/null | head -n 2").status();
        let _ = Command::new("grep").args(["-n","upgrade --auto","/etc/cron.d/qpm3cronjob"]).status();
        let _ = Command::new("bash").arg("-c").arg("ufw status numbered 2>/dev/null | grep 18555 || true").status();
    }
    println!("== DONE ==");
}

fn run_date(fmt: &[&str]) -> String {
    Command::new("date").args(fmt).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn run_output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}