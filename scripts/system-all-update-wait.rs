#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// 起動直後のapt/dpkgロック競合を避けてから system-all-update を実行する。
// systemd の system-all-update-boot.service の ExecStart をこれに差し替える。

use std::env;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let update = format!("{home}/.local/bin/system-all-update");

    for _ in 0..120 {
        let lock_busy = Command::new("fuser")
            .args(["/var/lib/apt/lists/lock", "/var/lib/dpkg/lock-frontend"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if !lock_busy {
            // 元は exec で置き換える。std では exec できないため子として起動し終了コードを引き継ぐ。
            match Command::new(&update).args(env::args().skip(1)).status() {
                Ok(status) => std::process::exit(status.code().unwrap_or(1)),
                Err(error) => {
                    eprintln!("system-all-update-wait: {error}");
                    std::process::exit(127);
                }
            }
        }
        sleep(Duration::from_secs(5));
    }
    eprintln!("apt/dpkg lock not released; skipping boot update");
}
