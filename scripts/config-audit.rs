#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// 横断的な設定監査（読み取り専用）。各システムの設定を 1 コマンドで棚卸しする。
// 秘密の値は出力しない（キー名・フラグ・件数のみ）。
// 元: config-audit.sh

use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

fn run_stdout(cmd: &str, args: &[&str]) -> String {
    match Command::new(cmd).args(args).stderr(Stdio::null()).output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).into_owned(),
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

fn capture(cmd: &str, args: &[&str]) -> (bool, String, String) {
    match Command::new(cmd).args(args).output() {
        Ok(out) => (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ),
        Err(err) => (false, String::new(), format!("{}\n", err)),
    }
}

fn jq(input: &str, args: &[&str]) -> String {
    match Command::new("jq")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(input.as_bytes());
            }
            match child.wait_with_output() {
                Ok(out) => String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string(),
                Err(_) => String::new(),
            }
        }
        Err(_) => String::new(),
    }
}

fn jq_file(path: &str, args: &[&str]) -> String {
    match fs::read_to_string(path) {
        Ok(text) => jq(&text, args),
        Err(_) => String::new(),
    }
}

fn date_is() -> String {
    run_stdout("date", &["-Is"]).trim().to_string()
}

fn last_line(text: &str) -> &str {
    text.lines().last().unwrap_or("")
}

fn count_newlines(text: &str) -> usize {
    text.matches('\n').count()
}

fn grep_count(path: &str, needle: &str) -> Option<usize> {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.lines().filter(|line| line.contains(needle)).count())
}

fn readable(path: &str) -> bool {
    fs::File::open(path).is_ok()
}

fn is_executable(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn dir_entry_count(path: &str) -> usize {
    fs::read_dir(path)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
                .count()
        })
        .unwrap_or(0)
}

struct Ctx {
    root: String,
    issues: i32,
}

impl Ctx {
    fn sec(&self, title: &str) {
        println!("\n## {}\n", title);
    }

    fn kv(&self, key: &str, value: &str) {
        println!("- {}: {}", key, value);
    }

    fn bad(&mut self, key: &str, value: &str) {
        println!("- **{}**: {}", key, value);
        self.issues += 1;
    }
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    if env::set_current_dir(&root).is_err() {
        std::process::exit(1);
    }
    let mut ctx = Ctx { root: root.clone(), issues: 0 };

    // systemd の timer は root で動くため、ユーザー側の設定は $HOME ではなく実ユーザーの
    // ホームを参照する（root 実行時のみ切り替える）。
    let mut uhome = home.clone();
    if run_stdout("id", &["-u"]).trim() == "0" {
        let sudo_user = env::var("SUDO_USER").unwrap_or_default();
        let user = env::var("USER").unwrap_or_default();
        if !sudo_user.is_empty() && Path::new(&format!("/home/{}", sudo_user)).is_dir() {
            uhome = format!("/home/{}", sudo_user);
        } else if Path::new(&format!("/home/{}", user)).is_dir() {
            uhome = format!("/home/{}", user);
        }
    }

    print!("# 設定監査レポート\n\n生成: {}\n", date_is());

    // ------------------------------------------------------------------ Pocket ID
    ctx.sec("Pocket ID");
    let pocket = format!("{}/scripts/pocket-id-api.sh", ctx.root);
    let (ok, stdout, stderr) = capture(&pocket, &["verify"]);
    let combined = format!("{}{}", stdout, stderr);
    let _ = fs::write("/tmp/ca.pid", &combined);
    if ok {
        ctx.kv("API", combined.trim_end());
        let clients = run_stdout(&pocket, &["client-audit"]);
        ctx.kv("clients", last_line(&clients));
        let keys = run_stdout(&pocket, &["api-keys"]);
        ctx.kv("api keys", &count_newlines(&keys).to_string());
    } else {
        ctx.bad("Pocket ID API", last_line(&combined));
    }
    let _ = fs::remove_file("/tmp/ca.pid");

