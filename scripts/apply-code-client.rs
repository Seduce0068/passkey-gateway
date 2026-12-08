#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::thread;
use std::time::Duration;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("usage: apply-code-client.sh <client_id> <client_secret>");
        std::process::exit(2);
    }
    let id = &args[0];
    let secret = &args[1];
    if id.is_empty() || secret.is_empty() {
        eprintln!("ERROR: 空の値があります");
        std::process::exit(2);
    }

    let root = script_root();
    let envf = format!("{}/trial/oauth2-proxy/oauth2-proxy-code.env", root);

    // cookie secret
    let cookie = Command::new("openssl")
        .args(["rand", "-base64", "32"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).replace('\n', ""))
        .unwrap_or_default();

    // umask 077 then write
    let content = format!(
        "OAUTH2_PROXY_CLIENT_ID={}\nOAUTH2_PROXY_CLIENT_SECRET={}\nOAUTH2_PROXY_COOKIE_SECRET={}\n",
        id, secret, cookie
    );
    let _ = fs::write(&envf, content);
    let _ = fs::set_permissions(&envf, fs::Permissions::from_mode(0o600));
    eprintln!("作成: {} (0600)", envf);

    // python edit compose
    let compose_path = format!("{}/trial/compose.trial.yaml", root);
    if let Ok(s) = fs::read_to_string(&compose_path) {
        let needle = "  oauth2-proxy-code:";
        if let Some(i) = s.find(needle) {
            // find \n  caddy: after i
            let search = "\n  caddy:";
            let j = s[i..].find(search).map(|x| i + x).unwrap_or(s.len());
            let mut block = s[i..j].to_string();
            if !block.contains("oauth2-proxy-code.env") {
                block = block.replace(
                    "env_file: [\"./oauth2-proxy/oauth2-proxy.env\"]",
                    "env_file: [\"./oauth2-proxy/oauth2-proxy-code.env\"]",
                );
                let new_s = format!("{}{}{}", &s[..i], block, &s[j..]);
                let _ = fs::write(&compose_path, new_s);
                eprintln!("compose: dedicated env for code proxy");
            }
        }
    }

    // cd root/trial; docker compose ...
    let trial = format!("{}/trial", root);
    let _ = env::set_current_dir(&trial);
    let _ = Command::new("docker")
        .args(["compose", "-f", "compose.trial.yaml", "-f", "compose.trial.override.yaml", "up", "-d", "oauth2-proxy-code"])
        .status();
    thread::sleep(Duration::from_secs(5));
    let _ = Command::new("docker")
        .args(["inspect", "dsh-passkey-trial-oauth2-proxy-code-1", "--format", "{{.Config.Env}}"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();

    eprintln!("切替完了。https://code.serpent.pp.ua/ でパスキーログインを確認してください。");
}

fn script_root() -> String {
    let args: Vec<String> = std::env::args().collect();
    let script = args.first().cloned().unwrap_or_default();
    let script_dir = std::path::PathBuf::from(&script).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let root = script_dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    root.display().to_string()
}