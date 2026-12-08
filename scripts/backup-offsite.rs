#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// オフディスク・バックアップ（外付け ext4 ディスクへ）。
// 元: backup-offsite.sh
// - ディスクが無い場合は安全にスキップ（exit 0）
// - 既存データには書き込まず、新しいディレクトリへ追加のみ
// - Pocket ID DB は無停止の整合スナップショット
// - 書き込み後にハッシュ検証、古い世代は最大5件まで保持
//
// 注: bash の TERM/INT/HUP トラップ（中断時のステージ退避）は safe な std だけでは
// 捕捉できないため、EXIT 時の後始末（失敗ステージの退避・掃除）のみを再現する。

use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const UUID: &str = "4011f2a9-a538-4b6e-ac04-7a0fa58a6559"; // sdb1 ext4 TS-BACKUP

const SNAPSHOT_PY: &str = r#"import sqlite3, sys
src = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
dst = sqlite3.connect(sys.argv[2])
with dst:
    src.backup(dst)
dst.close(); src.close()
"#;

const INTEGRITY_PY: &str = r#"import sqlite3, sys
con = sqlite3.connect(sys.argv[1])
ok = con.execute("pragma integrity_check").fetchone()[0]
con.close()
sys.exit(0 if ok == "ok" else 1)
"#;

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

/// /home/<user> → home/<user>（tar -C / 用の相対表記）
fn home_member(home: &Path) -> String {
    home.to_string_lossy().trim_end_matches('/').trim_start_matches('/').to_string()
}

fn date_fmt(fmt: &str) -> String {
    Command::new("date")
        .arg(fmt)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn now_iso() -> String {
    date_fmt("-Is")
}

fn exit_code(status: &std::process::ExitStatus) -> i32 {
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

fn head_with(text: &[u8], limit: usize) -> String {
    let slice = &text[..text.len().min(limit)];
    String::from_utf8_lossy(slice).replace('\n', " ")
}

fn mktemp_dir(base: &Path) -> Option<PathBuf> {
    let template = base.join(".stage.XXXXXX");
    let out = Command::new("mktemp").arg("-d").arg(&template).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text))
    }
}

fn cleanup(mnt: &Path) {
    let _ = Command::new("sudo")
        .args(["-n", "/usr/local/sbin/dsh-root-helper", "umount-disk"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = fs::remove_dir(mnt);
}

fn chmod_recursive(path: &Path, apply: &dyn Fn(u32) -> u32) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    let mut perms = meta.permissions();
    perms.set_mode(apply(perms.mode() & 0o7777));
    fs::set_permissions(path, perms)?;
    if meta.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            chmod_recursive(&entry.path(), apply)?;
        }
    }
    Ok(())
}

fn write_both(out: &mut fs::File, output: &Output) {
    let _ = out.write_all(&output.stdout);
    let _ = out.write_all(&output.stderr);
}

fn python_script(script: &str, args: &[&Path]) -> Result<(), i32> {
    let mut cmd = Command::new("python3");
    cmd.arg("-").args(args).stdin(Stdio::piped());
    match cmd.spawn() {
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(script.as_bytes());
            }
            match child.wait() {
                Ok(status) if status.success() => Ok(()),
                Ok(status) => Err(exit_code(&status)),
                Err(_) => Err(1),
            }
        }
        Err(_) => Err(1),
    }
}

struct Backup {
    root: PathBuf,
    log: PathBuf,
    mnt: PathBuf,
    stage: PathBuf,
    step: String,
}

