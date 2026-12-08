#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// ゲートの死活監視。異常時のみ systemd unit で復旧する。正常時は何もしない。
// 元: watchdog.sh

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn run_stdout(cmd: &str, args: &[&str]) -> String {
    match Command::new(cmd).args(args).output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    }
}

fn run_ok(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn append_bytes(path: &str, bytes: &[u8]) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(bytes);
    }
}

fn append_text(path: &str, text: &str) {
    append_bytes(path, text.as_bytes());
}

/// stdout+stderr をログへ追記し、終了コードを返す（元: `cmd >>log 2>&1`）。
fn run_to_log(cmd: &str, args: &[&str], log: &str) -> bool {
    match Command::new(cmd).args(args).output() {
        Ok(out) => {
            append_bytes(log, &out.stdout);
            append_bytes(log, &out.stderr);
            out.status.success()
        }
        Err(err) => {
            append_text(log, &format!("{}\n", err));
            false
        }
    }
}

/// stderr だけをログへ追記し、stdout はそのまま出して終了コードを返す（元: `cmd 2>>log`）。
fn run_stderr_to_log(cmd: &str, args: &[&str], log: &str) -> bool {
    match Command::new(cmd).args(args).output() {
        Ok(out) => {
            append_bytes(log, &out.stderr);
            print!("{}", String::from_utf8_lossy(&out.stdout));
            out.status.success()
        }
        Err(err) => {
            append_text(log, &format!("{}\n", err));
            false
        }
    }
}

fn date_is() -> String {
    run_stdout("date", &["-Is"]).trim().to_string()
}

fn is_executable(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// site.env の `KEY=value` を読む（shell の source 相当の最小実装）。
fn site_value(path: &str, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let mut found = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                let v = v.trim();
                let v = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v);
                let v = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).unwrap_or(v);
                found = Some(v.to_string());
            }
        }
    }
    found
}

