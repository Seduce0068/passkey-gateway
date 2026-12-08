#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::Command;

fn home() -> String { env::var("HOME").unwrap_or_default() }

fn read_trim(path: &str) -> String {
    fs::read_to_string(path).map(|s| s.replace('\n', "")).unwrap_or_default()
}

fn jq_stdin(input: &str, args: &[&str]) -> String {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = match Command::new("jq").args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c, Err(_) => return String::new(),
    };
    if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(input.as_bytes()); }
    child.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

fn main() {
    let home = home();
    let token_file = format!("{}/.config/cloudflare/api-token", home);
    if !std::path::Path::new(&token_file).is_file() {
        eprintln!("token missing");
        std::process::exit(1);
    }
    let key = read_trim(&token_file);

    let zout = Command::new("curl").args(["-sS","--max-time","10","-H",&format!("Authorization: Bearer {}",key),"https://api.cloudflare.com/client/v4/zones?name=serpent.pp.ua"]).output();
    let zbody = zout.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let zid = jq_stdin(&zbody, &["-r",".result[0].id // empty"]).trim().to_string();
    if zid.is_empty() { eprintln!("zone id unavailable"); std::process::exit(1); }

    let now = Command::new("date").args(["-u","+%Y-%m-%dT%H:%M:%SZ"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let start = Command::new("date").args(["-u","-d","24 hours ago","+%Y-%m-%dT%H:%M:%SZ"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();

    let query = r#"query($z:String!,$s:Time!,$e:Time!){viewer{zones(filter:{zoneTag:$z}){httpRequestsAdaptiveGroups(filter:{datetime_geq:$s,datetime_leq:$e,clientRequestHTTPHost:"muse-relay.serpent.pp.ua"},limit:20){count dimensions{edgeResponseStatus}}}}}"#;
    let body = Command::new("jq").args(["-n","--arg","q",query,"--arg","z",&zid,"--arg","s",&start,"--arg","e",&now,r#"{query:$q, variables:{z:$z, s:$s, e:$e}}"#]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();

    let res = Command::new("curl").args(["-sS","--max-time","15","-X","POST","https://api.cloudflare.com/client/v4/graphql","-H",&format!("Authorization: Bearer {}",key),"-H","Content-Type: application/json","--data",&body]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    if res.trim().is_empty() { eprintln!("graphql unreachable"); std::process::exit(1); }

    let filter = r#"[.data.viewer.zones[0].httpRequestsAdaptiveGroups[]?] as $g | ($g | map(.count) | add // 0) as $t | ([$g[] | select(.dimensions.edgeResponseStatus >= 200 and .dimensions.edgeResponseStatus < 300) | .count] | add // 0) as $ok | ([$g[] | select(.dimensions.edgeResponseStatus >= 400 and .dimensions.edgeResponseStatus < 500) | .count] | add // 0) as $c4 | ([$g[] | select(.dimensions.edgeResponseStatus >= 500) | .count] | add // 0) as $c5 | "24h total=\($t) 2xx=\($ok) 4xx=\($c4) 5xx=\($c5)""#;
    let out = jq_stdin(&res, &[filter]);
    let trimmed = out.trim().to_string();
    if trimmed.is_empty() { eprintln!("graphql query failed"); std::process::exit(1); }
    println!("{}", trimmed);
}