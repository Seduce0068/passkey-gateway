#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Fixed snap refresh behind sudo; an optional snap name is validated here.

use std::process::{Command, exit};

fn valid_snap(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn snap_refresh(name: Option<&str>) -> ! {
    let mut command = Command::new("/usr/bin/snap");
    command.arg("refresh");
    if let Some(value) = name {
        command.arg(value);
    }
    match command.status() {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("dsh-snap-refresh: {error}");
            exit(127);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => snap_refresh(None),
        [name] => {
            if !valid_snap(name) {
                eprintln!("dsh-snap-refresh: invalid snap name");
                exit(2);
            }
            snap_refresh(Some(name))
        }
        _ => {
            eprintln!("dsh-snap-refresh: too many arguments");
            exit(2);
        }
    }
}