impl Backup {
    fn log_line(&self, message: &str) {
        let line = format!("{} {}", now_iso(), message);
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&self.log) {
            let _ = writeln!(f, "{}", line);
        }
    }

    fn execute(&mut self) -> ! {
        match self.work() {
            Ok(()) => {
                let _ = fs::remove_dir_all(&self.stage);
                cleanup(&self.mnt);
                std::process::exit(0);
            }
            Err(rc) => {
                if self.stage.is_dir() {
                    let keep = self
                        .root
                        .join("backup")
                        .join(format!("failed-{}", date_fmt("+%Y%m%d-%H%M%S")));
                    if fs::rename(&self.stage, &keep).is_ok() {
                        self.log_line(&format!(
                            "FAIL: rc={} step={} stage kept at {}",
                            rc,
                            self.step,
                            keep.display()
                        ));
                        prune_failed(&self.root.join("backup"));
                    }
                } else {
                    let _ = fs::remove_dir_all(&self.stage);
                }
                cleanup(&self.mnt);
                std::process::exit(rc);
            }
        }
    }

    fn work(&mut self) -> Result<(), i32> {
        let home = home();
        let home_rel = home_member(&home);

        self.step = "init".to_string();
        if fs::set_permissions(&self.stage, fs::Permissions::from_mode(0o700)).is_err() {
            return Err(1);
        }
        let name = format!("auto-{}", date_fmt("+%Y%m%d-%H%M%S"));

        // 1. Pocket ID DB の整合スナップショット（無停止）
        let db_src = self.root.join("register/data/pocket-id.db");
        let db_dst = self.stage.join("pocket-id.db");
        python_script(SNAPSHOT_PY, &[&db_src, &db_dst])?;
        if python_script(INTEGRITY_PY, &[&db_dst]).is_err() {
            self.log_line("FAIL: db integrity");
            return Err(1);
        }

        self.step = "repos-tar".to_string();
        // 1c. 個人リポジトリ（未コミット作業を含む。ビルド生成物は除外）
        let repos_err = self.stage.join("repos.err");
        let err_file = fs::File::create(&repos_err).map_err(|_| 1)?;
        let err_file2 = err_file.try_clone().map_err(|_| 1)?;
        let mut tar = Command::new("tar");
        tar.arg("-C").arg("/").arg("-czf").arg(self.stage.join("repos.tar.gz"));
        tar.arg("--warning=no-file-changed");
        for pattern in [
            "*/node_modules", "*/target", "*/dist", "*/.cache", "*/.next", "*/__pycache__",
            "*/venv", "*/.venv", "*/.serena/cache",
        ] {
            tar.arg(format!("--exclude={}", pattern));
        }
        tar.arg(format!("--exclude={}/.config/opencode/opencode.jsonc*", home_rel));
        tar.arg(format!("--exclude={}/.config/opencode/dsh.env", home_rel));
        tar.arg(format!("--exclude={}/.config/opencode/deepai.key", home_rel));
        for pattern in ["*/browser-session", "*/browser-session/*", "*.env*", "*.key", "*.pem", "*.p12", "id_rsa*", "*credentials*"] {
            tar.arg(format!("--exclude={}", pattern));
        }
        for source in [
            ".config/opencode",
            "ドキュメント/作業用/-",
            "ドキュメント/作業用/Policy_discussion_casualconversation",
            "ドキュメント/作業用/rustscript/system_all_update",
            "ドキュメント/作業用/ZenzaWatch",
            "ドキュメント/作業用/userscript/userscript",
            "ドキュメント/作業用/UserScripts",
            "knowledge",
            ".agents/skills",
            ".openclaw/workspace",
            ".codex/memories",
        ] {
            tar.arg(format!("{}/{}", home_rel, source));
        }
        tar.stdout(Stdio::null()).stderr(Stdio::from(err_file2));
        let status = tar.status().map_err(|_| 1)?;
        if !status.success() {
            let text = fs::read(&repos_err).unwrap_or_default();
            self.log_line(&format!("FAIL: repos tar; {}", head_with(&text, 500)));
            return Err(1);
        }
        if fs::metadata(&repos_err).map(|m| m.len() > 0).unwrap_or(false) {
            let text = fs::read(&repos_err).unwrap_or_default();
            self.log_line(&format!("WARN: tar repos stderr: {}", head_with(&text, 300)));
        }
        let _ = err_file;
        if !Command::new("sudo")
            .args(["-n", "/usr/local/sbin/dsh-root-helper", "collect-sudoers"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Err(1);
        }

        self.step = "cloudflared".to_string();
        // 公開経路（Tunnel の資格情報・unit・ingress）を同梱
        let cf_dir = self.stage.join("cloudflared");
        fs::create_dir_all(&cf_dir).map_err(|_| 1)?;
        copy_into(&home.join(".cloudflared/config.yml"), &cf_dir);
        for unit in ["cloudflared.service", "cloudflared-reload.service", "cloudflared-config-watch.path"] {
            copy_into(&home.join(".config/systemd/user").join(unit), &cf_dir);
        }
        copy_into(&self.root.join("site.env"), &cf_dir);
        if let Ok(file) = fs::File::create(cf_dir.join("ingress.json")) {
            let _ = Command::new("curl")
                .args(["-q", "--noproxy", "*", "-s", "--max-time", "5", "http://127.0.0.1:20242/config"])
                .stdout(Stdio::from(file))
                .stderr(Stdio::null())
                .status();
        }
        let _ = chmod_recursive(&cf_dir, &|_| 0o700);

        self.step = "homeassistant".to_string();
        // 2a. Home Assistant 設定（.storage を含む）。ファイルは root 所有のため、
        // コンテナ内で tar を作り docker cp で取り出す（ユーザー権限で読める）。
        let running = Command::new("docker")
            .args(["inspect", "-f", "{{.State.Running}}", "homeassistant"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("true"))
            .unwrap_or(false);
        if running {
            let exec_ok = Command::new("docker")
                .args([
                    "exec",
                    "homeassistant",
                    "sh",
                    "-c",
                    "cd /config && tar -czf /tmp/ha-config.tgz --exclude=\"home-assistant.log*\" .",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let ha_dest = self.stage.join("homeassistant-config.tar.gz");
            let cp_ok = exec_ok
                && Command::new("docker")
                    .args(["cp", "homeassistant:/tmp/ha-config.tgz"])
                    .arg(&ha_dest)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
            if cp_ok {
                let _ = fs::set_permissions(&ha_dest, fs::Permissions::from_mode(0o600));
                let size = fs::metadata(&ha_dest).map(|m| m.len()).unwrap_or(0);
                self.log_line(&format!("INFO: homeassistant config archived ({} bytes)", size));
            } else {
                self.log_line("WARN: homeassistant archive failed");
            }
            let _ = Command::new("docker")
                .args(["exec", "homeassistant", "rm", "-f", "/tmp/ha-config.tgz"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        } else {
            self.log_line("WARN: homeassistant not running; skipped");
        }

        self.step = "secrets".to_string();
        // 2a. 復元に必要な秘密（ENCRYPTION_KEY 等）を公開鍵で暗号化して同梱する。
        // 秘密鍵はホストに無いため、このバックアップはオフラインの秘密鍵でのみ復号できる。
        let secrets_out = self.stage.join("secrets.tar.gz.gpg");
        let secrets_ok = Command::new(self.root.join("scripts/backup-secrets.sh"))
            .arg(&secrets_out)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if secrets_ok {
            let size = fs::metadata(&secrets_out).map(|m| m.len()).unwrap_or(0);
            self.log_line(&format!("INFO: encrypted secrets included ({} bytes)", size));
        } else {
            self.log_line("WARN: encrypted secrets failed (recipient missing or gpg error)");
        }

        self.step = "config-tar".to_string();
        // 2. 設定とDSHデータのアーカイブ
        let mut sudoers_args: Vec<String> = Vec::new();
        if self.stage.join("sudoers.d").is_dir() {
            sudoers_args = vec![
                "-C".to_string(),
                self.stage.display().to_string(),
                "sudoers.d".to_string(),
            ];
        } else {
            self.log_line(&format!(
                "WARN: {}/sudoers.d missing; skipping sudoers archive",
                self.stage.display()
            ));
        }
        let config_err = self.stage.join("config.err");
        let err_file = fs::File::create(&config_err).map_err(|_| 1)?;
        let err_file2 = err_file.try_clone().map_err(|_| 1)?;
        let mut tar = Command::new("tar");
        tar.arg("-C").arg("/").arg("-czf").arg(self.stage.join("config.tar.gz"));
        tar.arg("--warning=no-file-changed");
        for pattern in [
            format!("--exclude={}/.dsh/.credentials.yaml", home_rel),
            format!("--exclude={}/.dsh/certs", home_rel),
            "--exclude=*/.dsh/certs/*".to_string(),
            "--exclude=*.env*".to_string(),
            "--exclude=*.key".to_string(),
            "--exclude=*.pem".to_string(),
            "--exclude=*.p12".to_string(),
            "--exclude=*credentials*".to_string(),
            "--exclude=*pocket-id.db-*".to_string(),
            "--exclude=*pocket-id.db.bak-*".to_string(),
            "--exclude=usr/local/sbin/dsh-root-helper".to_string(),
            "--exclude=usr/local/sbin/block-tailnet-opencode.sh".to_string(),
        ] {
            tar.arg(pattern);
        }
        tar.arg("--ignore-failed-read");
        // $(cd / && ls -d ... 2>/dev/null): 存在するパスだけを順に渡す
        for member in config_members(&home_rel) {
            let abs = Path::new("/").join(&member);
            if fs::symlink_metadata(&abs).is_ok() {
                tar.arg(member);
            }
        }
        tar.arg("--exclude=*/node_modules");
        tar.args(&sudoers_args);
        tar.stdout(Stdio::null()).stderr(Stdio::from(err_file2));
        let status = tar.status().map_err(|_| 1)?;
        if !status.success() {
            return Err(exit_code(&status));
        }
        let _ = err_file;
        if fs::metadata(self.stage.join("config.tar.gz")).map(|m| m.len() == 0).unwrap_or(true) {
            let text = fs::read(&config_err).unwrap_or_default();
            self.log_line(&format!(
                "FAIL: config tar produced no output; stderr: {}",
                head_with(&text, 500)
            ));
            return Err(1);
        }
        if fs::metadata(&config_err).map(|m| m.len() > 0).unwrap_or(false) {
            let text = fs::read(&config_err).unwrap_or_default();
            self.log_line(&format!("WARN: tar config stderr: {}", head_with(&text, 300)));
        }

        self.step = "state".to_string();
        // 3. 状態記録（ベンダーコマンド失敗は握り潰さず明示失敗にする）
        let mut state = fs::File::create(self.stage.join("state.txt")).map_err(|_| 1)?;
        match Command::new("tailscale").args(["serve", "status"]).output() {
            Ok(out) => {
                write_both(&mut state, &out);
                if !out.status.success() {
                    let _ = writeln!(state, "tailscale: not running (teardown 2026-12-02)");
                }
            }
            Err(_) => {
                let _ = writeln!(state, "tailscale: not running (teardown 2026-12-02)");
            }
        }
        let _ = writeln!(state, "--- ufw ---");
        run_into(&mut state, Command::new("sudo").args([
            "-n",
            "/usr/local/sbin/dsh-root-helper",
            "ufw-status",
        ]))?;
        let _ = writeln!(state, "--- listeners ---");
        run_into(&mut state, Command::new("ss").arg("-lntp"))?;
        let _ = writeln!(state, "--- containers ---");
        run_into(
            &mut state,
            Command::new("docker").args(["ps", "--format", "{{.Names}}\\t{{.Image}}\\t{{.Status}}"]),
        )?;

        let readme = "DSH 自動バックアップ（秘密・会話履歴を含む）
- config.tar.gz : ゲート設定（**env は含まない**）、systemd unit、DSHホーム（~/.dsh, agentrouterのsessions/storages/profiles）
- pocket-id.db  : Pocket ID の整合スナップショット（ENCRYPTION_KEY 必須）
- repos.tar.gz  : 個人リポジトリ＋指示設定（**dsh.env / .env は含まない**。`*.env*` を除外）
- state.txt     : Serve / UFW / 待受 / コンテナの記録
復元: 展開 → DB配置（同キー） → systemctl --user daemon-reload → restart dsh-passkey-stack
注意: 共有・アップロード禁止。ディスクを物理的に保護すること。
";
        fs::write(self.stage.join("README-RESTORE.txt"), readme).map_err(|_| 1)?;

        // ( cd "$stage" && { printf ...; ls cloudflared/*; } | xargs -r sha256sum >SHA256SUMS )
        let mut names: Vec<String> = ["config.tar.gz", "repos.tar.gz", "pocket-id.db", "state.txt", "README-RESTORE.txt"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        if let Ok(entries) = fs::read_dir(self.stage.join("cloudflared")) {
            let mut extra: Vec<String> = entries
                .flatten()
                .map(|e| format!("cloudflared/{}", e.file_name().to_string_lossy()))
                .collect();
            extra.sort();
            names.extend(extra);
        }
        let sums = fs::File::create(self.stage.join("SHA256SUMS")).map_err(|_| 1)?;
        let mut child = Command::new("sha256sum")
            .current_dir(&self.stage)
            .stdin(Stdio::piped())
            .stdout(Stdio::from(sums))
            .spawn()
            .map_err(|_| 1)?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(format!("{}\n", names.join("\n")).as_bytes());
        }
        match child.wait() {
            Ok(status) if status.success() => {}
            Ok(status) => return Err(exit_code(&status)),
            Err(_) => return Err(1),
        }

        if chmod_recursive(&self.stage, &|mode| mode & !0o077).is_err() {
            return Err(1);
        }

        // 4-5. 書き込みと検証（root-helper に固定操作を委譲）
        // sudo-rs は引数のワイルドカードを許可しないため、helper は引数を取らない。
        // 公開名はステージ内の .backup-name から読ませる。
        fs::write(self.stage.join(".backup-name"), format!("{}\n", name)).map_err(|_| 1)?;
        if !Command::new("sudo")
            .args(["-n", "/usr/local/sbin/dsh-root-helper", "publish-backup"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            self.log_line(&format!("FAIL: publish-backup {}", name));
            return Err(1);
        }
        let size = Command::new("du")
            .arg("-sh")
            .arg(&self.stage)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        let size = size.split('\t').next().unwrap_or("").trim().to_string();
        self.log_line(&format!("OK: {} ({}) verified", name, size));

        // 6. 世代管理は root-helper の publish-backup 内で実施
        Ok(())
    }
}

fn run_into(file: &mut fs::File, cmd: &mut Command) -> Result<(), i32> {
    match cmd.output() {
        Ok(out) => {
            write_both(file, &out);
            if out.status.success() {
                Ok(())
            } else {
                Err(exit_code(&out.status))
            }
        }
        Err(_) => Err(1),
    }
}

fn copy_into(src: &Path, dir: &Path) {
    if let Some(name) = src.file_name() {
        let _ = fs::copy(src, dir.join(name));
    }
}

fn prune_failed(backup: &Path) {
    let entries = match fs::read_dir(backup) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    let mut failed: Vec<(std::time::SystemTime, String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("failed-") {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        failed.push((mtime, name, entry.path()));
    }
    failed.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, _, path) in failed.into_iter().skip(3) {
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
}

fn config_members(home_rel: &str) -> Vec<String> {
    let h = |p: &str| format!("{}/{}", home_rel, p);
    vec![
        h(".config/systemd/user/dsh-passkey-stack.service"),
        h(".config/systemd/user/dsh-web.service"),
        h(".config/systemd/user/dsh-web-agentrouter.service"),
        h(".config/systemd/user/dsh-backup-offsite.service"),
        h(".config/systemd/user/dsh-backup-offsite.timer"),
        h(".config/systemd/user/dsh-passkey-watchdog.service"),
        h(".config/systemd/user/dsh-passkey-watchdog.timer"),
        h(".config/systemd/user/dsh-health-report.service"),
        h(".config/systemd/user/dsh-health-report.timer"),
        h(".config/systemd/user/dsh-github-inventory.service"),
        h(".config/systemd/user/dsh-github-inventory.timer"),
        h(".config/systemd/user/dsh-backup-verify.service"),
        h(".config/systemd/user/dsh-backup-verify.timer"),
        h(".config/systemd/user/dsh-security-scan.service"),
        h(".config/systemd/user/dsh-security-scan.timer"),
        h(".config/systemd/user/dsh-advisory-check.service"),
        h(".config/systemd/user/dsh-advisory-check.timer"),
        "etc/systemd/system/block-tailnet-opencode.service".to_string(),
        "usr/local/sbin/block-tailnet-opencode.sh".to_string(),
        "etc/systemd/system/dsh-passkey-stack.service".to_string(),
        "etc/systemd/system/system-all-update-boot.service.d/override.conf".to_string(),
        "usr/local/sbin/system-all-update-wait.sh".to_string(),
        "usr/local/sbin/dsh-root-helper".to_string(),
        h("document/deepseek-harness/default-workspace/passkey-gateway/trial"),
        h("document/deepseek-harness/default-workspace/passkey-gateway/register"),
        h("document/deepseek-harness/default-workspace/passkey-gateway/login-entry"),
        h("document/deepseek-harness/default-workspace/passkey-gateway/scripts"),
        h("document/deepseek-harness/default-workspace/AGENTS.md"),
        h("document/deepseek-harness/default-workspace/passkey-gateway/docs"),
        h(".dsh"),
        h(".dsh-agentrouter/sessions"),
        h(".dsh-agentrouter/storages"),
        h(".dsh-agentrouter/profiles"),
        h(".dsh-agentrouter/dsh-mobile-maxxing"),
    ]
}

fn main() {
    let root = home().join("document/deepseek-harness/default-workspace/passkey-gateway");
    let log = root.join("docs/backup-offsite.log");
    let mnt = PathBuf::from("/mnt/timeshift");

    if !Path::new(&format!("/dev/disk/by-uuid/{}", UUID)).exists() {
        let line = format!("{} SKIP: backup disk not present", now_iso());
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&log) {
            let _ = writeln!(f, "{}", line);
        }
        cleanup(&mnt);
        return;
    }

    if fs::create_dir_all(root.join("backup")).is_err() {
        cleanup(&mnt);
        std::process::exit(1);
    }
    let stage = match mktemp_dir(&root.join("backup")) {
        Some(stage) => stage,
        None => {
            cleanup(&mnt);
            std::process::exit(1);
        }
    };

    let mut backup = Backup { root, log, mnt, stage, step: "init".to_string() };
    backup.execute();
}