    if run_ok("docker", &["inspect", "dsh-passkey-register-pocket-id"]) {
        let envs = run_stdout(
            "docker",
            &["inspect", "-f", "{{range .Config.Env}}{{println .}}{{end}}", "dsh-passkey-register-pocket-id"],
        );
        ctx.kv("TRUST_PROXY", &env_value(&envs, "TRUST_PROXY"));
        ctx.kv("signups", &env_value(&envs, "ALLOW_USER_SIGNUPS"));
        ctx.kv("synced passkeys", &env_value(&envs, "WEBAUTHN_ALLOW_SYNCED_PASSKEYS"));
        ctx.kv("audit retention (days)", &env_value(&envs, "AUDIT_LOG_RETENTION_DAYS"));
    } else {
        ctx.bad("Pocket ID container", "not running");
    }

    // ----------------------------------------------------------------- Cloudflare
    ctx.sec("Cloudflare");
    let cf = format!("{}/scripts/cf-api.sh", ctx.root);
    let (ok, stdout, stderr) = capture(&cf, &["verify"]);
    let combined = format!("{}{}", stdout, stderr);
    let _ = fs::write("/tmp/ca.cf", &combined);
    if ok {
        ctx.kv("token", combined.trim_end());
        let tunnels = run_stdout(&cf, &["tunnels"]);
        let tid = tunnels
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        if !tid.is_empty() {
            ctx.kv("tunnel", &tid);
            let ingress = run_stdout(&cf, &["ingress", &tid]);
            ctx.kv("ingress", &format!("{} rules", count_newlines(&ingress)));
            for line in ingress.lines() {
                println!("  - {}", line);
            }
        } else {
            ctx.bad("Cloudflare tunnel", "not listed");
        }
        let dns = run_stdout(&cf, &["dns"]);
        ctx.kv("dns records", &count_newlines(&dns).to_string());
        ctx.kv("capabilities", "各 API の可否");
        for line in run_stdout(&cf, &["capabilities"]).lines() {
            println!("  - {}", line);
        }
    } else {
        ctx.bad("Cloudflare token", last_line(&combined));
    }
    let _ = fs::remove_file("/tmp/ca.cf");

    // -------------------------------------------------- ゲート（Caddy / oauth2-proxy）
    ctx.sec("ゲート（Caddy / oauth2-proxy）");
    let gate_reload = format!("{}/scripts/gate-reload.sh", ctx.root);
    let (ok, stdout, stderr) = capture(&gate_reload, &["--check"]);
    let combined = format!("{}{}", stdout, stderr);
    let _ = fs::write("/tmp/ca.gate", &combined);
    if ok {
        ctx.kv("Caddy", "設定有効・reload 可能");
    } else {
        ctx.bad("Caddy", last_line(&combined));
    }
    let _ = fs::remove_file("/tmp/ca.gate");

    for container in [
        "dsh-passkey-login-caddy",
        "dsh-passkey-trial-oauth2-proxy-agent-1",
        "dsh-passkey-trial-oauth2-proxy-code-1",
        "dsh-passkey-trial-oauth2-proxy-ha-1",
    ] {
        let state = run_stdout("docker", &["inspect", "-f", "{{.State.Status}}", container]);
        let state = state.trim();
        let state = if state.is_empty() { "missing" } else { state };
        ctx.kv(container, state);
        if state != "running" {
            ctx.bad(container, state);
        }
    }
    let args = run_stdout(
        "docker",
        &[
            "inspect",
            "-f",
            "{{range .Config.Cmd}}{{println .}}{{end}}",
            "dsh-passkey-trial-oauth2-proxy-agent-1",
        ],
    );
    ctx.kv(
        "oauth2 cookie",
        &format!(
            "{} / {} / samesite={}",
            env_value(&args, "--cookie-name"),
            env_value(&args, "--cookie-expire"),
            env_value(&args, "--cookie-samesite")
        ),
    );

