#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// Weekly security review for serpent.pp.ua and the local DSH stack.
// 元: security-review-weekly.py
//
// Read-only. Writes a Markdown report under ~/.local/share/security-review/weekly/.
// Exit code 1 if any FAIL, 0 otherwise (WARN is allowed).
//
// std のみのため、HTTPS は curl、TLS 検査は openssl、時間切れは coreutils の
// timeout に委譲する（Python の urllib / subprocess timeout 相当）。

use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const HOSTS: &[&str] = &[
    "app.serpent.pp.ua",
    "code.serpent.pp.ua",
    "ha.serpent.pp.ua",
    "ha-api.serpent.pp.ua",
    "id.serpent.pp.ua",
    "search.serpent.pp.ua",
    "ssh.serpent.pp.ua",
    "jarvis-mcp.serpent.pp.ua",
    "jarvis-gw.serpent.pp.ua",
    "mcp.serpent.pp.ua",
    "memory-gw.serpent.pp.ua",
    "memory-mcp.serpent.pp.ua",
    "muse-relay.serpent.pp.ua",
    "pc-bridge.serpent.pp.ua",
    "pc-gw.serpent.pp.ua",
];
const HUMAN_HOSTS: &[&str] = &[
    "app.serpent.pp.ua",
    "code.serpent.pp.ua",
    "ha.serpent.pp.ua",
    "id.serpent.pp.ua",
    "search.serpent.pp.ua",
];
const EXPECTED: &[(&str, u32)] = &[
    ("app.serpent.pp.ua", 302),
    ("mcp.serpent.pp.ua", 404),
    ("memory-mcp.serpent.pp.ua", 404),
    ("ha-api.serpent.pp.ua", 403),
    ("id.serpent.pp.ua", 200),
];

// ---------------------------------------------------------------------------
// 最小 JSON パーサ（std のみ）
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Json {
    Null,
    Bool(#[allow(dead_code)] bool),
    Num(#[allow(dead_code)] f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(map) = self {
            for (k, v) in map {
                if k == key {
                    return Some(v);
                }
            }
        }
        None
    }

    fn idx(&self, i: usize) -> Option<&Json> {
        if let Json::Arr(items) = self {
            items.get(i)
        } else {
            None
        }
    }

    fn as_arr(&self) -> Option<&[Json]> {
        if let Json::Arr(items) = self {
            Some(items)
        } else {
            None
        }
    }

    fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn parse(text: &'a str) -> Option<Json> {
        let mut p = Parser { bytes: text.as_bytes(), pos: 0 };
        let value = p.value()?;
        p.skip_ws();
        if p.pos == p.bytes.len() {
            Some(value)
        } else {
            None
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn value(&mut self) -> Option<Json> {
        self.skip_ws();
        match *self.bytes.get(self.pos)? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(Json::Str),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'n' => self.literal("null", Json::Null),
            _ => self.number(),
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Option<Json> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Some(value)
        } else {
            None
        }
    }

    fn object(&mut self) -> Option<Json> {
        self.pos += 1;
        let mut fields = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(Json::Obj(fields));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return None;
            }
            self.pos += 1;
            let value = self.value()?;
            fields.push((key, value));
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return None,
            }
        }
        Some(Json::Obj(fields))
    }

    fn array(&mut self) -> Option<Json> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(Json::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return None,
            }
        }
        Some(Json::Arr(items))
    }

    fn string(&mut self) -> Option<String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        let mut start = self.pos;
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'"' => {
                    out.push_str(std::str::from_utf8(&self.bytes[start..self.pos]).ok()?);
                    self.pos += 1;
                    return Some(out);
                }
                b'\\' => {
                    out.push_str(std::str::from_utf8(&self.bytes[start..self.pos]).ok()?);
                    self.pos += 1;
                    let esc = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = std::str::from_utf8(self.bytes.get(self.pos..self.pos + 4)?).ok()?;
                            let mut code = u32::from_str_radix(hex, 16).ok()?;
                            self.pos += 4;
                            if (0xD800..0xDC00).contains(&code) {
                                if self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u") {
                                    let hex2 =
                                        std::str::from_utf8(self.bytes.get(self.pos + 2..self.pos + 6)?).ok()?;
                                    let low = u32::from_str_radix(hex2, 16).ok()?;
                                    self.pos += 6;
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                } else {
                                    code = 0xFFFD;
                                }
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        _ => return None,
                    }
                    start = self.pos;
                }
                _ => self.pos += 1,
            }
        }
        None
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_digit() || b == b'.' || b == b'e' || b == b'E' || b == b'+' || b == b'-' {
                self.pos += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).ok()?.parse::<f64>().ok().map(Json::Num)
    }
}

