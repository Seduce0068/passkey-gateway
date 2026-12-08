#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// バックアップからの復元ドリル（非破壊）。
// 最新世代の config.tar.gz を一時ディレクトリへ展開し、復旧に必要なファイルが
// 揃っているかを検査する。稼働中のサービスには一切触れない。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use std::time::{SystemTime, UNIX_EPOCH};

const BACKUP_ROOT: &str = "/mnt/timeshift/dsh-passkey-backup";

struct TempDir(PathBuf);

impl TempDir {
    fn create() -> std::io::Result<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = env::temp_dir().join(format!("restore-drill-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(TempDir(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn main() {
    exit(run());
}

fn run() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    let backup = args
        .first()
        .filter(|value| !value.is_empty())
        .cloned()
        .unwrap_or_else(|| newest_backup().unwrap_or_default());
    if backup.is_empty() || !Path::new(&backup).is_dir() {
        eprintln!("FAIL: backup not found");
        return 1;
    }

    let tmp = match TempDir::create() {
        Ok(tmp) => tmp,
        Err(error) => {
            eprintln!("FAIL: {error}");
            return 1;
        }
    };
    let mut fail = false;

    println!("== 復元ドリル: {}", basename(&backup));
    let archive = Path::new(&backup).join("config.tar.gz");
    let extracted = Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&tmp.0)
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !extracted {
        println!("  NG   config.tar.gz を展開できません");
        return 1;
    }

    let user = env::var("USER").unwrap_or_default();
    let mut base = tmp.0.join("home").join(&user);
    if !base.is_dir() {
        base = tmp.0.clone();
    }
    let gate = base.join("document/deepseek-harness/default-workspace/passkey-gateway");

    println!("-- ゲート定義");
    chk(&mut fail, &gate.join("trial/compose.trial.yaml"), "trial compose");
    chk(&mut fail, &gate.join("trial/caddy/Caddyfile.gate"), "ゲート Caddyfile");
    chk(&mut fail, &gate.join("login-entry/Caddyfile.login"), "入口 Caddyfile");
    chk(&mut fail, &gate.join("register/compose.register.yaml"), "register compose");

    println!("-- 公開経路（cloudflared/ は tar の外に同梱）");
    let cloudflared = Path::new(&backup).join("cloudflared");
    chk(&mut fail, &cloudflared.join("cloudflared.service"), "cloudflared unit");
    chk(&mut fail, &cloudflared.join("cloudflared-config-watch.path"), "config watch unit");
    chk(&mut fail, &cloudflared.join("config.yml"), "Tunnel 設定（token）");
    chk(&mut fail, &cloudflared.join("ingress.json"), "ingress 表");
    chk(&mut fail, &cloudflared.join("site.env"), "site.env");

    println!("-- 認証データ（別経路）");
    chk(&mut fail, &Path::new(&backup).join("pocket-id.db"), "Pocket ID DB");
    if gate.join("register/pocket-id.env").is_file() {
        println!("  --   ENCRYPTION_KEY はアーカイブに含まれる（扱い注意）");
    } else {
        println!("  --   ENCRYPTION_KEY は非同梱（別媒体から取得が必要）");
    }

    println!("-- 秘匿ファイルの混入確認");
    if contains_env_file(&tmp.0) {
        println!("  NG   env ファイルが展開物に含まれる");
        fail = true;
    } else {
        println!("  OK   env ファイルは含まれない");
    }

    if !fail {
        println!("== DRILL: PASS ==");
        0
    } else {
        println!("== DRILL: FAIL ==");
        1
    }
}

fn chk(fail: &mut bool, path: &Path, label: &str) {
    if path.exists() {
        println!("  OK   {label}");
    } else {
        println!("  NG   {label}（{}）", path.display());
        *fail = true;
    }
}

fn basename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn newest_backup() -> Option<String> {
    let mut entries: Vec<(PathBuf, SystemTime)> = Vec::new();
    for entry in fs::read_dir(BACKUP_ROOT).ok()?.flatten() {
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
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    entries
        .first()
        .map(|(path, _)| path.to_string_lossy().to_string())
}

fn contains_env_file(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if contains_env_file(&path) {
                return true;
            }
        } else if path
            .file_name()
            .map(|name| name.to_string_lossy().ends_with(".env"))
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}
