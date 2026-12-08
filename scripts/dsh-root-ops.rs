#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::Write;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().cloned().unwrap_or_default();

    let logdir = "/var/log/dsh-root-ops";
    let _ = fs::create_dir_all(logdir);
    let _ = Command::new("chmod").args(["0750", logdir]).status();

    let log = |msg: &str| {
        let _ = Command::new("logger")
            .args(["-t", "dsh-root-ops", &format!("{}: {}", cmd, msg)])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    };

    match cmd.as_str() {
        "journal-vacuum" => {
            log("start");
            let out = Command::new("journalctl").arg("--vacuum-size=1G").output();
            if let Ok(o) = out {
                let s = String::from_utf8_lossy(&o.stdout);
                let lines: Vec<&str> = s.lines().collect();
                let n = lines.len();
                for l in &lines[n.saturating_sub(3)..] {
                    println!("{}", l);
                }
            }
            log("done");
        }
        "smart-check" => {
            log("start");
            let ts = run_date(&["+%Y%m%d-%H%M%S"]);
            let outpath = format!("{}/smart-{}.txt", logdir, ts);
            let mut f = fs::File::create(&outpath).unwrap();
            let _ = writeln!(f, "{}", run_date(&["-Is"]));
            // smartctl -a /dev/sda
            let _ = writeln!(f, "");
            let o1 = Command::new("smartctl").args(["-a", "/dev/sda"]).output();
            if let Ok(o) = o1 { let _ = f.write_all(&o.stdout); let _ = f.write_all(&o.stderr); }
            let _ = writeln!(f, "");
            let o2 = Command::new("smartctl").args(["-a", "/dev/nvme0"]).output();
            if let Ok(o) = o2 { let _ = f.write_all(&o.stdout); let _ = f.write_all(&o.stderr); }
            drop(f);
            let _ = Command::new("chown").args(["root:adm", &outpath]).status();
            let _ = Command::new("chmod").args(["0640", &outpath]).status();
            println!("saved: {}", outpath);
            log(&format!("saved {}", outpath));
        }
        "warp-key-refresh" => {
            log("start");
            let tmp = format!("/tmp/warp-{}.asc", std::process::id());
            let _ = Command::new("curl").args(["-fsSL", "https://releases.warp.dev/linux/keys/warp.asc", "-o", &tmp]).status();
            // gpg --dearmor < tmp > /etc/apt/trusted.gpg.d/warpdotdev.gpg
            if let Ok(data) = fs::read(&tmp) {
                let child = Command::new("gpg")
                    .arg("--dearmor")
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::from(fs::File::create("/etc/apt/trusted.gpg.d/warpdotdev.gpg").unwrap()))
                    .spawn();
                if let Ok(mut c) = child {
                    if let Some(mut stdin) = c.stdin.take() {
                        let _ = stdin.write_all(&data);
                    }
                    let _ = c.wait();
                }
            }
            let _ = fs::remove_file(&tmp);
            let _ = Command::new("apt-get").args(["update", "-qq"]).status();
            log("done");
            println!("warp-key-refresh: OK");
        }
        "apt-maintenance" => {
            log("start");
            let _ = Command::new("apt-get").args(["update", "-qq"]).status();
            let mut cmd = Command::new("apt-get");
            cmd.args(["-y", "-o", "Dpkg::Options::=--force-confdef", "upgrade"]);
            cmd.env("DEBIAN_FRONTEND", "noninteractive");
            let _ = cmd.status();
            let _ = Command::new("apt-get").args(["-y", "autoremove", "--purge"]).status();
            log("done");
        }
        "boot-update-rerun" => {
            log("start");
            let _ = Command::new("systemctl").args(["reset-failed", "system-all-update-boot.service"]).status();
            let _ = Command::new("systemctl").args(["start", "system-all-update-boot.service"]).status();
            let out = Command::new("systemctl").args(["show", "system-all-update-boot.service", "-p", "Result,ExecMainStatus", "--value"]).output();
            if let Ok(o) = out {
                let s = String::from_utf8_lossy(&o.stdout);
                let joined: Vec<&str> = s.lines().collect();
                println!("{}", joined.join(" "));
            }
            log("done");
        }
        "ha-restart" => {
            log("start");
            let _ = Command::new("docker").args(["restart", "homeassistant"]).status();
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = Command::new("systemctl").args(["is-active", "docker"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
            let out = Command::new("docker").args(["inspect", "-f", "{{.State.Status}}", "homeassistant"]).output();
            if let Ok(o) = out {
                print!("{}", String::from_utf8_lossy(&o.stdout));
            }
            log("done");
        }
        _ => {
            eprintln!("usage: dsh-root-ops {{journal-vacuum|smart-check|warp-key-refresh|apt-maintenance|boot-update-rerun|ha-restart}}");
            std::process::exit(2);
        }
    }
}

fn run_date(fmt: &[&str]) -> String {
    Command::new("date").args(fmt).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}