fn log_line(log: &str, text: &str) {
    // ログが大きくなりすぎたら世代ローテーション（最大512KB、.1〜.5 を保持）
    if let Ok(meta) = fs::metadata(log) {
        if meta.len() > 524288 {
            for i in [4, 3, 2, 1] {
                let older = format!("{}.{}", log, i);
                if Path::new(&older).exists() {
                    let _ = fs::rename(&older, format!("{}.{}", log, i + 1));
                }
            }
            let _ = fs::rename(log, format!("{}.1", log));
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(file, "{} {}", date_is(), text);
    }
}

fn code(url: &str) -> String {
    run_stdout(
        "curl",
        &["-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "3", url],
    )
    .trim()
    .to_string()
}

/// Host検査を通過する必要がある入口向け（Hostを明示）
fn code_host(url: &str, host: &str) -> String {
    run_stdout(
        "curl",
        &["-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "3", "-H", &format!("Host: {}", host), url],
    )
    .trim()
    .to_string()
}

/// JSON の `"key": <数値>` を読む（元の python ワンライナーの最小代替）。
fn json_number_field(text: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{}\"", key);
    let idx = text.find(&needle)?;
    let rest = &text[idx + needle.len()..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E'))
        .unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok()
}

// トンネルの現在接続数（3 回まで試す）
fn tunnel_up() -> bool {
    for _ in 0..3 {
        let body = run_stdout("curl", &["-q", "--noproxy", "*", "-s", "--max-time", "3", "http://127.0.0.1:20242/ready"]);
        let ready = json_number_field(&body, "readyConnections").unwrap_or(-1.0);
        if ready >= 1.0 {
            return true;
        }
        thread::sleep(Duration::from_secs(2));
    }
    false
}

fn healthy(public_host: &str, search_host: &str) -> bool {
    code("http://127.0.0.1:14181/ping") == "200"
        && code("http://127.0.0.1:14111/.well-known/openid-configuration") == "200"
        // 入口 Caddy / ゲート Caddy 自身の待受（loopback 専用の監視用パス）
        && code("http://127.0.0.1:14490/__health") == "200"
        && code("http://127.0.0.1:14491/__health") == "200"
        && code_host("http://127.0.0.1:14445/", public_host) == "302"
        // search（RustXNG）も同じ入口から 302（未認証→sign_in）を返すこと。
        && code_host("http://127.0.0.1:14445/", search_host) == "302"
        && code("http://127.0.0.1:29484/config") == "200"
        // DSH answers 401 without a launch token; any HTTP status proves it listens.
        && code("http://127.0.0.1:3081/") != "000"
}

// 状態判定: OK / DOWN（接続拒否）/ HANG（接続したが応答なし）/ BAD(状態コード)
fn state(url: &str, expect: &str, budget: &str, header: &str) -> String {
    let mut args: Vec<&str> = vec![
        "-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code} %{time_connect}", "--max-time", budget,
    ];
    if !header.is_empty() {
        args.push("-H");
        args.push(header);
    }
    args.push(url);
    let out = run_stdout("curl", &args);
    let fields: Vec<&str> = out.split_whitespace().collect();
    let code = fields.first().copied().unwrap_or("");
    let code = if code.is_empty() { "000" } else { code };
    let connect = fields.get(1).copied().unwrap_or("0");

    if code == "000" {
        if connect.parse::<f64>().unwrap_or(0.0) > 0.0 {
            return "HANG".to_string();
        }
        return "DOWN".to_string();
    }
    match expect {
        "any" => "OK".to_string(),
        "2xx3xx" => {
            if code.len() == 3 && (code.starts_with('2') || code.starts_with('3')) {
                "OK".to_string()
            } else {
                format!("BAD({})", code)
            }
        }
        _ => {
            if code == expect {
                "OK".to_string()
            } else {
                format!("BAD({})", code)
            }
        }
    }
}

fn restart_container(name: &str, label: &str, log: &str, restarted: &mut Vec<String>) {
    if run_ok("docker", &["restart", name]) {
        log_line(log, &format!("restart: {} ({})", name, label));
        restarted.push(label.to_string());
    } else {
        log_line(log, &format!("restart FAILED: {} ({})", name, label));
    }
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let log = format!("{}/docs/watchdog.log", root);

    // ホスト名は site.env を正とする（無ければ既定値）
    let site = format!("{}/site.env", root);
    let public_host = site_value(&site, "PUBLIC_HOST")
        .or_else(|| env::var("PUBLIC_HOST").ok())
        .unwrap_or_else(|| "app.serpent.pp.ua".to_string());
    let search_host = site_value(&site, "SEARCH_HOST")
        .or_else(|| env::var("SEARCH_HOST").ok())
        .unwrap_or_else(|| "search.serpent.pp.ua".to_string());

    // DSH agentrouter (:3081) は認証前の 302 では死活を判定できないため直接確認する
    let agent_upstream = code("http://127.0.0.1:3081/");
    if agent_upstream == "000" {
        log_line(&log, "agentrouter :3081 down; restarting user unit");
        env::set_var("XDG_RUNTIME_DIR", "/run/user/1000");
        env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus");
        if run_to_log("systemctl", &["--user", "restart", "dsh-web-agentrouter"], &log) {
            log_line(&log, "agentrouter restart requested");
        } else {
            log_line(&log, "agentrouter restart FAILED");
        }
    }

    if healthy(&public_host, &search_host) && tunnel_up() {
        return;
    }

    // トンネルだけが落ちている場合は cloudflared を復旧し、ゲートは触らない
    if healthy(&public_host, &search_host) && !tunnel_up() {
        let ready = run_stdout("curl", &["-q", "--noproxy", "*", "-s", "--max-time", "3", "http://127.0.0.1:20242/ready"]);
        log_line(&log, &format!("UNHEALTHY tunnel: ready={}", ready.trim_end()));
        env::set_var("XDG_RUNTIME_DIR", "/run/user/1000");
        env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus");
        let _ = run_stderr_to_log("systemctl", &["--user", "reset-failed", "cloudflared"], &log);
        if run_stderr_to_log("systemctl", &["--user", "restart", "cloudflared"], &log) {
            log_line(&log, "recovery: cloudflared restarted");
        } else {
            log_line(&log, "recovery: cloudflared restart FAILED");
        }
        for i in 1..=20 {
            thread::sleep(Duration::from_secs(1));
            if tunnel_up() {
                log_line(&log, &format!("tunnel recovered in {}s", i));
                std::process::exit(0);
            }
        }
        log_line(&log, "tunnel recovery FAILED after 20s");
        std::process::exit(1);
    }

    // 稼働中でも応答しないコンポーネントは、影響の小さい単位で再起動する
    env::set_var("XDG_RUNTIME_DIR", "/run/user/1000");
    env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus");

    let entry = state("http://127.0.0.1:14490/__health", "200", "2", "");
    let gate = state("http://127.0.0.1:14491/__health", "200", "2", "");
    let oauth_agent = state("http://127.0.0.1:14181/ping", "200", "2", "");
    let oauth_code = state("http://127.0.0.1:14183/ping", "200", "2", "");
    let idp = state("http://127.0.0.1:14111/.well-known/openid-configuration", "200", "3", "");
    let app = state("http://127.0.0.1:14445/", "302", "3", &format!("Host: {}", public_host));
    // 302 はゲート手前で返るため、RustXNG 自体は上流の /config で判定する。
    let search = state("http://127.0.0.1:29484/config", "200", "3", "");
    let oc = state("http://127.0.0.1:49374/", "2xx3xx", "8", "");

    log_line(
        &log,
        &format!(
            "UNHEALTHY detected: entry={} gate={} oauth2-agent={} oauth2-code={} idp={} app={} search={} dsh={} opencode={}",
            entry, gate, oauth_agent, oauth_code, idp, app, search, agent_upstream, oc
        ),
    );

    // opencode は自動再起動しない（実行中のセッションが切れる）。通知のみ。
    let notify = format!("{}/.local/bin/dsh-notify.sh", home);
    if oc != "OK" && is_executable(&notify) {
        let _ = Command::new(&notify)
            .arg(format!("DSH opencode {}", oc))
            .arg("high")
            .arg(":49374 が応答しません（自動再起動はしません）。必要なら手動で再起動してください。")
            .status();
    }

    let mut restarted: Vec<String> = Vec::new();
    if entry != "OK" {
        // 入口が落ちていれば個別復旧は無意味。下のスタック再起動へ回す。
        log_line(&log, &format!("entry caddy {}; skipping targeted restarts", entry));
    } else {
        if gate != "OK" {
            restart_container("dsh-passkey-trial-caddy-1", &format!("gate:{}", gate), &log, &mut restarted);
        }
        if oauth_agent != "OK" {
            restart_container(
                "dsh-passkey-trial-oauth2-proxy-agent-1",
                &format!("oauth2-agent:{}", oauth_agent),
                &log,
                &mut restarted,
            );
        }
        if oauth_code != "OK" {
            restart_container(
                "dsh-passkey-trial-oauth2-proxy-code-1",
                &format!("oauth2-code:{}", oauth_code),
                &log,
                &mut restarted,
            );
        }
        if idp != "OK" {
            restart_container("dsh-passkey-register-pocket-id", &format!("pocket-id:{}", idp), &log, &mut restarted);
        }
        if search != "OK" && run_to_log("systemctl", &["--user", "restart", "rustxng-search"], &log) {
            log_line(&log, "restart: rustxng-search");
            restarted.push("rustxng".to_string());
        }
        if agent_upstream == "000" && run_to_log("systemctl", &["--user", "restart", "dsh-web-agentrouter"], &log) {
            log_line(&log, "restart: dsh-web-agentrouter");
            restarted.push("dsh".to_string());
        }
    }

    if !restarted.is_empty() {
        for i in 1..=20 {
            thread::sleep(Duration::from_secs(1));
            if healthy(&public_host, &search_host) {
                log_line(&log, &format!("recovered in {}s (targeted: {})", i, restarted.join(" ")));
                std::process::exit(0);
            }
        }
        log_line(
            &log,
            &format!("targeted restart did not recover ({}); escalating", restarted.join(" ")),
        );
    }

    // システムunit移行後はhelper経由、未移行ならuser unit
    if run_ok("sudo", &["-n", "/usr/local/sbin/dsh-root-helper", "restart-stack"]) {
        log_line(&log, "recovery: system unit restart (helper)");
    } else if run_stderr_to_log("systemctl", &["--user", "restart", "dsh-passkey-stack.service"], &log) {
        log_line(&log, "recovery: user unit restart");
    } else {
        log_line(&log, "recovery: unit restart FAILED");
    }

    let deadline = Instant::now() + Duration::from_secs(90);
    for i in 1..=30 {
        if Instant::now() >= deadline {
            break;
        }
        if healthy(&public_host, &search_host) {
            log_line(&log, &format!("recovered in {}s", i));
            std::process::exit(0);
        }
        thread::sleep(Duration::from_secs(1));
    }
    log_line(&log, "recovery FAILED after 30s");
    std::process::exit(1);
}
