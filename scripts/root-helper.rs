#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// root-helper: ゲート運用に必要な固定操作だけを提供する。
// sudoers では本スクリプト1本のみ許可する想定（引数は検証する）。

use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use std::time::{SystemTime, UNIX_EPOCH};

const UUID: &str = "4011f2a9-a538-4b6e-ac04-7a0fa58a6559"; // sdb1 ext4 (TS-BACKUP)
const MNT: &str = "/mnt/timeshift";
const BKROOT: &str = "dsh-passkey-backup";
const KEEP: usize = 14;

struct Helper {
    dev: String,
    staging: String,
    user: String,
    mounted_by_us: bool,
}

impl Helper {
    fn new() -> Self {
        let home = env::var("HOME").unwrap_or_default();
        let user = env::var("USER").unwrap_or_default();
        Helper {
            dev: format!("/dev/disk/by-uuid/{UUID}"),
            staging: format!(
                "{home}/document/deepseek-harness/default-workspace/passkey-gateway/backup"
            ),
            user,
            mounted_by_us: false,
        }
    }

    fn die(&self, message: &str) -> ! {
        eprintln!("dsh-root-helper: {message}");
        exit(1)
    }

    fn must(&self, command: &mut Command) {
        if let Err(code) = run(command) {
            exit(code);
        }
    }

    // The backup script stages here. sudo-rs rejects wildcards in command
    // arguments, so the helper resolves the staging directory itself instead of
    // taking it as an argument; that keeps every sudoers rule a literal command line.
    fn stage_dir(&self) -> PathBuf {
        let Some(newest) = newest_entry(Path::new(&self.staging), ".stage.") else {
            self.die(&format!("no staging directory under {}", self.staging));
        };
        if !newest.is_dir() {
            self.die("staging directory is not a directory");
        }
        let expected_uid = env::var("SUDO_UID")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        let actual_uid = fs::metadata(&newest).map(|metadata| metadata.uid()).ok();
        if actual_uid != Some(expected_uid) {
            self.die("staging dir must be owned by the caller");
        }
        newest
    }

    fn ensure_mounted_rw(&mut self) {
        if !Path::new(&self.dev).exists() {
            self.die("device not present");
        }
        if let Err(error) = fs::create_dir_all(MNT) {
            self.die(&format!("mkdir: {error}"));
        }
        if !is_mountpoint(MNT) {
            self.must(Command::new("mount").arg(&self.dev).arg(MNT));
            self.mounted_by_us = true;
        }
    }

    fn ensure_mounted_ro(&mut self) {
        if !Path::new(&self.dev).exists() {
            self.die("device not present");
        }
        if let Err(error) = fs::create_dir_all(MNT) {
            self.die(&format!("mkdir: {error}"));
        }
        if !is_mountpoint(MNT) {
            self.must(
                Command::new("mount")
                    .args(["-o", "ro,nosuid,nodev,noexec"])
                    .arg(&self.dev)
                    .arg(MNT),
            );
            self.mounted_by_us = true;
        }
    }

    fn umount_if_mounted(&mut self) {
        if self.mounted_by_us && is_mountpoint(MNT) {
            let _ = Command::new("umount").arg(MNT).status();
        }
    }

