#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::Command;

fn home() -> String { env::var("HOME").unwrap_or_default() }

fn read_trim(path: &str) -> String {
    fs::read_to_string(path).map(|s| s.replace('\n', "")).unwrap_or_default()
}

fn die(msg: &str) -> ! {
    eprintln!("cf-api: {}", msg);
    std::process::exit(1);
}

fn main() {
    let home = home();
    let zone_name = env::var("CF_ZONE").unwrap_or_else(|_| "serpent.pp.ua".to_string());
    let read_file = env::var("CLOUDFLARE_TOKEN_FILE").unwrap_or_else(|_| format!("{}/.config/cloudflare/api-token", home));
    let write_file = env::var("CLOUDFLARE_WRITE_TOKEN_FILE").unwrap_or_else(|_| format!("{}/.config/cloudflare/api-token-write", home));

    let mut read_token = env::var("CLOUDFLARE_API_TOKEN").unwrap_or_default();
    if read_token.is_empty() && std::path::Path::new(&read_file).is_file() {
        read_token = read_trim(&read_file);
    }
    let mut write_token = env::var("CLOUDFLARE_WRITE_TOKEN").unwrap_or_default();
    if write_token.is_empty() && std::path::Path::new(&write_file).is_file() {
        write_token = read_trim(&write_file);
    }

    if read_token.is_empty() { die(&format!("read token not found ({read_file} or CLOUDFLARE_API_TOKEN)")); }

    let account_id = || -> String {
        if let Ok(v) = env::var("CF_ACCOUNT_ID") { if !v.is_empty() { return v; } }
        let p = format!("{}/.config/cloudflare/account-id", home);
        if std::path::Path::new(&p).is_file() { return read_trim(&p); }
        let out = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", read_token),"https://api.cloudflare.com/client/v4/accounts"]).output();
        let body = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        let jq = Command::new("jq").args(["-r",".result[0].id // empty"]).output_with_stdin(&body);
        String::from_utf8_lossy(&jq.stdout).trim().to_string()
    };

    let zone_id = || -> String {
        let out = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", read_token),&format!("https://api.cloudflare.com/client/v4/zones?name={}", zone_name)]).output();
        let body = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        let jq = Command::new("jq").args(["-r","if .success then .result[0].id // empty else empty end"]).output_with_stdin(&body);
        String::from_utf8_lossy(&jq.stdout).trim().to_string()
    };

    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().cloned().unwrap_or_else(|| "verify".to_string());

    match cmd.as_str() {
        "verify" => {
            let out = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", read_token),"https://api.cloudflare.com/client/v4/user/tokens/verify"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let jq = Command::new("jq").args(["-r",r#""read: success=\(.success) status=\(.result.status)""#]).output_with_stdin(&out);
            println!("{}", String::from_utf8_lossy(&jq.stdout).trim());
        }
        "verify-write" => {
            let t = if write_token.is_empty() { read_token.clone() } else { write_token.clone() };
            if t.is_empty() { die("token not configured"); }
            let out = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", t),"https://api.cloudflare.com/client/v4/user/tokens/verify"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let jq = Command::new("jq").args(["-r",r#""write: success=\(.success) status=\(.result.status)""#]).output_with_stdin(&out);
            println!("{}", String::from_utf8_lossy(&jq.stdout).trim());
        }
        "zone" => {
            println!("{}", zone_id());
        }
        "tunnels" => {
            let acct = account_id();
            if acct.is_empty() { die("account id unavailable (set CF_ACCOUNT_ID)"); }
            let out = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", read_token),&format!("https://api.cloudflare.com/client/v4/accounts/{}/cfd_tunnel", acct)]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let jq = Command::new("jq").args(["-r",".result[] | \"\\(.id)\\t\\(.name)\\t\\(.status)\""]).output_with_stdin(&out);
            print!("{}", String::from_utf8_lossy(&jq.stdout));
        }
        "ingress" => {
            let tunnel_id = args.get(1).cloned().unwrap_or_default();
            if tunnel_id.is_empty() { die("usage: cf-api ingress <tunnel-id>"); }
            let acct = account_id();
            if acct.is_empty() { die("account id unavailable (set CF_ACCOUNT_ID)"); }
            let out = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", read_token),&format!("https://api.cloudflare.com/client/v4/accounts/{}/cfd_tunnel/{}/configurations", acct, tunnel_id)]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let jq = Command::new("jq").args(["-r",".result.config.ingress[] | \"\\(.hostname // \"*\")\\t\\(.service)\""]).output_with_stdin(&out);
            print!("{}", String::from_utf8_lossy(&jq.stdout));
        }
        "ingress-add" => {
            let tunnel_id = args.get(1).cloned().unwrap_or_default();
            let host = args.get(2).cloned().unwrap_or_default();
            let svc = args.get(3).cloned().unwrap_or_default();
            let apply = args.get(4).map(|x| x.as_str()) == Some("--apply");
            if tunnel_id.is_empty() || host.is_empty() || svc.is_empty() {
                die("usage: cf-api ingress-add <tunnel-id> <hostname> <service> [--apply]");
            }
            let acct = account_id();
            if acct.is_empty() { die("account id unavailable (set CF_ACCOUNT_ID)"); }
            let cfg = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", read_token),&format!("https://api.cloudflare.com/client/v4/accounts/{}/cfd_tunnel/{}/configurations", acct, tunnel_id)]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let check = Command::new("jq").args(["-e","--arg","h",&host,".result.config.ingress[] | select(.hostname == $h)"]).output_with_stdin(&cfg);
            if check.status.success() {
                println!("already present: {}", host);
                return;
            }
            let body_out = Command::new("jq").args(["--arg","h",&host,"--arg","s",&svc,"{config: (.result.config | .ingress = (.ingress[:-1] + [{hostname: $h, service: $s}] + [.ingress[-1]]))}"]).output_with_stdin(&cfg);
            let body = String::from_utf8_lossy(&body_out.stdout).trim().to_string();
            if !apply {
                println!("DRY-RUN (add --apply to PUT; requires write token):");
                let pretty_out = Command::new("jq").args(["."]).output_with_stdin(&body);
                let pretty = String::from_utf8_lossy(&pretty_out.stdout).trim().to_string();
                println!("{}", pretty);
                return;
            }
            let t = if write_token.is_empty() { read_token.clone() } else { write_token.clone() };
            if t.is_empty() { die("token not configured"); }
            let out = Command::new("curl").args(["-sS","--max-time","20","-X","PUT","-H",&format!("Authorization: Bearer {}", t),"-H","Content-Type: application/json",&format!("https://api.cloudflare.com/client/v4/accounts/{}/cfd_tunnel/{}/configurations", acct, tunnel_id),"--data",&body]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let jq = Command::new("jq").args(["-r","\"success=\\(.success)\""]).output_with_stdin(&out);
            println!("{}", String::from_utf8_lossy(&jq.stdout).trim());
        }
        "capabilities" => {
            let zid = zone_id();
            let acct = account_id();
            let probe = |label: &str, url: &str| {
                let out = Command::new("curl").args(["-sS","--max-time","20","-o","/dev/null","-w","%{http_code}","-H",&format!("Authorization: Bearer {}", read_token),url]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
                let code = out.trim();
                let status = if code == "200" { "OK".to_string() } else { format!("DENIED ({})", code) };
                println!("{:<28} {}", label, status);
            };
            probe("zone read", &format!("https://api.cloudflare.com/client/v4/zones?name={}", zone_name));
            if !zid.is_empty() { probe("dns read", &format!("https://api.cloudflare.com/client/v4/zones/{}/dns_records?per_page=1", zid)); }
            if !zid.is_empty() { probe("zone settings read", &format!("https://api.cloudflare.com/client/v4/zones/{}/settings", zid)); }
            if !zid.is_empty() { probe("zone waf read", &format!("https://api.cloudflare.com/client/v4/zones/{}/rulesets?per_page=1", zid)); }
            if !acct.is_empty() { probe("tunnel read", &format!("https://api.cloudflare.com/client/v4/accounts/{}/cfd_tunnel", acct)); }
            if !acct.is_empty() { probe("account settings read", "https://api.cloudflare.com/client/v4/accounts"); }
            if !acct.is_empty() { probe("access apps read", &format!("https://api.cloudflare.com/client/v4/accounts/{}/access/apps", acct)); }
        }
        "dns-add" => {
            let name = args.get(1).cloned().unwrap_or_default();
            let target = args.get(2).cloned().unwrap_or_default();
            let apply = args.get(3).map(|s| s.as_str()) == Some("--apply");
            if name.is_empty() || target.is_empty() { die("usage: cf-api dns-add <name> <target> [--apply]"); }
            let zid = zone_id();
            if zid.is_empty() { die("zone id unavailable"); }
            if !apply {
                println!("DRY-RUN: CNAME {}.{} -> {} (proxied)", name, zone_name, target);
                return;
            }
            let t = if write_token.is_empty() { read_token.clone() } else { write_token.clone() };
            if t.is_empty() { die("token not configured"); }
            let body = Command::new("jq").args(["-n","--arg","n",&name,"--arg","t",&target,"--arg","z",&zone_name,r#"{type:"CNAME", name:($n+"."+$z), content:$t, proxied:true}"#]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
            let out = Command::new("curl").args(["-sS","--max-time","20","-X","POST","-H",&format!("Authorization: Bearer {}", t),"-H","Content-Type: application/json",&format!("https://api.cloudflare.com/client/v4/zones/{}/dns_records", zid),"--data",&body]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let jq = Command::new("jq").args(["-r",r#"if .success then "created \(.result.name) -> \(.result.content)" else "error: \(.errors[0].message)" end"#]).output_with_stdin(&out);
            println!("{}", String::from_utf8_lossy(&jq.stdout).trim());
        }
        "dns" => {
            let zid = zone_id();
            if zid.is_empty() { die("zone id unavailable"); }
            let out = Command::new("curl").args(["-sS","--max-time","20","-H",&format!("Authorization: Bearer {}", read_token),&format!("https://api.cloudflare.com/client/v4/zones/{}/dns_records?per_page=100", zid)]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let jq = Command::new("jq").args(["-r",".result[] | \"\\(.type)\\t\\(.name)\\t\\(.content)\""]).output_with_stdin(&out);
            print!("{}", String::from_utf8_lossy(&jq.stdout));
        }
        _ => {
            die("usage: cf-api {verify|verify-write|capabilities|zone|tunnels|ingress <id>|ingress-add <id> <host> <svc> [--apply]|dns|dns-add <name> <target> [--apply]}");
        }
    }
}

trait CmdStdin {
    fn output_with_stdin(&mut self, input: &str) -> std::process::Output;
}
impl CmdStdin for Command {
    fn output_with_stdin(&mut self, input: &str) -> std::process::Output {
        use std::io::Write;
        use std::process::Stdio;
        self.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = self.spawn().unwrap();
        if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(input.as_bytes()); }
        child.wait_with_output().unwrap()
    }
}