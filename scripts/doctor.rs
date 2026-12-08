#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().collect();
    let script = args.first().cloned().unwrap_or_default();
    let script_dir = PathBuf::from(&script).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let root = script_dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));

    let mut rc = 0i32;

    let run = |name: &str, cmd: &mut Command, rc: &mut i32| {
        println!("\n===== {} =====", name);
        let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            *rc = 1;
        }
    };

    let mut c1 = Command::new("bash");
    c1.arg(root.join("scripts/verify-gate.sh"));
    run("1/4 ゲート回帰", &mut c1, &mut rc);

    let mut c2 = Command::new("bash");
    c2.arg(root.join("scripts/selftest.sh"));
    run("2/4 静的検証", &mut c2, &mut rc);

    let mut c3 = Command::new("bash");
    c3.arg(root.join("scripts/health-report.sh"));
    c3.env("DSH_NOTIFY_ENV", "/dev/null");
    run("3/4 監視レポート", &mut c3, &mut rc);

    println!("\n===== 4/4 まとめ =====");
    if rc == 0 {
        println!("doctor: すべて正常");
    } else {
        println!("doctor: 要確認あり（上記の NG / FAIL を参照）");
    }
    std::process::exit(rc);
}