    fn block_tailnet(&self) {
        for port in ["49374", "49375"] {
            for tool in ["iptables", "ip6tables"] {
                let present = Command::new(tool)
                    .args([
                        "-C", "INPUT", "-i", "tailscale0", "-p", "tcp", "--dport", port, "-j",
                        "DROP",
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|status| status.success())
                    .unwrap_or(false);
                if !present {
                    self.must(Command::new(tool).args([
                        "-I", "INPUT", "1", "-i", "tailscale0", "-p", "tcp", "--dport", port,
                        "-j", "DROP",
                    ]));
                }
            }
        }
    }

    fn publish_backup(&mut self) {
        let source = self.stage_dir();
        let name = match fs::read_to_string(source.join(".backup-name")) {
            Ok(text) => text.trim_end_matches('\n').to_string(),
            Err(_) => self.die("staging dir has no .backup-name"),
        };
        if !valid_name(&name) {
            self.die("invalid name");
        }
        self.ensure_mounted_rw();
        let destination = Path::new(MNT).join(BKROOT).join(&name);
        let outcome = publish(&source, &destination);
        self.umount_if_mounted();
        if let Err(code) = outcome {
            exit(code);
        }
        // 世代管理（auto-* のみ）
        prune_generations(&Path::new(MNT).join(BKROOT), KEEP);
    }

    fn collect_sudoers(&self) {
        let destination = self.stage_dir();
        let sudoers = destination.join("sudoers.d");
        if let Err(error) = fs::create_dir_all(&sudoers) {
            self.die(&format!("mkdir: {error}"));
        }
        self.must(
            Command::new("chown")
                .arg(format!("{}:{}", self.user, self.user))
                .arg(&sudoers),
        );
        let names = [
            "50-dsh-root-helper".to_string(),
            "51-system-update".to_string(),
            format!("99-{}-nopasswd", self.user),
            format!("99-{}-nopasswd.disabled", self.user),
        ];
        for name in names {
            let source = format!("/etc/sudoers.d/{name}");
            if !Path::new(&source).is_file() {
                continue;
            }
            self.must(
                Command::new("install")
                    .args(["-o", &self.user, "-g", &self.user, "-m", "0600", &source])
                    .arg(sudoers.join(&name)),
            );
        }
    }

    fn verify_backup(&mut self) -> i32 {
        let Some(dir) = newest_entry(&Path::new(MNT).join(BKROOT), "auto-") else {
            self.die("no backup generation to verify");
        };
        let name = dir
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        if !valid_name(&name) {
            self.die("invalid backup name");
        }
        self.ensure_mounted_ro();
        let code = status_code(
            Command::new("sha256sum")
                .args(["-c", "SHA256SUMS"])
                .current_dir(Path::new(MNT).join(&name)),
        );
        self.umount_if_mounted();
        code
    }

    fn sudoers_audit(&self) {
        let mut files = vec![PathBuf::from("/etc/sudoers")];
        if let Ok(entries) = fs::read_dir("/etc/sudoers.d") {
            let mut extra: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
            extra.sort();
            files.extend(extra);
        }
        for file in files {
            if !file.is_file() {
                continue;
            }
            println!("{} mode={}", file.display(), stat_mode(&file));
            let text = fs::read_to_string(&file).unwrap_or_default();
            for line in text.lines() {
                if line.contains("NOPASSWD") {
                    println!("  {line}");
                }
            }
        }
    }

    fn pocketid_sudo_audit(&self) {
        let conf = "/etc/pocketid-sudo.conf";
        let text = match fs::read_to_string(conf) {
            Ok(text) => text,
            Err(_) => {
                println!("missing {conf}");
                return;
            }
        };
        for line in text.lines() {
            if key_equals(line, "issuer") || key_equals(line, "timeout") {
                println!("{line}");
            }
        }
        println!(
            "client_id={}",
            if has_value(&text, "client_id") {
                "set"
            } else {
                "missing"
            }
        );
        println!(
            "allowed_email={}",
            if has_value(&text, "allowed_email") {
                "set"
            } else {
                "missing"
            }
        );
    }
}

fn main() {
    let mut helper = Helper::new();
    let command = env::args().nth(1).unwrap_or_default();
    let code = match command.as_str() {
        "mount-disk" => {
            helper.ensure_mounted_rw();
            0
        }
        "umount-disk" => {
            helper.umount_if_mounted();
            0
        }
        "block-tailnet" => {
            helper.block_tailnet();
            0
        }
        "publish-backup" => {
            helper.publish_backup();
            0
        }
        "collect-sudoers" => {
            helper.collect_sudoers();
            0
        }
        "restart-stack" => status_code(
            Command::new("systemctl").args(["restart", "dsh-passkey-stack.service"]),
        ),
        "check-block" => status_code(
            Command::new("iptables")
                .args([
                    "-C", "INPUT", "-i", "tailscale0", "-p", "tcp", "--dport", "49374", "-j",
                    "DROP",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        ),
        "ufw-status" => status_code(Command::new("ufw").args(["status", "numbered"])),
        "verify-backup" => helper.verify_backup(),
        "sudoers-audit" => {
            helper.sudoers_audit();
            0
        }
        "pocketid-sudo-audit" => {
            helper.pocketid_sudo_audit();
            0
        }
        _ => helper.die(&format!(
            "usage: {} <mount-disk|umount-disk|block-tailnet|check-block|ufw-status|restart-stack|collect-sudoers|publish-backup|verify-backup|sudoers-audit|pocketid-sudo-audit> (no arguments)",
            env::args().next().unwrap_or_default()
        )),
    };
    exit(code);
}

fn run(command: &mut Command) -> Result<(), i32> {
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("dsh-root-helper: {error}");
            Err(127)
        }
    }
}

fn status_code(command: &mut Command) -> i32 {
    match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!("dsh-root-helper: {error}");
            127
        }
    }
}

fn is_mountpoint(path: &str) -> bool {
    Command::new("mountpoint")
        .arg("-q")
        .arg(path)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn stat_mode(path: &Path) -> String {
    fs::metadata(path)
        .map(|metadata| format!("{:o}", metadata.mode() & 0o7777))
        .unwrap_or_default()
}

fn key_equals(line: &str, key: &str) -> bool {
    let trimmed = line.trim_start();
    match trimmed.strip_prefix(key) {
        Some(rest) => rest.trim_start().starts_with('='),
        None => false,
    }
}

fn has_value(text: &str, key: &str) -> bool {
    for line in text.lines() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix(key) else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        if !rest.trim_start().is_empty() {
            return true;
        }
    }
    false
}

fn newest_entry(dir: &Path, prefix: &str) -> Option<PathBuf> {
    let mut entries: Vec<(PathBuf, SystemTime)> = Vec::new();
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(prefix) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(UNIX_EPOCH);
        entries.push((entry.path(), modified));
    }
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    entries.first().map(|(path, _)| path.clone())
}

fn publish(source: &Path, destination: &Path) -> Result<(), i32> {
    fs::create_dir_all(destination).map_err(|error| {
        eprintln!("dsh-root-helper: mkdir: {error}");
        1
    })?;
    run(
        Command::new("cp")
            .arg("-a")
            .arg(format!("{}/.", source.display()))
            .arg(format!("{}/", destination.display())),
    )?;
    run(&mut Command::new("sync"))?;
    match Command::new("sha256sum")
        .args(["-c", "SHA256SUMS"])
        .current_dir(destination)
        .stdout(Stdio::null())
        .status()
    {
        Ok(status) if status.success() => Ok(()),
        _ => {
            eprintln!("dsh-root-helper: hash mismatch");
            Err(1)
        }
    }
}

fn prune_generations(dir: &Path, keep: usize) {
    let mut entries: Vec<(PathBuf, SystemTime)> = Vec::new();
    if let Ok(read_dir) = fs::read_dir(dir) {
        for entry in read_dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("auto-") {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(UNIX_EPOCH);
            entries.push((entry.path(), modified));
        }
    }
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    for (path, _) in entries.into_iter().skip(keep) {
        let _ = fs::remove_dir_all(&path).or_else(|_| fs::remove_file(&path));
    }
}
