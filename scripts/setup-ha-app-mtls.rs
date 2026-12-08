#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::Command;

fn home() -> String { env::var("HOME").unwrap_or_default() }

fn cf_tok() -> String {
    if let Ok(v) = env::var("CLOUDFLARE_WRITE_TOKEN") { if !v.is_empty() { return v; } }
    let write_tok_file = env::var("CLOUDFLARE_WRITE_TOKEN_FILE").unwrap_or_else(|_| format!("{}/.config/cloudflare/api-token-write", home()));
    if let Ok(s) = fs::read_to_string(&write_tok_file) { let t = s.trim().to_string(); if !t.is_empty() { return t; } }
    if let Ok(v) = env::var("CLOUDFLARE_API_TOKEN") { if !v.is_empty() { return v; } }
    let tok_file = env::var("CLOUDFLARE_TOKEN_FILE").unwrap_or_else(|_| format!("{}/.config/cloudflare/api-token", home()));
    if let Ok(s) = fs::read_to_string(&tok_file) { let t = s.trim().to_string(); if !t.is_empty() { return t; } }
    eprintln!("FAIL: Cloudflare API token not found");
    std::process::exit(1);
}

fn jq_pipe(input: &str, args: &[&str]) -> String {
    use std::io::Write;
    let mut child = Command::new("jq").args(args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(input.as_bytes()); }
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn main() {
    let home = home();
    // resolve script dir from argv[0]
    let script_dir = std::path::Path::new(&env::args().next().unwrap_or_default())
        .parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| ".".to_string());
    let cf_api = format!("{}/cf-api.sh", script_dir);

    let zone_id = env::var("CF_ZONE_ID").unwrap_or_else(|_| "eaea9d40b78d6b255929e78855e6b078".to_string());
    let tunnel_id = env::var("CF_TUNNEL_ID").unwrap_or_else(|_| "9d97b864-8d07-4b6f-a467-d6e48ae5730d".to_string());
    let host = "ha-app.serpent.pp.ua";
    let sub = "ha-app";
    let target = "http://127.0.0.1:8123";
    let mtls_dir = format!("{}/.config/cloudflare/ha-app-mtls", home);
    let cf_tok = cf_tok();

    let _ = fs::create_dir_all(&mtls_dir);
    let _ = Command::new("chmod").args(["700",&mtls_dir]).status();

    let key_file = format!("{}/ha-app-android.key", mtls_dir);
    let csr_file = format!("{}/ha-app-android.csr", mtls_dir);
    let crt_file = format!("{}/ha-app-android.crt", mtls_dir);
    let cid_file = format!("{}/cert-id.txt", mtls_dir);
    let pass_file = format!("{}/p12-pass.txt", mtls_dir);
    let p12_file = format!("{}/ha-app-android.p12", mtls_dir);

    // 1. key + csr
    if !std::path::Path::new(&key_file).exists() || fs::metadata(&key_file).map(|m| m.len()).unwrap_or(0) == 0
        || !std::path::Path::new(&csr_file).exists() || fs::metadata(&csr_file).map(|m| m.len()).unwrap_or(0) == 0 {
        let _ = Command::new("openssl").args(["req","-new","-newkey","rsa:2048","-nodes",
            "-keyout",&key_file,"-out",&csr_file,"-subj","/CN=ha-app-android/O=serpent-home"]).output();
        let _ = Command::new("chmod").args(["600",&key_file,&csr_file]).status();
    }

    // 2. issue cert
    if !std::path::Path::new(&crt_file).exists() || fs::metadata(&crt_file).map(|m| m.len()).unwrap_or(0) == 0 {
        println!("== Issuing Cloudflare Client Certificate ==");
        let csr_content = fs::read_to_string(&csr_file).unwrap_or_default();
        let body = jq_pipe(&csr_content, &["-Rs","{csr: ., validity_days: 1825}"]);
        let _ = Command::new("curl").args(["-sS","-X","POST",
            &format!("https://api.cloudflare.com/client/v4/zones/{}/client_certificates", zone_id),
            "-H",&format!("Authorization: Bearer {}", cf_tok),
            "-H","Content-Type: application/json","--data-binary","@-"])
            .stdin(std::process::Stdio::piped()).output();
        // use --data-binary with body via stdin pipe
        let mut child = Command::new("curl").args(["-sS","-X","POST",
            &format!("https://api.cloudflare.com/client/v4/zones/{}/client_certificates", zone_id),
            "-H",&format!("Authorization: Bearer {}", cf_tok),
            "-H","Content-Type: application/json","--data-binary","@-"])
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        if let Some(mut stdin) = child.stdin.take() { use std::io::Write; let _ = stdin.write_all(body.as_bytes()); }
        let out = child.wait_with_output().unwrap();
        let resp = String::from_utf8_lossy(&out.stdout).to_string();
        let success = jq_pipe(&resp, &["-r",".success"]);
        if success.trim() != "true" {
            eprintln!("FAIL: client_certificates create failed");
            eprintln!("{}", jq_pipe(&resp, &["-c","{success, errors}"]));
            std::process::exit(1);
        }
        let cert = jq_pipe(&resp, &["-r",".result.certificate"]);
        let id = jq_pipe(&resp, &["-r",".result.id"]);
        let _ = fs::write(&crt_file, cert.trim_end_matches('\n'));
        let _ = fs::write(&cid_file, id.trim_end_matches('\n'));
        let _ = Command::new("chmod").args(["600",&crt_file,&cid_file]).status();
        println!("{}", jq_pipe(&resp, &["-c",".result | {id, status, expires_on, common_name}"]));
    } else {
        println!("== Using existing certificate in {} ==", crt_file);
    }

    // 3. p12
    if !std::path::Path::new(&pass_file).exists() || fs::metadata(&pass_file).map(|m| m.len()).unwrap_or(0) == 0 {
        let out = Command::new("bash").arg("-c").arg(format!("openssl rand -base64 24 | tr -d '/+=\\\\n' | head -c 20 > '{}'", pass_file)).status();
        let _ = out;
        let _ = Command::new("chmod").args(["600",&pass_file]).status();
    }
    let _ = Command::new("openssl").args(["pkcs12","-export",
        "-inkey",&key_file,"-in",&crt_file,"-name","HA-App-mTLS",
        "-certpbe","AES-256-CBC","-keypbe","AES-256-CBC","-macalg","sha256",
        "-passout",&format!("file:{}", pass_file),"-out",&p12_file]).status();
    let _ = Command::new("chmod").args(["600",&p12_file]).status();
    let _ = Command::new("openssl").args(["pkcs12","-info","-noout","-in",&p12_file,"-passin",&format!("file:{}", pass_file)]).status();
    println!("== Built verified Android PKCS#12: {} ==", p12_file);

    // 4. hostname association
    println!("== Enabling mTLS Hostname Association for {} ==", host);
    let cur_hosts = Command::new("curl").args(["-sS","-H",&format!("Authorization: Bearer {}", cf_tok),
        &format!("https://api.cloudflare.com/client/v4/zones/{}/certificate_authorities/hostname_associations", zone_id)])
        .output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let assoc_body = jq_pipe(&cur_hosts, &["-c","--arg","h",host,"{hostnames: (((.result.hostnames // []) + [$h]) | unique)}"]);
    let assoc_resp = Command::new("curl").args(["-sS","-X","PUT",
        &format!("https://api.cloudflare.com/client/v4/zones/{}/certificate_authorities/hostname_associations", zone_id),
        "-H",&format!("Authorization: Bearer {}", cf_tok),
        "-H","Content-Type: application/json","--data",&assoc_body])
        .output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    println!("{}", jq_pipe(&assoc_resp, &["-c","{success, errors, hostnames: .result.hostnames}"]));
    let assoc_success = jq_pipe(&assoc_resp, &["-r",".success"]);
    if assoc_success.trim() != "true" {
        eprintln!("FAIL: hostname_associations failed; aborting before DNS/Tunnel exposure");
        std::process::exit(1);
    }

    // 5. WAF
    println!("== Updating WAF Custom Ruleset ==");
    let waf_body = r#"{"rules":[{"action":"block","description":"Require mTLS client certificate for ha-app","enabled":true,"expression":"(http.host eq \"ha-app.serpent.pp.ua\" and not cf.tls_client_auth.cert_verified)"},{"action":"skip","action_parameters":{"products":["bic"]},"description":"Skip BIC for machine-to-machine endpoints","enabled":true,"logging":{"enabled":true},"expression":"(http.host eq \"mcp.serpent.pp.ua\" or http.host eq \"memory-gw.serpent.pp.ua\" or http.host eq \"memory-mcp.serpent.pp.ua\" or http.host eq \"jarvis-gw.serpent.pp.ua\" or http.host eq \"jarvis-mcp.serpent.pp.ua\" or http.host eq \"ha-api.serpent.pp.ua\" or http.host eq \"ha-app.serpent.pp.ua\" or http.host eq \"muse-relay.serpent.pp.ua\" or http.host eq \"pc-gw.serpent.pp.ua\" or http.host eq \"pc-bridge.serpent.pp.ua\" or http.host eq \"ssh.serpent.pp.ua\")"}]}"#;
    let waf_resp = Command::new("curl").args(["-sS","-X","PUT",
        &format!("https://api.cloudflare.com/client/v4/zones/{}/rulesets/phases/http_request_firewall_custom/entrypoint", zone_id),
        "-H",&format!("Authorization: Bearer {}", cf_tok),
        "-H","Content-Type: application/json","--data",waf_body])
        .output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    println!("{}", jq_pipe(&waf_resp, &["-c","{success, errors, rules: [.result.rules[]? | {id, description, action, enabled}]}"]));
    let waf_success = jq_pipe(&waf_resp, &["-r",".success"]);
    if waf_success.trim() != "true" {
        eprintln!("FAIL: WAF ruleset update failed; aborting before DNS/Tunnel exposure");
        std::process::exit(1);
    }

    // 6. tunnel ingress + dns
    println!("== Configuring Tunnel ingress and DNS CNAME ==");
    let _ = Command::new("bash").arg(&cf_api).args(["ingress-add",&tunnel_id,host,target,"--apply"]).status();
    let dns_out = Command::new("bash").arg(&cf_api).arg("dns").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    if !dns_out.contains(&format!("CNAME  {}", host)) && !dns_out.contains(&format!("CNAME\t{}", host)) && !dns_out.contains(&format!("CNAME {}", host)) {
        // try looser check
        if !dns_out.lines().any(|l| l.contains("CNAME") && l.contains(host)) {
            let _ = Command::new("bash").arg(&cf_api).args(["dns-add",sub,&format!("{}.cfargotunnel.com", tunnel_id),"--apply"]).status();
        } else {
            println!("DNS CNAME already exists: {}", host);
        }
    } else {
        println!("DNS CNAME already exists: {}", host);
    }

    // 7. e2e
    println!("== Waiting 8s for edge propagation ==");
    std::thread::sleep(std::time::Duration::from_secs(8));
    let no_cert = Command::new("curl").args(["-sS","--max-time","15","-o","/dev/null","-w","%{http_code}",&format!("https://{}/", host)])
        .output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let with_cert = Command::new("curl").args(["-sS","--max-time","15","--cert",&crt_file,"--key",&key_file,"-o","/dev/null","-w","%{http_code}",&format!("https://{}/", host)])
        .output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    println!("Live check: without_cert={} (expect 403), with_cert={} (expect 200)", no_cert, with_cert);
    if no_cert != "403" { eprintln!("FAIL: expected 403 without cert"); std::process::exit(1); }
    if with_cert != "200" { eprintln!("FAIL: expected 200 with cert"); std::process::exit(1); }
    println!("DONE: https://{} mTLS verified.", host);
}