    // ------------------------------------------------------------- Home Assistant
    ctx.sec("Home Assistant");
    if run_ok("docker", &["inspect", "homeassistant"]) {
        let version = run_stdout("docker", &["exec", "homeassistant", "cat", "/config/.HA_VERSION"]);
        ctx.kv("version", version.trim_end_matches('\n'));
        let http = run_stdout("docker", &["exec", "homeassistant", "sh", "-c", "cat /config/.storage/http"]);
        ctx.kv(
            "use_x_forwarded_for",
            &jq(&http, &["-r", ".data.stable.use_x_forwarded_for // \"unset\""]),
        );
        ctx.kv("trusted_proxies", &jq(&http, &["-c", ".data.stable.trusted_proxies // []"]));
        ctx.kv(
            "ip_ban / threshold",
            &jq(
                &http,
                &["-r", "\"\\(.data.stable.ip_ban_enabled) / \\(.data.stable.login_attempts_threshold)\""],
            ),
        );
        let entries = run_stdout(
            "docker",
            &["exec", "homeassistant", "sh", "-c", "cat /config/.storage/core.config_entries"],
        );
        ctx.kv("integrations", &jq(&entries, &["-r", ".data.entries | length"]));
        ctx.kv(
            "disabled integrations",
            &jq(&entries, &["-r", "[.data.entries[] | select(.disabled_by != null)] | length"]),
        );
        let domains = jq(&entries, &["-r", "[.data.entries[].domain] | unique | join(\",\")"]);
        let domains: String = domains.chars().take(140).collect();
        ctx.kv("domains", &domains);
        let auth = run_stdout("docker", &["exec", "homeassistant", "sh", "-c", "cat /config/.storage/auth"]);
        ctx.kv("users", &jq(&auth, &["-r", ".data.users | length"]));
        ctx.kv("refresh tokens", &jq(&auth, &["-r", ".data.refresh_tokens | length"]));

        let token_path = format!("{}/.config/homeassistant/muse-token", uhome);
        if readable(&token_path) {
            let token = fs::read_to_string(&token_path).unwrap_or_default().replace('\n', "");
            let code = curl_code(&[
                "-s",
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
                "--max-time",
                "5",
                "-H",
                &format!("Authorization: Bearer {}", token),
                "http://127.0.0.1:8123/api/",
            ]);
            ctx.kv("API token (muse)", &format!("configured (HTTP {})", code));
        } else {
            ctx.kv("API token (muse)", "not configured");
        }
        let relay_path = format!("{}/.config/homeassistant/muse-relay.env", uhome);
        if readable(&relay_path) {
            let relay = fs::read_to_string(&relay_path).unwrap_or_default();
            let relay_token = relay
                .lines()
                .find_map(|line| line.strip_prefix("RELAY_TOKEN="))
                .unwrap_or("");
            let code = curl_code(&[
                "-s",
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
                "--max-time",
                "8",
                "-H",
                &format!("Authorization: Bearer {}", relay_token),
                "https://muse-relay.serpent.pp.ua/api/",
            ]);
            ctx.kv("relay (muse)", &format!("configured (HTTP {})", code));
        } else {
            ctx.kv("relay (muse)", "not configured");
        }
        let stats_script = format!("{}/scripts/muse-relay-stats.sh", ctx.root);
        let stats = Command::new(&stats_script)
            .env("HOME", &uhome)
            .stderr(Stdio::null())
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();
        if !stats.trim().is_empty() {
            ctx.kv("relay 24h", stats.trim_end());
        }
    } else {
        ctx.bad("Home Assistant", "not running");
    }

    // -------------------------------------------------------- AI ハーネス（MCP）
    ctx.sec("AI ハーネス（MCP）");
    let mcp_config = format!("{}/.gemini/config/mcp_config.json", uhome);
    if readable(&mcp_config) {
        ctx.kv("Antigravity MCP", &jq_file(&mcp_config, &["-r", ".mcpServers | length"]));
        ctx.kv(
            "Antigravity skills",
            &dir_entry_count(&format!("{}/.gemini/config/skills", uhome)).to_string(),
        );
    } else {
        ctx.bad("Antigravity", "not configured");
    }
    let agy = format!("{}/.local/bin/agy", uhome);
    if is_executable(&agy) {
        let version = run_stdout("timeout", &["5", &agy, "--version"]);
        ctx.kv("Antigravity CLI", version.lines().next().unwrap_or(""));
    } else {
        ctx.kv("Antigravity CLI", "not installed");
    }
    ctx.kv(
        "opencode MCP",
        &grep_count_display(&format!("{}/.config/opencode/opencode.jsonc", uhome), "\"type\": \"remote\"", "\"type\": \"local\""),
    );
    ctx.kv(
        "DSH MCP clients",
        &grep_count_display(&format!("{}/.dsh/cordis.patch.yml", uhome), "dsh-mcp-client", ""),
    );
    ctx.kv(
        "Antigravity launcher",
        &grep_count_display("/usr/local/bin/antigravity", "ozone-platform=x11", ""),
    );

