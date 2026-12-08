#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

fn home() -> String { env::var("HOME").unwrap_or_default() }
fn read_trim(path: &str) -> String { fs::read_to_string(path).map(|s| s.replace('\n', "")).unwrap_or_default() }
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
    let worker = "jarvis-gw";
    let domain = "jarvis-gw.serpent.pp.ua";
    let zone = "serpent.pp.ua";

    let script = env::args().next().unwrap_or_default();
    let script_dir = std::path::Path::new(&script).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let src = script_dir.parent().map(|p| p.join("workers/mcp-gateway/worker.js")).unwrap_or_else(|| std::path::PathBuf::from("workers/mcp-gateway/worker.js")).display().to_string();

    let relay_env = format!("{}/.config/cloudflare/jarvis-gw.env", home);
    let access_env = format!("{}/.config/cloudflare/jarvis-mcp-access.env", home);

    if std::path::Path::new(&relay_env).is_file() { source_env(&relay_env); }
    let approval = match env::var("APPROVAL_CODE") { Ok(v) if !v.is_empty() => v, _ => {
        let code = Command::new("openssl").args(["rand","-hex","6"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let _ = fs::OpenOptions::new().create(true).append(true).open(&relay_env).and_then(|mut f| { use std::io::Write; writeln!(f, "APPROVAL_CODE={}", code) });
        code
    }};
    env::set_var("APPROVAL_CODE", &approval);
    let token_secret = match env::var("TOKEN_SECRET") { Ok(v) if !v.is_empty() => v, _ => {
        let sec = Command::new("openssl").args(["rand","-hex","32"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let _ = fs::OpenOptions::new().create(true).append(true).open(&relay_env).and_then(|mut f| { use std::io::Write; writeln!(f, "TOKEN_SECRET={}", sec) });
        sec
    }};
    env::set_var("TOKEN_SECRET", &token_secret);
    let _ = Command::new("chmod").args(["600",&relay_env]).status();
    source_env(&access_env);

    let ci = env::var("ACCESS_CLIENT_ID").unwrap_or_default();
    let cs = env::var("ACCESS_CLIENT_SECRET").unwrap_or_default();

    let tools = r#"["filesystem.list","filesystem.read","git.diff","git.status","homeassistant.get_state"]"#;
    let headers = Command::new("jq").args(["-cn","--arg","ci",&ci,"--arg","cs",&cs,r#"{"CF-Access-Client-Id":$ci,"CF-Access-Client-Secret":$cs}"#]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();

    let zout = Command::new("curl").args(["-sS","-H",&format!("Authorization: Bearer {}",key),&format!("https://api.cloudflare.com/client/v4/zones?name={}",zone)]).output();
    let zbody = zout.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let zid = jq_stdin(&zbody, &["-r",".result[0].id // empty"]).trim().to_string();
    if zid.is_empty() { eprintln!("zone id unavailable"); std::process::exit(1); }

    let meta = Command::new("mktemp").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let filter = r#"{main_module:"worker.js", compatibility_date:"2026-11-01", observability:{enabled:true, head_sampling_rate:1}, bindings:[{type:"durable_object_namespace", name:"RATE_LIMITER", class_name:"RateLimiter"},{type:"plain_text", name:"UPSTREAM_URL", text:$url},{type:"secret_text", name:"UPSTREAM_HEADERS", text:$hd},{type:"plain_text", name:"ALLOWED_TOOLS", text:$tl},{type:"secret_text", name:"APPROVAL_CODE", text:$ac},{type:"secret_text", name:"TOKEN_SECRET", text:$ts}]}"#;
    let f = fs::File::create(&meta).unwrap();
    let _ = Command::new("jq").args(["-n","--arg","url","https://jarvis-mcp.serpent.pp.ua/mcp","--arg","hd",&headers,"--arg","tl",tools,"--arg","ac",&approval,"--arg","ts",&token_secret,filter]).stdout(f).status();
    let _ = Command::new("chmod").args(["600",&meta]).status();

    println!("== deploy {}", worker);
    let resp = Command::new("curl").args(["-sS","-X","PUT",&format!("{}/workers/scripts/{}",base,worker)]).arg("-H").arg(format!("Authorization: Bearer {}",key)).arg("-F").arg(format!("metadata=@{};type=application/json",meta)).arg("-F").arg(format!("worker.js=@{};filename=worker.js;type=application/javascript+module",src)).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let filtered = jq_stdin(&resp, &["-c","{success, errors}"]);
    if filtered.trim().is_empty() { let end = resp.len().min(300); print!("{}", &resp[..end]); } else { print!("{}", filtered); }
    let _ = fs::remove_file(&meta);

    println!("== custom domain");
    let jqdom = Command::new("jq").args(["-n","--arg","z",&zid,"--arg","h",domain,"--arg","s",worker,r#"{zone_id:$z, hostname:$h, service:$s, environment:"production"}"#]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let dom_resp = Command::new("curl").args(["-sS","-X","PUT",&format!("{}/workers/domains",base)]).arg("-H").arg(format!("Authorization: Bearer {}",key)).arg("-H").arg("Content-Type: application/json").arg("--data").arg(&jqdom).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let _ = jq_stdin(&dom_resp, &["-c","{success, errors, hostname: .result.hostname}"]);
}
