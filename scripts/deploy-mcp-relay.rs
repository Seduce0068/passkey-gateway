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
    let worker = "mcp-relay";
    let domain = "mcp.serpent.pp.ua";
    let zone = "serpent.pp.ua";

    let script = env::args().next().unwrap_or_default();
    let script_dir = std::path::Path::new(&script).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let src = script_dir.parent().map(|p| p.join("workers/mcp-gateway/worker.js")).unwrap_or_else(|| std::path::PathBuf::from("workers/mcp-gateway/worker.js")).display().to_string();

    let ha_file = format!("{}/.config/homeassistant/muse-token", home);
    let access_env = format!("{}/.config/homeassistant/muse-access.env", home);
    let relay_env = format!("{}/.config/cloudflare/mcp-relay.env", home);

    source_env(&access_env);
    let ha = read_trim(&ha_file);
    source_env(&relay_env);
    let approval = env::var("APPROVAL_CODE").unwrap_or_default();
    let token_secret = env::var("TOKEN_SECRET").unwrap_or_default();
    if approval.is_empty() { eprintln!("APPROVAL_CODE missing"); std::process::exit(1); }
    if token_secret.is_empty() { eprintln!("TOKEN_SECRET missing"); std::process::exit(1); }

    let tools = r#"["homeassistant__GetLiveContext","llm__GetDateTime","todo__get_items","automation__list_automations","automation__get_config","blueprint__list_blueprints","blueprint__get_blueprint","config__search_integrations","config__get_core_config","config__get_entity_settings","history__get_history","history__search_statistics","homeassistant__render_template","homeassistant__search_actions","repairs__get_issues","scene__list_scenes","scene__get_config","script__list_scripts","script__get_config","search__search","system_health__get_system_info","system_log__get_entries","trace__list_traces","trace__get_trace","intent__HassTurnOn","intent__HassTurnOff","light__HassLightSet","climate__HassClimateSetTemperature","fan__HassFanSetSpeed"]"#;
    let headers = Command::new("jq").args(["-cn","--arg","h",&ha,"--arg","ci",&env::var("CF_ACCESS_CLIENT_ID").unwrap_or_default(),"--arg","cs",&env::var("CF_ACCESS_CLIENT_SECRET").unwrap_or_default(),r#"{"Authorization":("Bearer "+$h),"CF-Access-Client-Id":$ci,"CF-Access-Client-Secret":$cs}"#]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();

    let zout = Command::new("curl").args(["-sS","-H",&format!("Authorization: Bearer {}",key),&format!("https://api.cloudflare.com/client/v4/zones?name={}",zone)]).output();
    let zbody = zout.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let zid = jq_stdin(&zbody, &["-r",".result[0].id // empty"]).trim().to_string();
    if zid.is_empty() { eprintln!("zone id unavailable"); std::process::exit(1); }

    let meta = Command::new("mktemp").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let filter = r#"{main_module:"worker.js", compatibility_date:"2026-11-01", observability:{enabled:true, head_sampling_rate:1}, bindings:[{type:"durable_object_namespace", name:"RATE_LIMITER", class_name:"RateLimiter"},{type:"plain_text", name:"UPSTREAM_URL", text:$url},{type:"secret_text", name:"UPSTREAM_HEADERS", text:$hd},{type:"plain_text", name:"ALLOWED_TOOLS", text:$tl},{type:"secret_text", name:"APPROVAL_CODE", text:$ac},{type:"secret_text", name:"TOKEN_SECRET", text:$ts}]}"#;
    let f = fs::File::create(&meta).unwrap();
    let _ = Command::new("jq").args(["-n","--arg","url","https://ha-api.serpent.pp.ua/api/mcp","--arg","hd",&headers,"--arg","tl",tools,"--arg","ac",&approval,"--arg","ts",&token_secret,filter]).stdout(f).status();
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
