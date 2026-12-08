#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

fn home() -> String { env::var("HOME").unwrap_or_default() }

fn read_trim(path: &str) -> String {
    fs::read_to_string(path).map(|s| s.replace('\n', "")).unwrap_or_default()
}

fn source_env(path: &str) {
    if let Ok(s) = fs::read_to_string(path) {
        for line in s.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') { continue; }
            if let Some(eq) = t.find('=') { env::set_var(&t[..eq], &t[eq + 1..]); }
        }
    }
}

fn jq_stdin(input: &str, args: &[&str]) -> String {
    let mut child = match Command::new("jq").args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c, Err(_) => return String::new(),
    };
    if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(input.as_bytes()); }
    child.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

fn main() {
    let home = home();
    let key = read_trim(&format!("{}/.config/cloudflare/api-token", home));
    let acct = read_trim(&format!("{}/.config/cloudflare/account-id", home));
    let base = format!("https://api.cloudflare.com/client/v4/accounts/{}", acct);
    let worker = "muse-relay";
    let domain = "muse-relay.serpent.pp.ua";
    let zone = "serpent.pp.ua";

    let access_env = format!("{}/.config/homeassistant/muse-access.env", home);
    let ha_file = format!("{}/.config/homeassistant/muse-token", home);
    let relay_env = format!("{}/.config/homeassistant/muse-relay.env", home);

    let script = env::args().next().unwrap_or_default();
    let script_dir = std::path::Path::new(&script).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let src = script_dir.parent().map(|p| p.join("workers/muse-relay/worker.js")).unwrap_or_else(|| std::path::PathBuf::from("workers/muse-relay/worker.js")).display().to_string();

    source_env(&access_env);
    let ha = read_trim(&ha_file);

    if std::path::Path::new(&relay_env).is_file() { source_env(&relay_env); }
    let relay = match env::var("RELAY_TOKEN") {
        Ok(v) if !v.is_empty() => v,
        _ => {
            let out = Command::new("openssl").args(["rand","-hex","32"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
            let content = format!("RELAY_TOKEN={}\n", out);
            let _ = fs::write(&relay_env, content);
            let _ = Command::new("chmod").args(["600",&relay_env]).status();
            out
        }
    };
    env::set_var("RELAY_TOKEN", &relay);

    let ci = env::var("CF_ACCESS_CLIENT_ID").unwrap_or_default();
    let cs = env::var("CF_ACCESS_CLIENT_SECRET").unwrap_or_default();
    let aw = env::var("ALLOW_WRITE").unwrap_or_else(|_| "true".to_string());

    let zout = Command::new("curl").args(["-4","-sS","-H",&format!("Authorization: Bearer {}",key),&format!("https://api.cloudflare.com/client/v4/zones?name={}",zone)]).output();
    let zbody = zout.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let zid = jq_stdin(&zbody, &["-r",".result[0].id // empty"]).trim().to_string();
    if zid.is_empty() { eprintln!("zone id unavailable"); std::process::exit(1); }

    let meta = Command::new("mktemp").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let filter = r#"{main_module:"worker.js", compatibility_date:"2026-11-01", observability:{enabled:true, head_sampling_rate:1}, bindings:[{type:"durable_object_namespace", name:"RATE_LIMITER", class_name:"RateLimiter"},{type:"secret_text", name:"RELAY_TOKEN", text:$r},{type:"secret_text", name:"ACCESS_CLIENT_ID", text:$ci},{type:"secret_text", name:"ACCESS_CLIENT_SECRET", text:$cs},{type:"secret_text", name:"HA_TOKEN", text:$h},{type:"plain_text", name:"ALLOW_WRITE", text:$aw}]}"#;
    let f = fs::File::create(&meta).unwrap();
    let _ = Command::new("jq").args(["-n","--arg","r",&relay,"--arg","ci",&ci,"--arg","cs",&cs,"--arg","h",&ha,"--arg","aw",&aw,filter]).stdout(f).status();
    let _ = Command::new("chmod").args(["600",&meta]).status();

    println!("== deploy worker");
    let resp = Command::new("curl").args(["-4","-sS","-X","PUT",&format!("{}/workers/scripts/{}",base,worker)]).arg("-H").arg(format!("Authorization: Bearer {}",key)).arg("-F").arg(format!("metadata=@{};type=application/json",meta)).arg("-F").arg(format!("worker.js=@{};filename=worker.js;type=application/javascript+module",src)).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let filtered = jq_stdin(&resp, &["-c","{success, errors}"]);
    if filtered.trim().is_empty() { let end = resp.len().min(300); print!("{}", &resp[..end]); } else { print!("{}", filtered); }
    let _ = fs::remove_file(&meta);

    println!("== custom domain");
    let jqdom = Command::new("jq").args(["-n","--arg","z",&zid,"--arg","h",domain,"--arg","s",worker,r#"{zone_id:$z, hostname:$h, service:$s, environment:"production"}"#]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let dom_resp = Command::new("curl").args(["-4","-sS","-X","PUT",&format!("{}/workers/domains",base)]).arg("-H").arg(format!("Authorization: Bearer {}",key)).arg("-H").arg("Content-Type: application/json").arg("--data").arg(&jqdom).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let _ = jq_stdin(&dom_resp, &["-c","{success, errors, hostname: .result.hostname}"]);

    println!("relay token stored at {}", relay_env);
}