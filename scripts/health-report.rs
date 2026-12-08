#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// 日常点検レポート。読み取りのみ。結果を docs/health.log に追記する。
// 元: health-report.sh

use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// 補助
// ---------------------------------------------------------------------------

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

fn date_is() -> String {
    run_stdout("date", &["-Is"]).trim().to_string()
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `date -d <spec> +%s` 相当（失敗時は 0）。
fn date_epoch(spec: &str) -> i64 {
    if spec.is_empty() {
        return 0;
    }
    run_stdout("date", &["-d", spec, "+%s"]).trim().parse().unwrap_or(0)
}

/// `date -d <spec> <format>` 相当。
fn date_format(spec: &str, format: &str) -> String {
    run_stdout("date", &["-d", spec, format]).trim().to_string()
}

fn read_or_empty(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// site.env の `KEY=value` を読む（shell の source 相当の最小実装）。
fn site_value(path: &str, key: &str) -> Option<String> {
    let text = read_or_empty(path);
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

fn curl_code(url: &str) -> String {
    run_stdout(
        "curl",
        &["-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "4", url],
    )
    .trim()
    .to_string()
}

fn curl_code_host(url: &str, host: &str) -> String {
    run_stdout(
        "curl",
        &[
            "-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "4", "-H",
            &format!("Host: {}", host), url,
        ],
    )
    .trim()
    .to_string()
}

fn curl_body(url: &str, max_time: &str) -> String {
    run_stdout("curl", &["-q", "--noproxy", "*", "-s", "--max-time", max_time, url])
}

fn file_mode(path: &str) -> String {
    fs::metadata(path)
        .map(|m| format!("{:o}", m.permissions().mode() & 0o7777))
        .unwrap_or_default()
}

fn file_mtime(path: &str) -> i64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn is_executable(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// 行頭の ISO 日時トークン（`^YYYY-MM-DDTHH:MM:SS...`）を取り出す。
fn leading_iso_token(line: &str) -> String {
    let bytes = line.as_bytes();
    if bytes.len() < 11 {
        return String::new();
    }
    let date_ok = bytes[0..4].iter().all(|b| b.is_ascii_digit())
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(|b| b.is_ascii_digit())
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(|b| b.is_ascii_digit())
        && bytes[10] == b'T';
    if !date_ok {
        return String::new();
    }
    line.split_whitespace().next().unwrap_or("").to_string()
}

fn starts_with_iso_date(line: &str) -> bool {
    !leading_iso_token(line).is_empty()
}

struct Report {
    text: String,
    warn: i32,
    fail: i32,
}

impl Report {
    fn new() -> Self {
        Report { text: String::new(), warn: 0, fail: 0 }
    }

    fn push(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn line(&mut self, label: &str, value: &str) {
        self.push(&format!("  {:<42} {}", label, value));
    }

    fn ok(&mut self, label: &str, detail: &str) {
        self.line(label, &format!("OK ({})", detail));
    }

    fn wrn(&mut self, label: &str, detail: &str) {
        self.line(label, &format!("WARN ({})", detail));
        self.warn += 1;
    }

    fn ng(&mut self, label: &str, detail: &str) {
        self.line(label, &format!("FAIL ({})", detail));
        self.fail += 1;
    }
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let log = format!("{}/docs/health.log", root);
    // ホスト名は site.env を正とする（無ければ既定値）
    let site = format!("{}/site.env", root);
    let public_host = site_value(&site, "PUBLIC_HOST")
        .or_else(|| env::var("PUBLIC_HOST").ok())
        .unwrap_or_else(|| "app.serpent.pp.ua".to_string());
    let id_host = site_value(&site, "ID_HOST")
        .or_else(|| env::var("ID_HOST").ok())
        .unwrap_or_else(|| "id.serpent.pp.ua".to_string());
    let search_host = site_value(&site, "SEARCH_HOST")
        .or_else(|| env::var("SEARCH_HOST").ok())
        .unwrap_or_else(|| "search.serpent.pp.ua".to_string());
    let code_host = site_value(&site, "CODE_HOST")
        .or_else(|| env::var("CODE_HOST").ok())
        .unwrap_or_else(|| "code.serpent.pp.ua".to_string());

    let helper = "/usr/local/sbin/dsh-root-helper";
    let mut r = Report::new();

    r.push(&format!("\n===== {} =====", date_is()));

    // ------------------------------------------------------------------ ゲート
    for port in ["14181"] {
        let c = curl_code(&format!("http://127.0.0.1:{}/ping", port));
        if c == "200" {
            r.ok(&format!("gate ping :{}", port), &c);
        } else {
            r.ng(&format!("gate ping :{}", port), &c);
        }
    }

    // ------------------------------------------------------------------ 入口
    let pairs = [
        (format!("https://{}/", public_host), "302".to_string()),
        (format!("https://{}/", search_host), "302".to_string()),
        (format!("https://{}/.well-known/openid-configuration", id_host), "200".to_string()),
    ];
    for (url, want) in &pairs {
        let c = curl_code(url);
        let search_prefix = format!("https://{}/", search_host);
        let id_prefix = format!("https://{}", id_host);
        let public_prefix = format!("https://{}", public_host);
        let label = if url.starts_with(&search_prefix) {
            "search".to_string()
        } else if url.starts_with(&id_prefix) {
            format!("id {}", &url[id_prefix.len()..])
        } else {
            url[public_prefix.len()..].to_string()
        };
        if &c == want {
            r.ok(&format!("entry {}", label), &c);
        } else {
            r.ng(&format!("entry {}", url), &c);
        }
    }
    let c = curl_code_host("http://127.0.0.1:14443/setup", &id_host);
    if c == "404" {
        r.ok("setup blocked", &c);
    } else {
        r.wrn("setup status", &c);
    }

    // ------------------------------------------------------------- ホスト検証
    let host_pairs = [
        ("18889", public_host.as_str()),
        ("18891", search_host.as_str()),
        ("14443", id_host.as_str()),
        ("14445", public_host.as_str()),
        ("14446", code_host.as_str()),
    ];
    for (port, _host) in host_pairs {
        let c = curl_code_host(&format!("http://127.0.0.1:{}/", port), "attacker.invalid");
        if c == "400" {
            r.ok(&format!("host check :{}", port), &c);
        } else {
            r.ng(&format!("host check :{}", port), &c);
        }
    }

    // DSH 本体と opencode ゲート（未認証の 401/302 は正常）
    let c = curl_code("http://127.0.0.1:3081/");
    if c != "000" {
        r.ok("dsh :3081", &c);
    } else {
        r.ng("dsh :3081", &c);
    }
    // RustXNG（search.serpent.pp.ua の上流）
    let c = curl_code("http://127.0.0.1:29484/config");
    if c == "200" {
        r.ok("rustxng :29484", &c);
    } else {
        r.ng("rustxng :29484", &c);
    }

    // opencode 遮断
    if run_ok("sudo", &["-n", helper, "check-block"]) {
        r.ok("opencode tailnet block", "rule");
    } else {
        r.wrn("opencode tailnet block", "missing");
    }
    let ss_out = run_stdout("ss", &["-lntH", "( sport = :49374 )"]);
    if ss_out.contains("127.0.0.1:49374") {
        r.ok("opencode bind", "loopback");
    } else if !ss_out.contains(":49374") {
        r.ok("opencode bind", "stopped");
    } else {
        r.wrn("opencode bind", "not loopback");
    }

    // Serve
    let ready = curl_body("http://127.0.0.1:20242/ready", "3");
    let rc = jq(&ready, &["-r", ".readyConnections // -1"]);
    let rc_num: i64 = rc.trim().parse().unwrap_or(-1);
    if rc_num >= 1 {
        r.ok("tunnel ready connections", &rc);
    } else {
        r.ng("tunnel ready connections", if rc.is_empty() { "-1" } else { &rc });
    }

    // 証明書
    let cert = format!("{}/.dsh/certs/cert.pem", home);
    if Path::new(&cert).is_file() {
        let shown = run_stdout("openssl", &["x509", "-in", &cert, "-noout", "-enddate"]);
        let end = shown
            .lines()
            .find_map(|line| line.strip_prefix("notAfter="))
            .unwrap_or("")
            .to_string();
        let days = (date_epoch(&end) - now_epoch()) / 86400;
        if days > 30 {
            r.ok("tls cert expiry", &format!("{}d", days));
        } else {
            r.wrn("tls cert expiry", &format!("{}d", days));
        }
    } else {
        r.wrn("tls cert expiry", "missing");
    }

    // ディスク/メモリ
    let use_pct: Option<i64> = run_stdout("df", &["--output=pcent", "/"])
        .lines()
        .last()
        .map(|line| line.chars().filter(|c| c.is_ascii_digit()).collect::<String>())
        .and_then(|digits| digits.parse().ok());
    match use_pct {
        Some(pct) if pct < 90 => r.ok("root disk used", &format!("{}%", pct)),
        Some(pct) => r.wrn("root disk used", &format!("{}%", pct)),
        None => r.wrn("root disk used", "%"),
    }
    let mem_pct: Option<i64> = run_stdout("free", &[])
        .lines()
        .find(|line| line.starts_with("Mem:"))
        .and_then(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let total: f64 = fields.get(1)?.parse().ok()?;
            let used: f64 = fields.get(2)?.parse().ok()?;
            if total == 0.0 {
                None
            } else {
                Some((used / total * 100.0) as i64)
            }
        });
    match mem_pct {
        Some(mem) if mem < 90 => r.ok("memory used", &format!("{}%", mem)),
        Some(mem) => r.wrn("memory used", &format!("{}%", mem)),
        None => r.wrn("memory used", "%"),
    }

    // セッション一覧スナップショットのディスク使用量（4GB超で警告、5GB超で失敗）
    let snap = format!("{}/.dsh/storages/session_list_cache/snapshots", home);
    if Path::new(&snap).is_dir() {
        let mb: Option<i64> = run_stdout("du", &["-sm", &snap])
            .split_whitespace()
            .next()
            .and_then(|v| v.parse().ok());
        match mb {
            Some(v) if v >= 5120 => r.ng("session list snapshots", &format!("{}MB (5GB超過 - 保持件数/TTLを見直す)", v)),
            Some(v) if v >= 4096 => r.wrn("session list snapshots", &format!("{}MB (4GB超過)", v)),
            Some(v) => r.ok("session list snapshots", &format!("{}MB", v)),
            None => r.ok("session list snapshots", "?MB"),
        }
    } else {
        r.ok("session list snapshots", "none");
    }

    // バックアップ
    let blog = format!("{}/docs/backup-offsite.log", root);
    if Path::new(&blog).is_file() {
        // 最新の記録行で判定する（OK の探し直しはしない）
        let text = read_or_empty(&blog);
        let blast = text
            .lines()
            .filter(|line| starts_with_iso_date(line))
            .last()
            .unwrap_or("")
            .to_string();
        let bwhen = blast.split_whitespace().next().unwrap_or("").to_string();
        let ageh = (now_epoch() - date_epoch(if bwhen.is_empty() { "@0" } else { &bwhen })) / 3600;
        if blast.contains("FAIL") {
            let step = first_step(&blast);
            r.ng("last offsite backup", &format!("FAIL ({})", step));
        } else if bwhen.is_empty() {
            r.wrn("last offsite backup", "no record");
        } else if ageh <= 26 {
            r.ok("last offsite backup", &format!("{}h ago", ageh));
        } else if ageh <= 54 {
            r.wrn("last offsite backup", &format!("{}h ago", ageh));
        } else {
            r.ng("last offsite backup", &format!("{}h ago", ageh));
        }
    } else {
        r.wrn("last offsite backup", "no log");
    }

    // オフサイトバックアップの深部検証（週次verify-backup）
    let vlog = format!("{}/docs/backup-verify.log", root);
    if Path::new(&vlog).is_file() {
        let text = read_or_empty(&vlog);
        let vline = text
            .lines()
            .filter(|line| starts_with_iso_date(line) && (line.contains("PASS") || line.contains("FAIL")))
            .last()
            .unwrap_or("")
            .to_string();
        let vwhen = vline.split_whitespace().next().unwrap_or("").to_string();
        let vage = (now_epoch() - date_epoch(if vwhen.is_empty() { "@0" } else { &vwhen })) / 86400;
        if vline.contains("FAIL") {
            r.ng("backup verify", &format!("FAIL ({})", vwhen.chars().take(10).collect::<String>()));
        } else if vwhen.is_empty() {
            r.wrn("backup verify", "no record");
        } else if vage <= 8 {
            r.ok("backup verify", &format!("{} ({}d)", vwhen.chars().take(10).collect::<String>(), vage));
        } else {
            r.wrn("backup verify", &format!("{}d", vage));
        }
    } else {
        r.wrn("backup verify", "no log");
    }

    // Timeshift
    if run_ok("mountpoint", &["-q", "/mnt/timeshift"]) {
        let tu: Option<i64> = run_stdout("df", &["--output=pcent", "/mnt/timeshift"])
            .lines()
            .last()
            .map(|line| line.chars().filter(|c| c.is_ascii_digit()).collect::<String>())
            .and_then(|digits| digits.parse().ok());
        match tu {
            Some(v) if v < 90 => r.ok("timeshift disk used", &format!("{}%", v)),
            Some(v) => r.wrn("timeshift disk used", &format!("{}%", v)),
            None => r.wrn("timeshift disk used", "%"),
        }
        let latest = latest_snapshot("/mnt/timeshift/timeshift/snapshots");
        match latest {
            Some(snapshot) => {
                let mtime = file_mtime(&snapshot);
                let hd = date_format(&format!("@{}", mtime), "+%Y-%m-%d");
                let age = (now_epoch() - mtime) / 86400;
                if age <= 15 {
                    r.ok("timeshift snapshot", &format!("{} ({}d)", hd, age));
                } else {
                    r.wrn("timeshift snapshot", &format!("{} ({}d)", hd, age));
                }
            }
            None => r.wrn("timeshift snapshot", "none"),
        }
    } else {
        r.wrn("timeshift mount", "not mounted");
    }

    // 露出・認証の設定確認（読み取りのみ）
    let ufw_default = read_or_empty("/etc/default/ufw");
    if ufw_default.lines().any(|line| line.starts_with("DEFAULT_INPUT_POLICY=\"DROP\"")) {
        r.ok("ufw default policy", "DROP");
    } else {
        r.wrn("ufw default policy", "not DROP");
    }
    let mut ssh_pw_disabled = password_auth_disabled("/etc/ssh/sshd_config");
    if !ssh_pw_disabled {
        ssh_pw_disabled = recursive_password_auth_disabled(Path::new("/etc/ssh/sshd_config.d"));
    }
    if ssh_pw_disabled {
        r.ok("ssh password auth", "disabled");
    } else {
        r.wrn("ssh password auth", "not confirmed");
    }
    let ss_ha = run_stdout("ss", &["-lntH", "( sport = :8123 )"]);
    if ss_ha.contains("0.0.0.0:8123") {
        r.ok("homeassistant exposed", "lan (auth required)");
    } else {
        r.ok("homeassistant exposed", "not listening");
    }

    // ディスク健全性（smartdの未読セクター検知）
    // smartd repeats one message every ~30min, so count distinct device+count
    // pairs rather than raw lines, and name the device the log actually reports.
    let smartd = run_stdout("journalctl", &["-t", "smartd", "--since", "24 hours ago", "--no-pager", "-o", "cat"]);
    let mut sectors: Vec<String> = smartd
        .lines()
        .filter_map(parse_unreadable_sectors)
        .collect();
    sectors.sort();
    sectors.dedup();
    let sdc = sectors.join(",");
    if sdc.is_empty() {
        r.ok("disk pending sectors", "none");
    } else {
        r.wrn("disk pending sectors", &sdc);
    }

    // 起動時更新の成否（oneshotの失敗はfailed unitsに出ないため個別確認）
    let bus_raw = run_stdout(
        "systemctl",
        &["show", "system-all-update-boot.service", "-p", "ExecMainStatus", "--value"],
    );
    let bus_raw = bus_raw.trim();
    let bus: Option<i64> = bus_raw.parse().ok();
    if bus.map(|v| v != 0).unwrap_or(false) {
        let bstart = run_stdout(
            "systemctl",
            &["show", "system-all-update-boot.service", "-p", "ExecMainStartTimestamp", "--value"],
        );
        let bstart = bstart.trim();
        let bstamp = date_epoch(if bstart.is_empty() { "@0" } else { bstart });
        let boot_time = run_stdout("uptime", &["-s"]);
        let boots = date_epoch(if boot_time.trim().is_empty() { "1970-01-01" } else { boot_time.trim() });
        if bstamp > 0 && bstamp < boots {
            r.ok("boot update", "stale from previous boot");
        } else {
            r.wrn("boot update", &format!("failed (status={})", bus_raw));
        }
    } else {
        r.ok("boot update", "ok");
    }

    // 依存advisoryの月次結果
    let alog = format!("{}/docs/advisory-check.log", root);
    if Path::new(&alog).is_file() {
        let text = read_or_empty(&alog);
        let mut block: Vec<&str> = Vec::new();
        for line in text.lines() {
            if line.starts_with("== advisory check") {
                block.clear();
            }
            block.push(line);
        }
        let bad = block
            .iter()
            .filter(|line| line.contains("advisory=") && !line.contains("advisory=none"))
            .count();
        if text.contains("SKIP:") {
            r.wrn("advisory check", "SKIP (token 無し等)");
        } else if bad == 0 {
            r.ok("advisory check", "none");
        } else {
            r.ng("advisory check", &format!("{} non-none", bad));
        }
    } else {
        r.wrn("advisory check", "no log");
    }

    // watchdog の heartbeat（timer の最終発火が 10 分以内か）
    let wt = run_stdout(
        "systemctl",
        &["--user", "show", "-p", "LastTriggerUSec", "--value", "dsh-passkey-watchdog.timer"],
    );
    let wt = wt.trim();
    if wt.is_empty() || wt == "n/a" {
        r.wrn("watchdog heartbeat", "n/a");
    } else {
        let wage = (now_epoch() - date_epoch(wt)) / 60;
        if wage <= 10 {
            r.ok("watchdog heartbeat", &format!("{}m", wage));
        } else {
            r.ng("watchdog heartbeat", &format!("{}m", wage));
        }
    }

    // 公開ホスト名と Cloudflare ingress の整合（ホスト→サービス対応まで比較）
    let config_body = curl_body("http://127.0.0.1:20242/config", "5");
    let ing = jq(
        &config_body,
        &[
            "-r",
            "[.config.ingress[] | select(.hostname) | \"\\(.hostname)->\\(.service // \"None\")\"] | sort | join(\",\")",
        ],
    );
    let want = "app.serpent.pp.ua->http://127.0.0.1:14445,code.serpent.pp.ua->http://127.0.0.1:14446,ha-api.serpent.pp.ua->http://127.0.0.1:8123,ha.serpent.pp.ua->http://127.0.0.1:14447,id.serpent.pp.ua->http://127.0.0.1:14443,jarvis-mcp.serpent.pp.ua->http://127.0.0.1:8082,pc-bridge.serpent.pp.ua->http://127.0.0.1:8088,search.serpent.pp.ua->http://127.0.0.1:14445,ssh.serpent.pp.ua->ssh://localhost:22";
    if ing == want {
        r.ok("ingress hosts", "9 hosts mapped");
    } else {
        r.wrn("ingress hosts", "unexpected mapping");
    }

    // watchdog 自身の直近結果（timer が動いていても失敗している場合を拾う）
    let wres = run_stdout("systemctl", &["--user", "show", "-p", "Result", "--value", "dsh-passkey-watchdog.service"]);
    let wres = wres.trim();
    let wcode = run_stdout(
        "systemctl",
        &["--user", "show", "-p", "ExecMainStatus", "--value", "dsh-passkey-watchdog.service"],
    );
    let wcode = wcode.trim();
    let wres_value = if wres.is_empty() { "success" } else { wres };
    let wcode_bad = !wcode.is_empty() && wcode != "0";
    if wres_value != "success" || wcode_bad {
        r.ng(
            "watchdog result",
            &format!(
                "{}/{}",
                if wres.is_empty() { "?" } else { wres },
                if wcode.is_empty() { "?" } else { wcode }
            ),
        );
    } else {
        r.ok("watchdog result", "ok");
    }

    // 秘密スキャンの鮮度（最終実行が 40 日以内か）
    let slog = format!("{}/docs/security-scan.log", root);
    if Path::new(&slog).is_file() {
        let text = read_or_empty(&slog);
        let sline = text.lines().filter(|line| line.contains("secrets=")).last().unwrap_or("");
        let sstamp = leading_iso_token(sline);
        let sage = (now_epoch() - date_epoch(if sstamp.is_empty() { "@0" } else { &sstamp })) / 86400;
        if sage > 40 {
            r.ng("security scan freshness", &format!("{}d", sage));
        } else if sline.contains("FAIL") {
            r.wrn("security scan", &format!("findings ({}d)", sage));
        } else {
            r.ok("security scan", &format!("PASS ({}d)", sage));
        }
    } else {
        r.wrn("security scan", "no log");
    }

    // 起動トークンの鮮度（公開中の値が現プロセスの起動行に含まれるか）
    let tfile = format!("{}/trial/caddy/dsh-token.txt", root);
    if Path::new(&tfile).is_file() {
        let tval = read_or_empty(&tfile).replace('\n', "");
        let tstart_out = Command::new("systemctl")
            .args(["--user", "show", "-p", "ExecMainStartTimestamp", "--value", "dsh-web-agentrouter"])
            .output();
        let (tstart_ok, tstart) = match tstart_out {
            Ok(out) => (
                out.status.success(),
                String::from_utf8_lossy(&out.stdout).trim().to_string(),
            ),
            Err(_) => (false, String::new()),
        };
        if !tval.is_empty() && tstart_ok {
            let tsince = date_format(&tstart, "-Iseconds");
            let tsince = if tsince.is_empty() { "-24h".to_string() } else { tsince };
            // `set -o pipefail` 下の `journalctl | grep -q` は、grep が先に終了して
            // journalctl が SIGPIPE(141) になると一致していても偽 FAIL になる。
            // 出力を変数に受けてから照合する（2026-12-02 に断続 FAIL を実測）。
            let jl = run_stdout(
                "journalctl",
                &["--user", "-u", "dsh-web-agentrouter", "--since", &tsince, "--no-pager", "-o", "cat"],
            );
            if jl.contains(&tval) {
                r.ok("token freshness", "matches current process");
            } else {
                r.ng("token freshness", "stale or unknown");
            }
        } else {
            r.ng("token freshness", "stale or unknown");
        }
    } else {
        r.wrn("token freshness", "no token file");
    }

    // token ファイルの不変条件（非空・0600）
    let tf = format!("{}/trial/caddy/dsh-token.txt", root);
    if Path::new(&tf).is_file() {
        let tm = file_mode(&tf);
        let ts = fs::metadata(&tf).map(|m| m.len()).unwrap_or(0);
        if tm == "600" && ts > 30 {
            r.ok("token file", &format!("0600 / {}B", ts));
        } else {
            r.ng("token file", &format!("mode={} size={}", tm, ts));
        }
    } else {
        r.wrn("token file", "missing");
    }

    // 秘密ファイルのパーミッション（600 であること）
    let secret_files = [
        format!("{}/trial/caddy/dsh-token.txt", root),
        format!("{}/register/pocket-id.env", root),
        format!("{}/trial/oauth2-proxy/oauth2-proxy.env", root),
        format!("{}/trial/oauth2-proxy/oauth2-proxy-code.env", root),
        format!("{}/.cloudflared/config.yml", home),
        format!("{}/.config/dsh-notify.env", home),
    ];
    let mut bad_modes = String::new();
    for file in &secret_files {
        if !Path::new(file).is_file() {
            continue;
        }
        let mode = file_mode(file);
        if mode != "600" {
            let name = Path::new(file).file_name().unwrap_or_default().to_string_lossy();
            bad_modes.push_str(&format!(" {}={}", name, mode));
        }
    }
    if bad_modes.is_empty() {
        r.ok("secret file modes", "all 600");
    } else {
        r.ng("secret file modes", &bad_modes);
    }

    // リポジトリselftest（週次）の直近結果
    let tlog = format!("{}/docs/selftest.log", root);
    if Path::new(&tlog).is_file() {
        let text = read_or_empty(&tlog);
        let tline = text
            .lines()
            .filter(|line| line.contains("RESULT: PASS") || line.contains("RESULT: FAIL"))
            .last()
            .unwrap_or("")
            .to_string();
        let tstamp = leading_iso_token(&tline);
        let age_ref = if !tstamp.is_empty() { date_epoch(&tstamp) } else { file_mtime(&tlog) };
        let tage = (now_epoch() - age_ref) / 86400;
        if tline.contains("RESULT: PASS") && tage <= 15 {
            r.ok("selftest", &format!("PASS ({}d)", tage));
        } else if tage > 15 {
            r.ng("selftest", &format!("stale {}d", tage));
        } else {
            r.wrn("selftest", "check selftest.log");
        }
    } else {
        r.wrn("selftest", "no log");
    }

    // systemd journalのサイズ（大きすぎる場合は整理を促す）
    let jline = run_stdout("journalctl", &["--disk-usage"]);
    if jline.contains("take up") {
        let jsize = extract_journal_size(&jline);
        let jnum: f64 = jsize.trim_end_matches(|c| c == 'G' || c == 'M').parse().unwrap_or(0.0);
        if jsize.ends_with('G') && jnum > 2.0 {
            r.wrn("journal size", &format!("{} (vacuum推奨)", jsize));
        } else {
            r.ok("journal size", if jsize.is_empty() { "?" } else { &jsize });
        }
    } else {
        r.ok("journal size", "unknown");
    }

    // 再起動待ち
    if Path::new("/var/run/reboot-required").is_file() {
        r.wrn("reboot required", "pending");
    } else {
        r.ok("reboot required", "no");
    }

    // 失敗unit
    let fu = run_stdout("systemctl", &["--failed", "--no-legend"]).matches('\n').count();
    if fu == 0 {
        r.ok("failed system units", &fu.to_string());
    } else {
        r.wrn("failed system units", &fu.to_string());
    }
    let user_failed = run_stdout(
        "systemctl",
        &["--user", "list-units", "--state=failed", "--no-legend", "--plain"],
    );
    let unit_names: Vec<String> = user_failed
        .lines()
        .filter_map(|line| line.split_whitespace().next().map(|s| s.to_string()))
        .collect();
    let dsh_units: Vec<&String> = unit_names
        .iter()
        .filter(|name| name.starts_with("dsh-") || name.starts_with("cloudflared"))
        .collect();
    let uf = dsh_units.iter().filter(|name| !name.contains("dsh-passkey-stack")).count();
    if uf == 0 {
        let others = unit_names
            .iter()
            .filter(|name| !(name.starts_with("dsh-") || name.starts_with("cloudflared")))
            .count();
        r.ok("DSH関連の failed user units", &format!("0 (他 {} は対象外)", others));
    } else {
        let names: String = dsh_units
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(",")
            .chars()
            .take(90)
            .collect();
        r.ng("DSH関連の failed user units", &format!("{} ({})", uf, names));
    }

    // ------------------------------------------------------------------ 出力
    print!("{}", r.text);
    let summary = format!("SUMMARY: warn={} fail={}", r.warn, r.fail);
    println!("{}", summary);
    r.text.push_str(&summary);
    r.text.push('\n');

    // ローテーション（最大512KB）
    if Path::new(&log).is_file() && fs::metadata(&log).map(|m| m.len()).unwrap_or(0) > 524288 {
        if let Ok(out) = Command::new("tail").args(["-n", "300", &log]).output() {
            let tmp = format!("{}.tmp", log);
            if fs::write(&tmp, &out.stdout).is_ok() {
                let _ = fs::rename(&tmp, &log);
            }
        }
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&log) {
        let _ = file.write_all(r.text.as_bytes());
    }

    // 通知（fail または WARN 多発時）。通知失敗は健康点検の結果を変えない。
    if r.fail > 0 || r.warn >= 3 {
        let picked: Vec<&str> = r
            .text
            .lines()
            .filter(|line| line.contains("FAIL") || line.contains("WARN"))
            .take(6)
            .collect();
        let joined: String = picked.iter().map(|line| format!("{};", line)).collect();
        let message: String = joined.chars().take(400).collect();
        let _ = Command::new(format!("{}/.local/bin/dsh-notify.sh", home))
            .arg(format!("DSH health fail={} warn={}", r.fail, r.warn))
            .arg("high")
            .arg(message)
            .status();
    }

    // 状況ダッシュボード更新（失敗しても健康点検は継続）
    let dashboard = format!("{}/scripts/status-dashboard.sh", root);
    if env::var("DSH_DASHBOARD_IN_PROGRESS").unwrap_or_else(|_| "0".to_string()) != "1"
        && is_executable(&dashboard)
    {
        let _ = Command::new(&dashboard)
            .env("DSH_HEALTH_IN_PROGRESS", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    std::process::exit(if r.fail == 0 { 0 } else { 1 });
}

/// `grep -oE 'step=[a-z-]+' | head -1` 相当。
fn first_step(text: &str) -> String {
    let mut from = 0;
    while let Some(rel) = text[from..].find("step=") {
        let start = from + rel + 5;
        let rest = &text[start..];
        let end = rest
            .find(|c: char| !(c.is_ascii_lowercase() || c == '-'))
            .unwrap_or(rest.len());
        if end > 0 {
            return format!("step={}", &rest[..end]);
        }
        from = start;
    }
    String::new()
}

/// `/mnt/.../snapshots/*/` の最後のディレクトリ（辞書順）。
fn latest_snapshot(base: &str) -> Option<String> {
    let mut dirs: Vec<String> = fs::read_dir(base)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.path().to_string_lossy().into_owned())
        .collect();
    dirs.sort();
    dirs.pop()
}

/// `^PasswordAuthentication\s+no`（大小無視）に相当。
fn password_auth_disabled(path: &str) -> bool {
    read_or_empty(path).lines().any(line_disables_password_auth)
}

fn recursive_password_auth_disabled(dir: &Path) -> bool {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return false,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if recursive_password_auth_disabled(&path) {
                return true;
            }
        } else if read_or_empty(&path.to_string_lossy()).lines().any(line_disables_password_auth) {
            return true;
        }
    }
    false
}

fn line_disables_password_auth(line: &str) -> bool {
    if let Some(rest) = line.strip_prefix("PasswordAuthentication") {
        if rest.starts_with(' ') || rest.starts_with('\t') {
            return rest.trim_start().to_ascii_lowercase().starts_with("no");
        }
    }
    false
}

/// smartd の `Device: /dev/sdX ..., N Currently unreadable ...` 行を `sdX(N)` にする。
fn parse_unreadable_sectors(line: &str) -> Option<String> {
    let rest = line.strip_prefix("Device: ")?;
    if !rest.starts_with("/dev/") {
        return None;
    }
    let name: String = rest[5..]
        .chars()
        .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect();
    if name.is_empty() {
        return None;
    }
    let device = format!("/dev/{}", name);
    let marker = " Currently unreadable";
    let mut found = None;
    let mut search = 0;
    while let Some(rel) = rest[search..].find(", ") {
        let pos = search + rel + 2;
        let digits: String = rest[pos..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let after = pos + digits.len();
            if rest[after..].starts_with(marker) {
                found = Some(digits);
            }
        }
        search = pos;
    }
    found.map(|count| format!("{}({})", device, count))
}

/// `journalctl --disk-usage` の "take up X.XG" からサイズ部分を取り出す。
fn extract_journal_size(text: &str) -> String {
    let idx = match text.rfind("take up ") {
        Some(idx) => idx + "take up ".len(),
        None => return String::new(),
    };
    let rest = &text[idx..];
    let mut size = String::new();
    for c in rest.chars() {
        if c.is_ascii_digit() || c == '.' {
            size.push(c);
        } else if (c == 'G' || c == 'M') && !size.is_empty() {
            size.push(c);
            break;
        } else {
            break;
        }
    }
    size
}
