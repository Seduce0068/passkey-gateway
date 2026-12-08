#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::Command;

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let cfg = format!("{}/.oci/config", home);
    let mut path_env = format!("{}/.local/bin", home);
    if let Ok(p) = env::var("PATH") {
        path_env = format!("{}:{}", path_env, p);
    }
    env::set_var("PATH", &path_env);

    // awk -F= '/^key_file=/{print $2}'
    let key = awk_value(&cfg, "key_file");
    let fp_cfg = awk_value(&cfg, "fingerprint");

    let mut ok = 1i32;
    println!("== OCI preflight ==");
    if fs::metadata(&cfg).is_ok() {
        let perms = stat_perms(&cfg);
        println!("  config: OK (perms {})", perms);
    } else {
        println!("  config: NG");
        ok = 0;
    }
    if !key.is_empty() && fs::metadata(&key).is_ok() {
        let perms = stat_perms(&key);
        println!("  key_file: OK (perms {})", perms);
    } else {
        println!("  key_file: NG");
        ok = 0;
    }
    if fs::metadata(&key).is_ok() {
        let fp_key = openssl_fingerprint(&key);
        if fp_key == fp_cfg {
            println!("  fingerprint: 一致");
        } else {
            println!("  fingerprint: 不一致（要修正）");
            ok = 0;
        }
    }
    if ok != 1 {
        println!("== 結果: ローカル設定にNG ==");
        std::process::exit(1);
    }
    println!("  auth test: oci iam region list ...");
    let out = Command::new("timeout")
        .args(["60", "oci", "iam", "region", "list", "--output", "json"])
        .output();
    let (rc, stdout, stderr) = match out {
        Ok(o) => (o.status.code().unwrap_or(1), o.stdout, o.stderr),
        Err(_) => (1, Vec::new(), Vec::new()),
    };
    let combined = format!("{}\n{}", String::from_utf8_lossy(&stdout), String::from_utf8_lossy(&stderr));
    if rc == 0 {
        println!("== 結果: OK（認証成功） ==");
    } else {
        let err = extract_code(&combined).unwrap_or_else(|| "code不明".to_string());
        // original: ${err:-code不明}; err includes full "code": "..." or just code? We'll print as is.
        let msg = if err == "code不明" { "code不明".to_string() } else { err };
        println!("== 結果: 認証失敗（{}） ==", msg);
        println!("  ローカル鍵と設定指紋は一致 → サーバー側でAPIキーが未登録/失効の可能性。");
        println!("  OCIコンソール: Identity → Users → API Keys で公開鍵を再登録し、");
        println!("  oci setup config で fingerprint を更新してください。");
        std::process::exit(2);
    }
}

fn awk_value(cfg: &str, key: &str) -> String {
    // awk -F= '/^key=/{print $2}' then tr -d ' '
    if let Ok(s) = fs::read_to_string(cfg) {
        for line in s.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix(&format!("{}=", key)) {
                return rest.trim().to_string();
            }
        }
    }
    String::new()
}

fn stat_perms(path: &str) -> String {
    let out = Command::new("stat").args(["-c", "%A", path]).output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

fn openssl_fingerprint(key: &str) -> String {
    // openssl rsa -in key -pubout -outform DER | openssl md5 -c | awk '{print $2}'
    let bash = format!(
        "openssl rsa -in {} -pubout -outform DER 2>/dev/null | openssl md5 -c | awk '{{print $2}}'",
        shell_single_quote(key)
    );
    let out = Command::new("bash").arg("-c").arg(&bash).output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

fn extract_code(s: &str) -> Option<String> {
    // grep -oE '"code": *"[^"]+"'
    let idx = s.find("\"code\"")?;
    let rest = &s[idx..];
    let colon = rest.find(':')?;
    let rest = &rest[colon + 1..];
    let q1 = rest.find('"')?;
    let rest = &rest[q1..];
    // rest starts with quote
    let q2 = rest[1..].find('"')?;
    Some(rest[..q2 + 2].to_string())
}

fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}