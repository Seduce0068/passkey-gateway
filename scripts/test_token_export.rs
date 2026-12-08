#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

//! dsh-token-export.sh の不変条件テスト（実サービス不要・fake PATH 使用）。
//! Rust port of scripts/test_token_export.py.

use std::env;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn project_root() -> PathBuf {
    let script = env::args().next().unwrap_or_default();
    let path = PathBuf::from(script);
    let absolute = if path.is_absolute() {
        path
    } else {
        env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join(path)
    };
    absolute
        .canonicalize()
        .unwrap_or(absolute)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = env::temp_dir().join(format!(
            "test-token-export-{}-{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&path).expect("create temporary directory");
        TempDir(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_export(fake_bin: &Path, token_file: &Path, journal_line: &str) -> Output {
    let script = project_root().join("scripts").join("dsh-token-export.sh");
    let mut path = fake_bin.display().to_string();
    if let Ok(existing) = env::var("PATH") {
        path.push(':');
        path.push_str(&existing);
    }
    fs::write(
        fake_bin.join("systemctl"),
        "#!/bin/sh\nprintf 'Wed 2026-12-02 20:00:00 JST\\n'\n",
    )
    .expect("write fake systemctl");
    fs::write(
        fake_bin.join("journalctl"),
        format!("#!/bin/sh\ncat <<'EOF'\n{journal_line}\nEOF\n"),
    )
    .expect("write fake journalctl");
    for name in ["systemctl", "journalctl"] {
        let path = fake_bin.join(name);
        let mut perms = fs::metadata(&path).expect("stat fake tool").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).expect("chmod fake tool");
    }
    Command::new("bash")
        .arg(&script)
        .env("PATH", path)
        .env("DSH_TOKEN_UNIT", "fake-unit")
        .env("DSH_TOKEN_FILE", token_file)
        .output()
        .expect("run dsh-token-export.sh")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("read token file")
}

fn check(condition: bool, message: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("stat").permissions().mode() & 0o7777
}

fn inode(path: &Path) -> u64 {
    fs::metadata(path).expect("stat").ino()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn test_valid_token_updates_content_keeps_inode_and_mode() -> Result<(), String> {
    let tmp = TempDir::new();
    let bin = tmp.path().join("bin");
    fs::create_dir(&bin).map_err(|e| e.to_string())?;
    let token_file = tmp.path().join("token.txt");
    fs::write(&token_file, "OLDTOKEN\n").map_err(|e| e.to_string())?;
    let mut perms = fs::metadata(&token_file)
        .map_err(|e| e.to_string())?
        .permissions();
    perms.set_mode(0o600);
    fs::set_permissions(&token_file, perms).map_err(|e| e.to_string())?;
    let before_inode = inode(&token_file);
    let result = run_export(
        &bin,
        &token_file,
        "dsh web: http://127.0.0.1:3081/?token=NewToken_123-abc",
    );
    check(result.status.code() == Some(0), stderr(&result))?;
    check(
        read(&token_file).trim() == "NewToken_123-abc",
        format!("unexpected token content: {:?}", read(&token_file)),
    )?;
    check(
        inode(&token_file) == before_inode,
        "inode が変わってはならない（bind mount）",
    )?;
    check(mode(&token_file) == 0o600, "mode must stay 0600")?;
    Ok(())
}

fn test_short_token_keeps_previous() -> Result<(), String> {
    let tmp = TempDir::new();
    let bin = tmp.path().join("bin");
    fs::create_dir(&bin).map_err(|e| e.to_string())?;
    let token_file = tmp.path().join("token.txt");
    fs::write(&token_file, "OLDTOKEN\n").map_err(|e| e.to_string())?;
    let before_inode = inode(&token_file);
    let result = run_export(&bin, &token_file, "dsh web: http://127.0.0.1:3081/?token=short");
    check(result.status.code() == Some(0), stderr(&result))?;
    check(
        read(&token_file).trim() == "OLDTOKEN",
        "short token must not replace the previous value",
    )?;
    check(inode(&token_file) == before_inode, "inode must not change")?;
    Ok(())
}

fn test_no_launch_line_keeps_previous() -> Result<(), String> {
    let tmp = TempDir::new();
    let bin = tmp.path().join("bin");
    fs::create_dir(&bin).map_err(|e| e.to_string())?;
    let token_file = tmp.path().join("token.txt");
    fs::write(&token_file, "OLDTOKEN\n").map_err(|e| e.to_string())?;
    let result = run_export(&bin, &token_file, "some unrelated log line");
    check(result.status.code() == Some(0), stderr(&result))?;
    check(
        read(&token_file).trim() == "OLDTOKEN",
        "missing launch line must not replace the previous value",
    )?;
    Ok(())
}

fn main() {
    let tests: [(&str, fn() -> Result<(), String>); 3] = [
        (
            "test_valid_token_updates_content_keeps_inode_and_mode",
            test_valid_token_updates_content_keeps_inode_and_mode,
        ),
        ("test_short_token_keeps_previous", test_short_token_keeps_previous),
        ("test_no_launch_line_keeps_previous", test_no_launch_line_keeps_previous),
    ];
    let start = Instant::now();
    let mut failures = 0usize;
    for (name, test) in tests {
        print!("{name} ... ");
        match test() {
            Ok(()) => println!("ok"),
            Err(message) => {
                failures += 1;
                println!("FAIL\n\n{message}");
            }
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!("\n----------------------------------------------------------------------");
    println!("Ran {} tests in {elapsed:.3}s", tests.len());
    if failures == 0 {
        println!("\nOK");
    } else {
        println!("\nFAILED (failures={failures})");
        std::process::exit(1);
    }
}
