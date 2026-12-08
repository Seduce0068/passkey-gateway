#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Local mocks and fresh disposable DB only. Never reuses or stops an existing project.
// --keep is intentionally unsupported; tests always remove their own containers.

use std::env;
use std::path::PathBuf;
use std::process::{Command, exit};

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

fn main() {
    let helper = script_dir().join("verify_staging.py");
    match Command::new("python3")
        .arg(&helper)
        .args(env::args().skip(1))
        .status()
    {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("verify-staging: {error}");
            exit(127);
        }
    }
}
