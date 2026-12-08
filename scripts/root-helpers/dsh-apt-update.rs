#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Fixed apt update behind sudo. sudo-rs cannot pin `apt -o ...` in sudoers, so the
// argument that matters (the whole command line) lives here instead.

use std::process::{Command, exit};

fn main() {
    match Command::new("/usr/bin/apt")
        .args(["-o", "DPkg::Lock::Timeout=600", "update"])
        .status()
    {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("dsh-apt-update: {error}");
            exit(127);
        }
    }
}