    // -------------------------------------------------------------------- コンテナ
    ctx.sec("コンテナ");
    for line in run_stdout("docker", &["ps", "--format", "{{.Names}}\t{{.Status}}"]).lines() {
        println!("  - {}", line);
    }

    // ------------------------------------------------------- sudo / pocketid-sudo
    ctx.sec("sudo / pocketid-sudo");
    let helper = "/usr/local/sbin/dsh-root-helper";
    let sua = run_stdout("sudo", &["-n", helper, "sudoers-audit"]);
    if !sua.is_empty() {
        let nopasswd = sua.lines().filter(|line| line.contains("NOPASSWD")).count();
        ctx.kv("sudoers", &format!("{} NOPASSWD lines", nopasswd));
        for line in sua.lines().filter(|line| line.contains("NOPASSWD")).take(10) {
            println!("  - {}", line);
        }
    } else {
        ctx.bad("sudoers", "helper sudoers-audit unavailable");
    }
    let psa = run_stdout("sudo", &["-n", helper, "pocketid-sudo-audit"]);
    ctx.kv("pocketid-sudo", &psa.replace('\n', " "));

    // ------------------------------------------------------------- systemd / ホスト
    ctx.sec("systemd / ホスト");
    let failed = count_newlines(&run_stdout("systemctl", &["--failed", "--no-legend"]));
    ctx.kv("failed system units", &failed.to_string());
    if failed != 0 {
        ctx.bad("failed units", &failed.to_string());
    }
    let timers = run_stdout("systemctl", &["--user", "list-timers", "--all", "--no-pager"])
        .lines()
        .filter(|line| line.contains("dsh-"))
        .count();
    ctx.kv("dsh timers", &timers.to_string());
    ctx.kv("kernel", run_stdout("uname", &["-r"]).trim());
    ctx.kv("uptime", run_stdout("uptime", &["-p"]).trim());
    let df = run_stdout("df", &["-h", "/"]);
    let disk = df
        .lines()
        .nth(1)
        .map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            format!(
                "{} free ({} used)",
                fields.get(3).copied().unwrap_or("?"),
                fields.get(4).copied().unwrap_or("?")
            )
        })
        .unwrap_or_default();
    ctx.kv("root fs", &disk);
    let ufw = run_stdout("sudo", &["-n", helper, "ufw-status"]);
    let ufw_state = ufw.lines().find(|line| line.contains("状態")).unwrap_or("unavailable");
    ctx.kv("ufw", ufw_state);
    ctx.kv("ufw rules", &ufw.lines().filter(|line| line.starts_with("[ ")).count().to_string());
    let ssh_config = fs::read_to_string("/etc/ssh/sshd_config").unwrap_or_default();
    let ssh_lines: Vec<&str> = ssh_config
        .lines()
        .filter(|line| {
            line.starts_with("PermitRootLogin")
                || line.starts_with("PasswordAuthentication")
                || line.starts_with("PubkeyAuthentication")
        })
        .collect();
    let ssh = if ssh_lines.is_empty() {
        "既定（明示設定なし）".to_string()
    } else {
        format!("{} ", ssh_lines.join(" "))
    };
    ctx.kv("sshd", &ssh);

    // ------------------------------------------------- 監査できない設定（ギャップ）
    ctx.sec("監査できない設定（ギャップ）");
    ctx.kv("HA のエンティティ状態 / API", "長期トークン未発行（設定は .storage から読める）");

    let verdict = if ctx.issues == 0 { "OK" } else { "ATTENTION" };
    println!("\n== 結果: {} (issues={}) ==", verdict, ctx.issues);
}

/// `sed -n 's/^KEY=//p'` 相当（最初の一致）。
fn env_value(text: &str, key: &str) -> String {
    let prefix = format!("{}=", key);
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(&prefix) {
            return rest.to_string();
        }
    }
    String::new()
}

fn curl_code(args: &[&str]) -> String {
    run_stdout("curl", args).trim().to_string()
}

/// `grep -c` 相当。ファイルが読めない場合は空文字（元の挙動）。
fn grep_count_display(path: &str, needle: &str, needle2: &str) -> String {
    match grep_count(path, needle) {
        Some(count) => {
            let extra = if needle2.is_empty() { 0 } else { grep_count(path, needle2).unwrap_or(0) };
            (count + extra).to_string()
        }
        None => String::new(),
    }
}
