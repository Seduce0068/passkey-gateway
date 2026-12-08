#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

struct Guard {
    dir: PathBuf,
}
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = script_root();
    let home = env::var("HOME").unwrap_or_default();
    let cfg = format!("{}/.config", env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", home)));
    let cfg = cfg; // keep
    let recipient_file = format!("{}/dsh-backup/recipient", cfg);
    let out = args.first().cloned().unwrap_or_default();
    if out.is_empty() {
        eprintln!("usage: backup-secrets.sh <output.gpg>");
        std::process::exit(2);
    }
    // recipient readable?
    if fs::read_to_string(&recipient_file).is_err() {
        eprintln!("backup-secrets: recipient not configured ({})", recipient_file);
        std::process::exit(3);
    }
    // gpg available?
    let gpg_ok = Command::new("gpg").arg("--version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    // command -v gpg
    let gpg_ok = gpg_ok || Command::new("command").args(["-v", "gpg"]).status().map(|s| s.success()).unwrap_or(false);
    if !gpg_ok {
        // fallback: which
        let w = Command::new("which").arg("gpg").status().map(|s| s.success()).unwrap_or(false);
        if !w {
            eprintln!("backup-secrets: gpg not found");
            std::process::exit(3);
        }
    }

    let fpr = fs::read_to_string(&recipient_file).unwrap_or_default().replace('\n', "");

    let tmp = std::env::temp_dir().join(format!("backup-secrets-{}", std::process::id()));
    let _ = fs::create_dir_all(&tmp);
    let _guard = Guard { dir: tmp.clone() };
    let bundle = tmp.join("bundle");
    let _ = fs::create_dir_all(&bundle);
    let _ = fs::set_permissions(&bundle, std::fs::Permissions::from_mode(0o700));

    let add = |src: &str, name: &str, bundle: &PathBuf| {
        if let Ok(_) = fs::metadata(src) {
            // readable? try copy
            let dest = bundle.join(name);
            let _ = fs::copy(src, &dest);
        } else {
            eprintln!("backup-secrets: missing {}", src);
        }
    };

    add(&format!("{}/register/pocket-id.env", root), "pocket-id.env", &bundle);
    add(&format!("{}/trial/oauth2-proxy/oauth2-proxy.env", root), "oauth2-proxy.env", &bundle);
    add(&format!("{}/.cloudflared/config.yml", home), "cloudflared-config.yml", &bundle);
    add(&format!("{}/.config/dsh-notify.env", home), "dsh-notify.env", &bundle);

    let readme = "DSH gate secrets (restore bundle)\n- pocket-id.env        : ENCRYPTION_KEY（Pocket ID DB の復号に必須）\n- oauth2-proxy.env     : CLIENT_SECRET / COOKIE_SECRET\n- cloudflared-config.yml : Tunnel token\n- dsh-notify.env       : ntfy の URL/トピック\n復号: gpg -d secrets.tar.gz.gpg | tar -xz\n";
    let _ = fs::write(bundle.join("README.txt"), readme);

    let tarball = tmp.join("secrets.tar.gz");
    let status = Command::new("tar")
        .args(["-C", &bundle.display().to_string(), "-czf", &tarball.display().to_string(), "."])
        .status();
    if !status.map(|s| s.success()).unwrap_or(false) {
        std::process::exit(1);
    }

    let status = Command::new("gpg")
        .args(["--batch", "--yes", "--trust-model", "always", "-e", "-r", &fpr, "-o", &out, &tarball.display().to_string()])
        .status();
    if !status.map(|s| s.success()).unwrap_or(false) {
        std::process::exit(1);
    }
    let _ = Command::new("chmod").args(["600", &out]).status();

    let size = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    println!("backup-secrets: wrote {} ({} bytes)", out, size);
}

fn script_root() -> String {
    let args: Vec<String> = std::env::args().collect();
    let script = args.first().cloned().unwrap_or_default();
    let script_dir = std::path::PathBuf::from(&script).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let root = script_dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    root.display().to_string()
}