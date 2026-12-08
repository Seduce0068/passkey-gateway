#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Fixed apt upgrade behind sudo; an optional package name is validated here.

use std::process::{Command, exit};

fn valid_package(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))
}

fn apt_upgrade(package: Option<&str>) -> ! {
    let mut command = Command::new("/usr/bin/apt");
    command.args(["-o", "DPkg::Lock::Timeout=600", "upgrade", "-y"]);
    if let Some(name) = package {
        command.arg(name);
    }
    match command.status() {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("dsh-apt-upgrade: {error}");
            exit(127);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => apt_upgrade(None),
        [name] => {
            if !valid_package(name) {
                eprintln!("dsh-apt-upgrade: invalid package name");
                exit(2);
            }
            apt_upgrade(Some(name))
        }
        _ => {
            eprintln!("dsh-apt-upgrade: too many arguments");
            exit(2);
        }
    }
}
