#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Fixed apt autoremove behind sudo: the sudoers rule stays a literal command line.

use std::process::{Command, exit};

fn main() {
    match Command::new("/usr/bin/apt")
        .args(["-o", "DPkg::Lock::Timeout=600", "autoremove", "-y"])
        .status()
    {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("dsh-apt-autoremove: {error}");
            exit(127);
        }
    }
}
