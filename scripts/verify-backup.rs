#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// 最新オフサイトバックアップの整合性検証（読み取り専用・root不要）
// 元: verify-backup.sh
// - SHA256SUMS 全ファイル検証
// - tarアーカイブの破損チェック
// - Pocket ID DB の integrity_check と主要テーブル件数

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

struct Check {
    log: PathBuf,
    fail: i32,
}

impl Check {
    fn log_line(&mut self, message: &str) {
        let line = format!("{} {}", now_iso(), message);
        println!("{}", line);
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&self.log) {
            let _ = writeln!(f, "{}", line);
        }
    }

    fn append_log(&mut self, text: &str) {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&self.log) {
            let _ = write!(f, "{}", text);
        }
    }
}

fn now_iso() -> String {
    Command::new("date")
        .arg("-Is")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

fn newest_backup() -> Option<PathBuf> {
    let base = Path::new("/mnt/timeshift/dsh-passkey-backup");
    let entries = fs::read_dir(base).ok()?;
    let mut candidates: Vec<(SystemTime, String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("auto-") {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        candidates.push((mtime, name, entry.path()));
    }
    // ls -1dt: mtime 降順
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    candidates.into_iter().next().map(|(_, _, p)| p)
}

fn run_listing(cmd: &mut Command) -> Option<String> {
    let out = cmd.output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        None
    }
}

/// (^|/)(\.env|.*\.env)|dsh\.env|deepai\.key|\.pem$|\.p12$|browser-session|credentials|id_rsa|pocket-id\.db[-.]
fn secret_pattern(line: &str) -> bool {
    let line = line.to_lowercase();
    line.contains(".env")
        || line.contains("deepai.key")
        || line.ends_with(".pem")
        || line.ends_with(".p12")
        || line.contains("browser-session")
        || line.contains("credentials")
        || line.contains("id_rsa")
        || line.contains("pocket-id.db-")
        || line.contains("pocket-id.db.")
}

/// \.agents/skills/[^/]+/SKILL\.md$
fn is_skill_path(line: &str) -> bool {
    let Some(idx) = line.find(".agents/skills/") else {
        return false;
    };
    let rest = &line[idx + ".agents/skills/".len()..];
    let Some((component, tail)) = rest.split_once('/') else {
        return false;
    };
    !component.is_empty() && tail == "SKILL.md"
}

fn main() {
    let root = home().join("document/deepseek-harness/default-workspace/passkey-gateway");
    let log = root.join("docs/backup-verify.log");
    let arg = env::args().nth(1).unwrap_or_default();
    let bk: PathBuf = if !arg.is_empty() {
        PathBuf::from(arg)
    } else {
        match newest_backup() {
            Some(p) => p,
            None => PathBuf::new(),
        }
    };

    let mut check = Check { log, fail: 0 };

    if bk.as_os_str().is_empty() || !bk.is_dir() {
        check.log_line("FAIL: backup not found");
        std::process::exit(1);
    }
    let name = bk
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    check.log_line(&format!("== START {}", name));

    if bk.join("SHA256SUMS").is_file() {
        let tmp = env::temp_dir().join(format!("sha_verify.{}", std::process::id()));
        let tmp_file = fs::File::create(&tmp).ok();
        let status = match tmp_file {
            Some(file) => {
                let err_file = file.try_clone().ok();
                let mut cmd = Command::new("sha256sum");
                cmd.arg("-c").arg("SHA256SUMS").current_dir(&bk).stdout(Stdio::from(file));
                if let Some(err_file) = err_file {
                    cmd.stderr(Stdio::from(err_file));
                }
                cmd.status().map(|s| s.success()).unwrap_or(false)
            }
            None => false,
        };
        if status {
            check.log_line("OK: sha256sums");
        } else {
            check.log_line("FAIL: sha256sums");
            if let Ok(text) = fs::read_to_string(&tmp) {
                check.append_log(&text);
            }
            check.fail = 1;
        }
        let _ = fs::remove_file(&tmp);

        // 秘密ファイルが混入していないか（防御的チェック）
        for archive in ["repos.tar.gz", "config.tar.gz"] {
            let path = bk.join(archive);
            if path.is_file() {
                if let Some(listing) = run_listing(Command::new("tar").args(["-tzf"]).arg(&path)) {
                    if listing.lines().any(secret_pattern) {
                        check.log_line(&format!("FAIL: secret pattern found in {}", archive));
                        check.fail = 1;
                    }
                }
            }
        }
    } else {
        check.log_line("FAIL: SHA256SUMS missing");
        check.fail = 1;
    }

    // config.tar.gz 内の主要構成物の検証
    let config_path = bk.join("config.tar.gz");
    if config_path.is_file() {
        if let Some(listing) = run_listing(Command::new("tar").args(["-tzf"]).arg(&config_path)) {
            let total = listing.matches('\n').count();
            let mut need = 0;
            let patterns: [(&str, &str); 6] = [
                ("start-gate-stack\\.sh$", "start-gate-stack.sh"),
                ("dsh-passkey-stack\\.service$", "dsh-passkey-stack.service"),
                ("dsh-web\\.service$", "dsh-web.service"),
                ("root-helper\\.sh$", "root-helper.sh"),
                ("health-report\\.sh$", "health-report.sh"),
                ("Caddyfile$", "Caddyfile"),
            ];
            for (raw, suffix) in patterns {
                if !listing.lines().any(|line| line.ends_with(suffix)) {
                    check.log_line(&format!("FAIL: config missing {}", raw));
                    need = 1;
                }
            }
            if total >= 400 && need == 0 {
                check.log_line(&format!("OK: config content (files={})", total));
            } else {
                if total < 400 {
                    check.log_line(&format!("FAIL: config content (files={} < 400)", total));
                }
                check.fail = 1;
            }
        } else {
            check.log_line("FAIL: config.tar.gz listing");
            check.fail = 1;
        }
    }

    for archive in ["config.tar.gz", "repos.tar.gz"] {
        let path = bk.join(archive);
        if path.is_file() {
            if run_listing(Command::new("tar").args(["-tzf"]).arg(&path)).is_some() {
                check.log_line(&format!("OK: {}", archive));
            } else {
                check.log_line(&format!("FAIL: {}", archive));
                check.fail = 1;
            }
        }
    }

    // repos.tar.gz 内の指示ファイル（AGENTS/Skills）と秘密除外の検証
    let repos_path = bk.join("repos.tar.gz");
    if repos_path.is_file() {
        if let Some(listing) = run_listing(Command::new("tar").args(["-tzf"]).arg(&repos_path)) {
            let agents = listing.lines().filter(|l| l.ends_with(".config/opencode/AGENTS.md")).count();
            // スキルの正本は ~/.agents/skills （2026-11-23 修正）。旧 .config/opencode/skills は存在しない。
            let skills = listing.lines().filter(|l| is_skill_path(l)).count();
            let leak = listing.lines().filter(|l| l.contains(".config/opencode/opencode.jsonc")).count();
            if agents >= 1 && skills >= 1 && leak == 0 {
                check.log_line(&format!("OK: repos content (AGENTS={} SKILL={} leak={})", agents, skills, leak));
            } else {
                check.log_line(&format!("FAIL: repos content (AGENTS={} SKILL={} leak={})", agents, skills, leak));
                check.fail = 1;
            }
        } else {
            check.log_line("FAIL: repos.tar.gz listing");
            check.fail = 1;
        }
    }

    let db = bk.join("pocket-id.db");
    if db.is_file() {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let tmp = env::temp_dir().join(format!("verify-backup-{}-{}", std::process::id(), nanos));
        let _ = fs::create_dir_all(&tmp);
        let copied = tmp.join("pocket-id.db");
        let _ = fs::copy(&db, &copied);
        let script = "import sqlite3, sys\n\
con = sqlite3.connect(f'file:{sys.argv[1]}?mode=ro', uri=True)\n\
ok = con.execute('pragma integrity_check').fetchone()[0]\n\
users = con.execute('select count(*) from users').fetchone()[0]\n\
clients = con.execute('select count(*) from oidc_clients').fetchone()[0]\n\
creds = con.execute('select count(*) from webauthn_credentials').fetchone()[0]\n\
print(f'OK: pocket-id.db integrity={ok} users={users} oidc_clients={clients} credentials={creds}')\n\
if ok != 'ok' or users < 1:\n\
    sys.exit(1)\n";
        let log_file = fs::OpenOptions::new().create(true).append(true).open(&check.log).ok();
        let ok = match log_file {
            Some(file) => {
                let err_file = file.try_clone().ok();
                let mut cmd = Command::new("python3");
                cmd.arg("-").arg(&copied).stdin(Stdio::piped()).stdout(Stdio::from(file));
                if let Some(err_file) = err_file {
                    cmd.stderr(Stdio::from(err_file));
                }
                match cmd.spawn() {
                    Ok(mut child) => {
                        if let Some(mut stdin) = child.stdin.take() {
                            let _ = stdin.write_all(script.as_bytes());
                        }
                        child.wait().map(|s| s.success()).unwrap_or(false)
                    }
                    Err(_) => false,
                }
            }
            None => false,
        };
        if ok {
            check.log_line("OK: pocket-id.db");
        } else {
            check.log_line("FAIL: pocket-id.db");
            check.fail = 1;
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    // 暗号化した秘密（ENCRYPTION_KEY 等）が同梱されているか（復号はしない）
    let secrets = bk.join("secrets.tar.gz.gpg");
    if secrets.is_file() {
        // 秘密鍵が無いと gpg は非0で終わるため、パケット出力に encrypted が
        // 含まれるかで判定する（復号はしない）。
        let packets = Command::new("gpg")
            .env("LC_ALL", "C")
            .arg("--list-packets")
            .arg(&secrets)
            .stderr(Stdio::null())
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        if packets.contains("encrypted") {
            check.log_line("OK: encrypted secrets present");
        } else {
            check.log_line("FAIL: encrypted secrets invalid");
            check.fail = 1;
        }
    } else {
        check.log_line("WARN: secrets.tar.gz.gpg missing");
    }

    if check.fail == 0 {
        check.log_line(&format!("== PASS {}", name));
    } else {
        check.log_line(&format!("== FAIL {}", name));
    }
    std::process::exit(check.fail);
}