fn parse_json(text: &str) -> Option<Json> {
    Parser::parse(text)
}

// ---------------------------------------------------------------------------
// 日付・時刻
// ---------------------------------------------------------------------------

fn epoch_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn format_utc(epoch: i64) -> String {
    let days = epoch.div_euclid(86400);
    let secs = epoch.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn parse_iso_offset(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    if bytes.len() < 25 {
        return None;
    }
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let mo: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    if bytes.get(10) != Some(&b'T') {
        return None;
    }
    let h: i64 = s.get(11..13)?.parse().ok()?;
    let mi: i64 = s.get(14..16)?.parse().ok()?;
    let se: i64 = s.get(17..19)?.parse().ok()?;
    let sign: i64 = match bytes.get(19)? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let oh: i64 = s.get(20..22)?.parse().ok()?;
    let om: i64 = s.get(23..25)?.parse().ok()?;
    Some(days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se - sign * (oh * 3600 + om * 60))
}

fn format_iso_offset(epoch: i64) -> String {
    let days = epoch.div_euclid(86400);
    let secs = epoch.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00",
        y,
        m,
        d,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn local_date(fmt: &str) -> String {
    Command::new("date")
        .arg(fmt)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn month_number(name: &str) -> Option<i64> {
    const MONTHS: &[&str] =
        &["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    MONTHS.iter().position(|m| *m == name).map(|i| i as i64 + 1)
}

/// "Dec  8 21:19:39 2026 GMT" → epoch
fn parse_asn1_time(text: &str) -> Option<i64> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.len() < 5 {
        return None;
    }
    let month = month_number(parts[0])?;
    let day: i64 = parts[1].parse().ok()?;
    let mut hms = parts[2].split(':');
    let h: i64 = hms.next()?.parse().ok()?;
    let mi: i64 = hms.next()?.parse().ok()?;
    let se: i64 = hms.next()?.parse().ok()?;
    let year: i64 = parts[3].parse().ok()?;
    Some(days_from_civil(year, month, day) * 86400 + h * 3600 + mi * 60 + se)
}

// ---------------------------------------------------------------------------
// サブプロセス
// ---------------------------------------------------------------------------

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

fn run_timeout(cmd: &[&str], secs: u64, input: Option<&str>) -> Result<Output, String> {
    let mut c = Command::new("timeout");
    c.arg(secs.to_string()).args(cmd);
    if input.is_some() {
        c.stdin(Stdio::piped());
    }
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|_| "FileNotFoundError".to_string())?;
    if let Some(text) = input {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
    }
    let out = child.wait_with_output().map_err(|_| "OSError".to_string())?;
    if out.status.code() == Some(124) {
        return Err("TimeoutExpired".to_string());
    }
    Ok(out)
}

fn text_of(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

fn sleep_secs(secs: u64) {
    std::thread::sleep(std::time::Duration::from_secs(secs));
}

fn curl_code(url: &str, ua: Option<&str>, method: &str) -> String {
    let mut cmd: Vec<String> = [
        "curl", "-4", "-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code}",
        "--max-time", "10",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some(ua) = ua {
        cmd.push("-A".to_string());
        cmd.push(ua.to_string());
    }
    if method != "GET" {
        cmd.push("-X".to_string());
        cmd.push(method.to_string());
    }
    cmd.push(url.to_string());
    let mut code = "000".to_string();
    for attempt in 0..2 {
        let refs: Vec<&str> = cmd.iter().map(|s| s.as_str()).collect();
        code = match run_timeout(&refs, 15, None) {
            Ok(out) => {
                let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if t.is_empty() { "000".to_string() } else { t }
            }
            Err(_) => "000".to_string(),
        };
        if code != "000" && !code.starts_with('5') {
            return code;
        }
        if attempt == 0 {
            sleep_secs(2);
        }
    }
    code
}

// ---------------------------------------------------------------------------
// チェック
// ---------------------------------------------------------------------------

struct Review {
    results: Vec<(String, String, String)>,
    root: PathBuf,
    token_path: PathBuf,
}

impl Review {
    fn add(&mut self, check: &str, status: &str, detail: &str) {
        self.results.push((check.to_string(), status.to_string(), detail.to_string()));
    }

    fn check_health(&mut self) {
        let script = self.root.join("scripts/health-report.sh");
        match run_timeout(&["bash", &script.display().to_string()], 180, None) {
            Ok(out) => {
                let text = text_of(&out);
                match parse_summary(&text) {
                    Some((warn, fail)) => {
                        let status = if fail > 0 { "FAIL" } else if warn > 0 { "WARN" } else { "OK" };
                        self.add("daily health report", status, &format!("warn={} fail={}", warn, fail));
                    }
                    None => {
                        let rc = out.status.code().unwrap_or(-1);
                        self.add("daily health report", "WARN", &format!("summary not found (rc={})", rc));
                    }
                }
            }
            Err(name) => self.add("daily health report", "FAIL", &name),
        }
    }

    fn check_config_audit(&mut self) {
        let log = self.root.join("docs/config-audit.log");
        if !log.exists() {
            self.add("config audit", "WARN", "log missing");
            return;
        }
        let mtime = fs::metadata(&log)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let age_h = (epoch_now() as f64 - mtime) / 3600.0;
        let text = String::from_utf8_lossy(&fs::read(&log).unwrap_or_default()).into_owned();
        let matches = findall_result(&text);
        let result = matches
            .last()
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let status = if result.starts_with("OK") { "OK" } else { "WARN" };
        self.add("config audit", status, &format!("{} (log {:.1}h old)", result, age_h));
        if age_h > 48.0 {
            self.add("config audit freshness", "WARN", &format!("{:.1}h old", age_h));
        }
    }

    fn check_backup(&mut self) {
        let log = self.root.join("docs/backup-offsite.log");
        if !log.exists() {
            self.add("offsite backup", "WARN", "log missing");
            return;
        }
        let text = String::from_utf8_lossy(&fs::read(&log).unwrap_or_default()).into_owned();
        let last = text.lines().filter(|l| l.contains(" OK: ")).last();
        let Some(last) = last else {
            self.add("offsite backup", "WARN", "no OK entry");
            return;
        };
        let Some(ts_epoch) = match_timestamp_prefix(last) else {
            self.add("offsite backup", "WARN", "timestamp not parsed");
            return;
        };
        let age_h = (epoch_now() - ts_epoch) as f64 / 3600.0;
        let status = if age_h <= 48.0 { "OK" } else if age_h <= 72.0 { "WARN" } else { "FAIL" };
        self.add("offsite backup", status, &format!("last OK {:.1}h ago", age_h));
    }

    fn cert_days(&self, host: &str) -> (Option<i64>, String) {
        let connect = format!("{}:443", host);
        let out = match run_timeout(
            &["openssl", "s_client", "-4", "-connect", &connect, "-servername", host],
            20,
            Some(""),
        ) {
            Ok(out) => out,
            Err(name) => return (None, name),
        };
        let blob = text_of(&out);
        let q = match run_timeout(&["openssl", "x509", "-noout", "-enddate"], 10, Some(&blob)) {
            Ok(q) => q,
            Err(name) => return (None, name),
        };
        let stdout = String::from_utf8_lossy(&q.stdout).into_owned();
        let Some(idx) = stdout.find("notAfter=") else {
            return (None, "notAfter not found".to_string());
        };
        let value = stdout[idx + "notAfter=".len()..].lines().next().unwrap_or("").trim();
        let Some(end) = parse_asn1_time(value) else {
            return (None, "ValueError".to_string());
        };
        let days = ((end - epoch_now()) as f64 / 86400.0) as i64;
        (Some(days), format_iso_offset(end))
    }

    fn tls11_rejected(&self, host: &str) -> (Option<bool>, String) {
        let connect = format!("{}:443", host);
        match run_timeout(
            &[
                "openssl", "s_client", "-4", "-connect", &connect, "-servername", host, "-tls1_1",
                "-cipher", "DEFAULT@SECLEVEL=0",
            ],
            20,
            Some(""),
        ) {
            Ok(out) => {
                let text = text_of(&out);
                if text.contains("Cipher is (NONE)")
                    || text.contains("alert")
                    || text.contains("no protocols available")
                {
                    (Some(true), "rejected".to_string())
                } else {
                    (Some(false), "accepted".to_string())
                }
            }
            Err(name) => (None, name),
        }
    }

    fn check_tls(&mut self) {
        for host in HOSTS {
            let (days, detail) = self.cert_days(host);
            match days {
                None => self.add(&format!("cert {}", host), "WARN", &detail),
                Some(days) => {
                    let status = if days > 30 { "OK" } else if days > 7 { "WARN" } else { "FAIL" };
                    self.add(&format!("cert {}", host), status, &format!("{}d left ({})", days, detail));
                }
            }
        }
        for host in HOSTS {
            let (rejected, detail) = self.tls11_rejected(host);
            match rejected {
                None => self.add(&format!("tls1.1 {}", host), "WARN", &detail),
                Some(true) => self.add(&format!("tls1.1 {}", host), "OK", &detail),
                Some(false) => self.add(&format!("tls1.1 {}", host), "FAIL", &detail),
            }
        }
    }

    fn token(&self) -> Result<String, String> {
        fs::read_to_string(&self.token_path)
            .map(|s| s.trim().to_string())
            .map_err(|_| "FileNotFoundError".to_string())
    }

    fn curl_api(&self, url: &str, method: &str, data: Option<&str>, timeout: u64) -> Result<String, String> {
        let token = self.token()?;
        let mut cmd = Command::new("timeout");
        cmd.arg(timeout.to_string()).arg("curl");
        cmd.args(["-sS", "-K", "-", "-w", "\n%{http_code}", "--max-time", &timeout.to_string()]);
        if let Some(data) = data {
            cmd.args(["-X", method, "-H", "Content-Type: application/json", "--data-binary", data]);
        }
        cmd.arg(url);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|_| "URLError".to_string())?;
        if let Some(mut stdin) = child.stdin.take() {
            let header = format!("header = \"Authorization: Bearer {}\"\n", config_escape(&token));
            let _ = stdin.write_all(header.as_bytes());
        }
        let out = child.wait_with_output().map_err(|_| "URLError".to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let (body, code) = match stdout.rsplit_once('\n') {
            Some((body, code)) => (body.to_string(), code.trim().to_string()),
            None => (stdout.clone(), "000".to_string()),
        };
        if code == "000" || code.is_empty() {
            return Err("URLError".to_string());
        }
        if code.parse::<u32>().map(|c| c >= 400).unwrap_or(true) {
            return Err("HTTPError".to_string());
        }
        Ok(body)
    }

    fn cf_api(&self, path: &str) -> Result<Json, String> {
        let url = format!("https://api.cloudflare.com/client/v4{}", path);
        let body = self.curl_api(&url, "GET", None, 20)?;
        parse_json(if body.is_empty() { "{}" } else { &body }).ok_or_else(|| "JSONDecodeError".to_string())
    }

    fn check_waf(&mut self) {
        if !self.token_path.exists() {
            self.add("waf events", "WARN", "Cloudflare token missing");
            return;
        }
        let zone = match self.cf_api("/zones?name=serpent.pp.ua") {
            Ok(data) => match data.get("result").and_then(|r| r.idx(0)).and_then(|z| z.get("id")).and_then(|v| v.as_str()) {
                Some(id) => id.to_string(),
                None => {
                    self.add("waf events", "WARN", "IndexError");
                    return;
                }
            },
            Err(name) => {
                self.add("waf events", "WARN", &name);
                return;
            }
        };
        let token = match self.token() {
            Ok(token) => token,
            Err(name) => {
                self.add("waf events", "WARN", &name);
                return;
            }
        };
        let now = epoch_now();
        let start = format_utc(now - 7 * 86400);
        let end = format_utc(now);
        let query = format!(
            "{{\n\
          viewer {{ zones(filter: {{zoneTag: \"{}\"}}) {{\n\
            firewallEventsAdaptive(\n\
              filter: {{datetime_geq: \"{}\", datetime_leq: \"{}\"}}\n\
              limit: 100\n\
              orderBy: [datetime_DESC]\n\
            ) {{ action source ruleId clientRequestHTTPHost datetime }}\n\
          }} }}\n\
        }}",
            zone, start, end
        );
        let body = format!("{{\"query\": {}}}", json_quote(&query));
        // cf_api と同じくトークンは argv に置かず curl 設定として stdin で渡す。
        let mut cmd = Command::new("timeout");
        cmd.arg("30").arg("curl");
        cmd.args([
            "-sS", "-K", "-", "-w", "\n%{http_code}", "--max-time", "30", "-X", "POST", "-H",
            "Content-Type: application/json", "--data-binary", &body,
            "https://api.cloudflare.com/client/v4/graphql",
        ]);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let parsed = match cmd.spawn() {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let header =
                        format!("header = \"Authorization: Bearer {}\"\n", config_escape(&token));
                    let _ = stdin.write_all(header.as_bytes());
                }
                child.wait_with_output().ok().and_then(|out| {
                    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
                    let (body, code) = stdout.rsplit_once('\n')?;
                    if code.trim().parse::<u32>().map(|c| c < 400).unwrap_or(false) {
                        parse_json(if body.is_empty() { "{}" } else { body })
                    } else {
                        None
                    }
                })
            }
            Err(_) => None,
        };
        let Some(data) = parsed else {
            self.add("waf events", "WARN", "HTTPError");
            return;
        };
        let events = data
            .get("data")
            .and_then(|d| d.get("viewer"))
            .and_then(|v| v.get("zones"))
            .and_then(|z| z.idx(0))
            .and_then(|z| z.get("firewallEventsAdaptive"))
            .and_then(|e| e.as_arr());
        let Some(events) = events else {
            self.add("waf events", "WARN", "KeyError");
            return;
        };
        self.add("waf events (7d)", "OK", &format!("{} events", events.len()));
        for ev in events {
            let host = ev.get("clientRequestHTTPHost").and_then(|v| v.as_str()).unwrap_or("");
            let action = ev.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let source = ev.get("source").and_then(|v| v.as_str()).unwrap_or("");
            let rule = ev.get("ruleId").and_then(|v| v.as_str()).unwrap_or("None");
            if action == "block" && HUMAN_HOSTS.contains(&host) {
                self.add("waf human block", "WARN", &format!("{} source={} rule={}", host, source, rule));
            }
            if action == "block" && source == "bic" && !HUMAN_HOSTS.contains(&host) {
                self.add("waf machine BIC block", "WARN", &format!("{} rule={}", host, rule));
            }
        }
    }

    fn check_bic_skip(&mut self) {
        let code_root = curl_code("https://memory-mcp.serpent.pp.ua/", Some(""), "GET");
        let code_mcp = curl_code("https://memory-mcp.serpent.pp.ua/mcp", Some(""), "POST");
        let code_app = curl_code("https://app.serpent.pp.ua/", Some("Mozilla/5.0"), "GET");
        self.add("bic skip memory-mcp /", if code_root == "404" { "OK" } else { "FAIL" }, &code_root);
        self.add(
            "bic skip memory-mcp /mcp",
            if code_mcp == "401" || code_mcp == "403" { "OK" } else { "FAIL" },
            &code_mcp,
        );
        self.add("bic skip app", if code_app == "302" { "OK" } else { "FAIL" }, &code_app);
    }

    fn check_services(&mut self) {
        for (host, expected) in EXPECTED {
            let code = curl_code(&format!("https://{}/", host), Some("Mozilla/5.0"), "GET");
            self.add(
                &format!("service {}", host),
                if code == expected.to_string() { "OK" } else { "FAIL" },
                &format!("{} (expected {})", code, expected),
            );
        }
    }

    fn write_report(&self) -> PathBuf {
        let out_dir = home().join(".local/share/security-review/weekly");
        let _ = fs::create_dir_all(&out_dir);
        let date = local_date("+%Y-%m-%d");
        let path = out_dir.join(format!("{}.md", date));
        let fails = self.results.iter().filter(|(_, s, _)| s == "FAIL").count();
        let warns = self.results.iter().filter(|(_, s, _)| s == "WARN").count();
        let oks = self.results.iter().filter(|(_, s, _)| s == "OK").count();
        let now = local_date("+%Y-%m-%dT%H:%M:%S%:z");
        let mut lines: Vec<String> = vec![
            format!("# Weekly security review {}", date),
            String::new(),
            format!("Generated: {}", now),
            String::new(),
            "## Summary".to_string(),
            String::new(),
            format!("- OK: {}", oks),
            format!("- WARN: {}", warns),
            format!("- FAIL: {}", fails),
            String::new(),
            "## Checks".to_string(),
            String::new(),
            "| Check | Result | Detail |".to_string(),
            "| --- | --- | --- |".to_string(),
        ];
        for (check, status, detail) in &self.results {
            lines.push(format!("| {} | {} | {} |", check, status, detail.replace('|', "\\|")));
        }
        lines.push(String::new());
        let _ = fs::write(&path, lines.join("\n"));
        path
    }

    fn main(&mut self) -> i32 {
        self.check_health();
        self.check_config_audit();
        self.check_backup();
        self.check_tls();
        self.check_waf();
        self.check_bic_skip();
        self.check_services();
        let path = self.write_report();
        let fails = self.results.iter().filter(|(_, s, _)| s == "FAIL").count();
        let warns = self.results.iter().filter(|(_, s, _)| s == "WARN").count();
        println!("report: {}", path.display());
        println!("summary: OK={} WARN={} FAIL={}", self.results.len() - fails - warns, warns, fails);
        if fails > 0 { 1 } else { 0 }
    }
}

fn parse_summary(text: &str) -> Option<(u64, u64)> {
    let mut hay = text;
    loop {
        let idx = hay.find("SUMMARY:")?;
        let rest = &hay[idx + "SUMMARY:".len()..];
        let rest = rest.trim_start();
        if let Some(rest) = rest.strip_prefix("warn=") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                let after = &rest[digits.len()..];
                let after = after.trim_start();
                if let Some(after) = after.strip_prefix("fail=") {
                    let fd: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if !fd.is_empty() {
                        return Some((digits.parse().ok()?, fd.parse().ok()?));
                    }
                }
            }
        }
        hay = &hay[idx + "SUMMARY:".len()..];
    }
}

