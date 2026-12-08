#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut apply = 0i32;
    if args.first().map(|s| s.as_str()) == Some("--apply") {
        apply = 1;
    }

    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let pam = "/etc/pam.d/sudo".to_string();
    let howdy = "/etc/howdy/config.ini".to_string();

    let ts = run_date(&["+%Y%m%d-%H%M%S"]);

    if apply == 1 {
        let uid = run_cmd_output("id", &["-u"]);
        let uid = uid.trim();
        if uid != "0" {
            eprintln!("rootで実行してください");
            std::process::exit(1);
        }
    }

    println!("== 1. howdy timeout 120 -> 20 ==");
    if apply == 1 {
        let _ = Command::new("cp").args(["-a", &howdy, &format!("{}.bak-{}", howdy, ts)]).status();
        // sed -i 's/^timeout = 120/timeout = 20/'
        let _ = Command::new("sed").args(["-i", "s/^timeout = 120/timeout = 20/", &howdy]).status();
        let _ = Command::new("grep").args(["-n", "^timeout", &howdy]).status();
    } else {
        println!("  DRY: sed -i 's/^timeout = 120/timeout = 20/' {}", howdy);
    }

    println!("== 2. スクリプト更新（リクエスト公開・syslog対応） ==");
    if apply == 1 {
        let src = format!("{}/scripts/pocketid-sudo", root);
        let _ = Command::new("install")
            .args(["-o", "root", "-g", "root", "-m", "0700", &src, "/usr/local/sbin/pocketid-sudo"])
            .status();
        eprintln!("  installed /usr/local/sbin/pocketid-sudo");
    } else {
        println!("  DRY: install -o root -g root -m 0700 {}/scripts/pocketid-sudo /usr/local/sbin/pocketid-sudo", root);
    }

    println!("== 3. PAM: face -> passkey(seteuid) -> password ==");
    if apply == 1 {
        let _ = Command::new("cp").args(["-a", &pam, &format!("{}.bak-{}", pam, ts)]).status();
        // python edit
        if let Ok(content) = fs::read_to_string(&pam) {
            let lines: Vec<&str> = content.lines().filter(|l| !l.contains("pocketid-sudo")).collect();
            let insert = "auth sufficient pam_exec.so seteuid /usr/local/sbin/pocketid-sudo";
            let mut out_lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
            let mut found = false;
            for i in 0..out_lines.len() {
                if out_lines[i].contains("pam_howdy.so") {
                    out_lines.insert(i + 1, insert.to_string());
                    found = true;
                    break;
                }
            }
            if !found {
                eprintln!("pam_howdy line not found");
                std::process::exit(1);
            }
            let _ = fs::write(&pam, out_lines.join("\n") + "\n");
        }
        eprintln!("  --- 結果");
        let _ = Command::new("grep").args(["-n", "pam_exec\\|pam_howdy", &pam]).status();
    } else {
        println!("  DRY: pocketid行を削除し、pam_howdyの直後に seteuid 付きで追加");
    }

    println!("== 4. 確認方法 ==");
    println!("  sudo -k; sudo true   # 顔認証(20s) -> パスキーURL -> パスワード の順");
    println!("  # 出先/SSHでは顔認証が失敗した後、Pocket IDのURLとコードが表示される");
}

fn run_date(fmt: &[&str]) -> String {
    Command::new("date").args(fmt).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn run_cmd_output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}