#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let dir = PathBuf::from("/var/log/dsh-smart");
    let _ = fs::create_dir_all(&dir);
    let _ = Command::new("chown").args(["root:adm", &dir.display().to_string()]).status();
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o750));

    let ts = run_date(&["+%Y%m%d-%H%M%S"]).unwrap_or_else(|| "00000000-000000".to_string());
    let out = dir.join(format!("smart-{}.txt", ts));

    let mut content = String::new();
    content.push_str(&run_date(&["-Is"]).unwrap_or_default());
    content.push('\n');
    content.push_str("== /dev/sda ==\n");
    content.push_str(&run_smartctl("/dev/sda"));
    content.push('\n');
    content.push_str("== /dev/nvme0 ==\n");
    content.push_str(&run_smartctl("/dev/nvme0"));
    content.push('\n');

    let _ = fs::write(&out, content);
    let _ = Command::new("chown").args(["root:adm", &out.display().to_string()]).status();
    let _ = Command::new("chmod").args(["0640", &out.display().to_string()]).status();

    // keep 12 newest
    prune(&dir, "smart-", ".txt", 12);

    println!("saved: {}", out.display());
}

fn run_date(fmt: &[&str]) -> Option<String> {
    let out = Command::new("date").args(fmt).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn run_smartctl(dev: &str) -> String {
    let out = Command::new("smartctl").arg("-a").arg(dev).output();
    match out {
        Ok(o) => {
            let mut s = String::from_utf8_lossy(&o.stdout).to_string();
            if !o.stderr.is_empty() {
                s.push_str(&String::from_utf8_lossy(&o.stderr));
            }
            s
        }
        Err(_) => String::new(),
    }
}

fn prune(dir: &PathBuf, prefix: &str, suffix: &str, keep: usize) {
    let mut entries: Vec<(std::path::PathBuf, std::time::SystemTime)> = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(prefix) && name.ends_with(suffix) {
                let mt = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                entries.push((e.path(), mt));
            }
        }
    }
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    for (p, _) in entries.into_iter().skip(keep) {
        let _ = fs::remove_file(p);
    }
}