/// re.findall(r"== 結果: ([^\n]+) ==", text)
fn findall_result(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(idx) = text[start..].find("== 結果: ") {
        let begin = start + idx + "== 結果: ".len();
        let end = text[begin..].find('\n').map(|n| begin + n).unwrap_or(text.len());
        let segment = &text[begin..end];
        if let Some(last) = segment.rfind(" ==") {
            out.push(segment[..last].to_string());
        }
        start = begin;
    }
    out
}

/// re.match(r"(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\+\d{2}:\d{2})", line)
fn match_timestamp_prefix(line: &str) -> Option<i64> {
    let b = line.as_bytes();
    let digit = |i: usize| b.get(i).map(|c| c.is_ascii_digit()).unwrap_or(false);
    if b.len() < 25 {
        return None;
    }
    for i in [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18, 20, 21, 23, 24] {
        if !digit(i) {
            return None;
        }
    }
    if b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'+' || b[22] != b':' {
        return None;
    }
    parse_iso_offset(&line[..25])
}

fn config_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Python json.dumps(str) 相当（ASCII 前提・ensure_ascii=True）。
fn json_quote(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if (c as u32) < 0x80 => out.push(c),
            c => out.push_str(&format!("\\u{:04x}", c as u32)),
        }
    }
    out.push('"');
    out
}

fn main() {
    let root = home().join("document/deepseek-harness/default-workspace/passkey-gateway");
    let token_path = home().join(".config/cloudflare/api-token");
    let mut review = Review { results: Vec::new(), root, token_path };
    let rc = review.main();
    std::process::exit(rc);
}
