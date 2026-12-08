#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

//! Read-only Google Cloud audit.
//!
//! Collects project metadata, IAM, enabled services, service accounts and key
//! metadata, Cloud Asset Inventory, billing, logging, monitoring, and selected
//! service resources. It never creates, updates, deletes, enables, disables, or
//! exports credentials.
//!
//! Usage:
//!     gcp-readonly-audit
//!     gcp-readonly-audit --project my-project
//!     gcp-readonly-audit --out /tmp/gcp-audit
//!
//! Output:
//!     <out>/report.md
//!     <out>/summary.json
//!     <out>/raw/<project>/<command>.json

use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const GCLOUD: &str = "gcloud";

// Exact read-only command prefixes. Anything else is rejected before execution.
const READ_ONLY: &[&[&str]] = &[
    &["version"],
    &["config", "get-value"],
    &["projects", "list"],
    &["projects", "describe"],
    &["projects", "get-iam-policy"],
    &["organizations", "list"],
    &["organizations", "get-iam-policy"],
    &["resource-manager", "folders", "list"],
    &["resource-manager", "folders", "get-iam-policy"],
    &["billing", "accounts", "list"],
    &["billing", "projects", "describe"],
    &["services", "list"],
    &["services", "api-keys", "list"],
    &["iam", "service-accounts", "list"],
    &["iam", "service-accounts", "get-iam-policy"],
    &["iam", "service-accounts", "keys", "list"],
    &["asset", "search-all-resources"],
    &["asset", "search-all-iam-policies"],
    &["logging", "sinks", "list"],
    &["logging", "metrics", "list"],
    &["monitoring", "policies", "list"],
    &["monitoring", "uptime", "list-configs"],
    &["monitoring", "dashboards", "list"],
    &["compute", "project-info", "describe"],
    &["compute", "firewall-rules", "list"],
    &["storage", "buckets", "list"],
    &["storage", "buckets", "get-iam-policy"],
    &["secrets", "list"],
    &["run", "services", "list"],
    &["container", "clusters", "list"],
    &["sql", "instances", "list"],
    &["pubsub", "topics", "list"],
    &["pubsub", "subscriptions", "list"],
    &["dns", "managed-zones", "list"],
    &["artifacts", "repositories", "list"],
    &["functions", "list"],
    &["kms", "keyrings", "list"],
];

const SENSITIVE_PORTS: &[i64] = &[
    22, 23, 3389, 3306, 5432, 6379, 27017, 9200, 11211, 2375, 2376, 5984,
];
const PUBLIC_MEMBERS: &[&str] = &["allUsers", "allAuthenticatedUsers"];
const HIGH_RISK_ROLES: &[&str] = &["roles/owner", "roles/editor"];

// ---------------------------------------------------------------------------
// Minimal JSON value, parser and serializers (std only).
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

static NULL: Json = Json::Null;
static EMPTY_STR: Json = Json::Str(String::new());
static EMPTY_OBJ: Json = Json::Obj(Vec::new());

fn get_default<'a>(value: &'a Json, key: &str, default: &'a Json) -> &'a Json {
    value.get(key).unwrap_or(default)
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }
}

fn array_or_empty(value: &Json) -> &[Json] {
    match value {
        Json::Arr(items) => items,
        _ => &[],
    }
}

fn object_or_empty(value: &Json) -> &[(String, Json)] {
    match value {
        Json::Obj(entries) => entries,
        _ => &[],
    }
}

fn truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(v) => *v,
        Json::Num(v) => v != "0" && v != "0.0",
        Json::Str(v) => !v.is_empty(),
        Json::Arr(v) => !v.is_empty(),
        Json::Obj(v) => !v.is_empty(),
    }
}

fn json_len(value: &Json) -> usize {
    match value {
        Json::Arr(items) => items.len(),
        Json::Obj(entries) => entries.len(),
        Json::Str(text) => text.chars().count(),
        _ => 0,
    }
}

fn lookup<'a>(entries: &'a [(String, Json)], key: &str) -> &'a Json {
    entries
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .unwrap_or(&NULL)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

fn parse_json(text: &str) -> Option<Json> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = parser.value()?;
    parser.skip_ws();
    if parser.pos == parser.bytes.len() {
        Some(value)
    } else {
        None
    }
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn value(&mut self) -> Option<Json> {
        self.skip_ws();
        match self.peek()? {
            b'"' => self.string().map(Json::Str),
            b'{' => self.object(),
            b'[' => self.array(),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'n' => self.literal("null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn literal(&mut self, text: &str, value: Json) -> Option<Json> {
        if self.bytes[self.pos..].starts_with(text.as_bytes()) {
            self.pos += text.len();
            Some(value)
        } else {
            None
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let slice = self.bytes.get(self.pos..self.pos + 4)?;
        let text = std::str::from_utf8(slice).ok()?;
        let value = u32::from_str_radix(text, 16).ok()?;
        self.pos += 4;
        Some(value)
    }

    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let start = self.pos;
            while let Some(byte) = self.peek() {
                if byte == b'"' || byte == b'\\' || byte < 0x20 {
                    break;
                }
                self.pos += 1;
            }
            out.push_str(std::str::from_utf8(&self.bytes[start..self.pos]).ok()?);
            match self.peek()? {
                b'"' => {
                    self.pos += 1;
                    return Some(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = self.peek()?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.hex4()?;
                            if (0xD800..0xDC00).contains(&code) {
                                if self.peek()? != b'\\' {
                                    return None;
                                }
                                self.pos += 1;
                                if self.peek()? != b'u' {
                                    return None;
                                }
                                self.pos += 1;
                                let low = self.hex4()?;
                                let combined =
                                    0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                out.push(char::from_u32(combined)?);
                            } else {
                                out.push(char::from_u32(code)?);
                            }
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        if text.is_empty() || text == "-" {
            return None;
        }
        Some(Json::Num(text.to_string()))
    }

    fn array(&mut self) -> Option<Json> {
        self.pos += 1; // [
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek()? == b']' {
            self.pos += 1;
            return Some(Json::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                _ => return None,
            }
        }
    }

    fn object(&mut self) -> Option<Json> {
        self.pos += 1; // {
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek()? == b'}' {
            self.pos += 1;
            return Some(Json::Obj(entries));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Obj(entries));
                }
                _ => return None,
            }
        }
    }
}

fn to_pretty(value: &Json) -> String {
    let mut out = String::new();
    write_json(value, 0, true, &mut out);
    out
}

fn to_compact(value: &Json) -> String {
    let mut out = String::new();
    write_json(value, 0, false, &mut out);
    out
}

fn write_indent(depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_json(value: &Json, depth: usize, pretty: bool, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Num(number) => out.push_str(number),
        Json::Str(text) => write_string(text, out),
        Json::Arr(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                    if !pretty {
                        out.push(' ');
                    }
                }
                if pretty {
                    out.push('\n');
                    write_indent(depth + 1, out);
                }
                write_json(item, depth + 1, pretty, out);
            }
            if pretty {
                out.push('\n');
                write_indent(depth, out);
            }
            out.push(']');
        }
        Json::Obj(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                    if !pretty {
                        out.push(' ');
                    }
                }
                if pretty {
                    out.push('\n');
                    write_indent(depth + 1, out);
                }
                write_string(key, out);
                out.push(':');
                out.push(' ');
                write_json(item, depth + 1, pretty, out);
            }
            if pretty {
                out.push('\n');
                write_indent(depth, out);
            }
            out.push('}');
        }
    }
}

fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

macro_rules! jobj {
    ($($key:expr => $value:expr),* $(,)?) => {
        Json::Obj(vec![$(($key.to_string(), $value)),*])
    };
}

// ---------------------------------------------------------------------------
// Time helpers (UTC math plus the system local offset).
// ---------------------------------------------------------------------------

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn parse_utc_offset(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let sign = match bytes.first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits: String = text[1..]
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let (hours, minutes) = match digits.len() {
        2 => (digits[..2].parse::<i64>().ok()?, 0),
        4 => (
            digits[..2].parse::<i64>().ok()?,
            digits[2..].parse::<i64>().ok()?,
        ),
        _ => return None,
    };
    Some(sign * (hours * 3600 + minutes * 60))
}

fn local_offset() -> i64 {
    Command::new("date")
        .arg("+%z")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| parse_utc_offset(s.trim()))
        .unwrap_or(0)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = (year - era * 400) as i64;
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Returns (RFC 3339 with local offset, `%Y-%m-%d-%H%M%S` stamp).
fn format_local(epoch: i64) -> (String, String) {
    let offset = local_offset();
    let local = epoch + offset;
    let days = local.div_euclid(86400);
    let seconds = local.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds / 3600;
    let minute = (seconds % 3600) / 60;
    let second = seconds % 60;
    let sign = if offset < 0 { '-' } else { '+' };
    let absolute = offset.abs();
    let rfc3339 = format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{sign}{:02}:{:02}",
        absolute / 3600,
        (absolute % 3600) / 60
    );
    let stamp = format!("{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}");
    (rfc3339, stamp)
}

fn now_iso() -> String {
    format_local(now_epoch()).0
}

fn now_stamp() -> String {
    format_local(now_epoch()).1
}

fn parse_timestamp(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.len() < 10 {
        return None;
    }
    let (main, offset) = if let Some(stripped) = text.strip_suffix(['Z', 'z']) {
        (stripped, 0i64)
    } else if let Some(index) = text[10..].rfind(['+', '-']).map(|i| i + 10) {
        let (main, off) = text.split_at(index);
        (main, parse_utc_offset(off)?)
    } else {
        (text, 0)
    };
    let (date, time) = main.split_once(['T', 't', ' ']).unwrap_or((main, "00:00:00"));
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut time_parts = time.split(':');
    let hour: i64 = time_parts.next()?.parse().ok()?;
    let minute: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    let second: i64 = time_parts
        .next()
        .unwrap_or("0")
        .split('.')
        .next()?
        .parse()
        .ok()?;
    Some(days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 + second - offset)
}

fn age_days(value: &Json) -> Option<i64> {
    let text = value.as_str()?;
    let timestamp = parse_timestamp(text)?;
    Some((now_epoch() - timestamp).div_euclid(86400))
}

// ---------------------------------------------------------------------------
// Command execution.
// ---------------------------------------------------------------------------

fn truncate_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

fn io_error_name(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError".to_string(),
        std::io::ErrorKind::PermissionDenied => "PermissionError".to_string(),
        std::io::ErrorKind::TimedOut => "TimeoutExpired".to_string(),
        _ => "OSError".to_string(),
    }
}

fn run_with_timeout(
    mut command: Command,
    timeout: Duration,
) -> std::io::Result<Option<(ExitStatus, Vec<u8>, Vec<u8>)>> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_thread = stdout_pipe.map(|mut pipe| {
        thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            buffer
        })
    });
    let stderr_thread = stderr_pipe.map(|mut pipe| {
        thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            buffer
        })
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait()? {
            Some(status) => break Some(status),
            None if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    };
    let stdout = stdout_thread
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr_thread
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    Ok(status.map(|status| (status, stdout, stderr)))
}

fn ensure_read_only(args: &[String]) -> Result<(), String> {
    for prefix in READ_ONLY {
        if args.len() >= prefix.len()
            && prefix
                .iter()
                .zip(args.iter())
                .all(|(expected, actual)| *expected == actual.as_str())
        {
            return Ok(());
        }
    }
    Err(format!(
        "refusing non-read-only command: {}",
        args.join(" ")
    ))
}

fn run_readonly(args: &[String], timeout: u64) -> (bool, Json, String) {
    if let Err(message) = ensure_read_only(args) {
        return (false, Json::Null, message);
    }
    let mut command = Command::new(GCLOUD);
    command
        .args(args)
        .arg("--quiet")
        .arg("--format=json")
        .env("CLOUDSDK_CORE_DISABLE_PROMPTS", "1");
    match run_with_timeout(command, Duration::from_secs(timeout)) {
        Ok(Some((status, stdout, stderr))) => {
            if !status.success() {
                let text = if stderr.is_empty() {
                    String::from_utf8_lossy(&stdout).into_owned()
                } else {
                    String::from_utf8_lossy(&stderr).into_owned()
                };
                let lines: Vec<&str> = text.trim().lines().collect();
                let detail = match lines.last() {
                    Some(line) => truncate_chars(line, 300),
                    None => format!("exit {}", status.code().unwrap_or(-1)),
                };
                return (false, Json::Null, detail);
            }
            let text = String::from_utf8_lossy(&stdout).trim().to_string();
            if text.is_empty() {
                return (true, Json::Arr(Vec::new()), String::new());
            }
            match parse_json(&text) {
                Some(value) => (true, value, String::new()),
                None => (true, Json::Str(text), String::new()),
            }
        }
        Ok(None) => (false, Json::Null, "timeout".to_string()),
        Err(error) => (false, Json::Null, io_error_name(&error)),
    }
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-' {
            if pending && !out.is_empty() {
                out.push('_');
            }
            pending = false;
            out.push(ch);
        } else {
            pending = true;
        }
    }
    out.truncate(120);
    out
}

fn py_repr(value: &Json) -> String {
    match value {
        Json::Str(text) => format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'")),
        other => py_str(other),
    }
}

/// Python ``str()`` for the scalar values that reach the report.
fn py_str(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Num(number) => number.clone(),
        Json::Str(text) => text.clone(),
        Json::Arr(items) => format!(
            "[{}]",
            items
                .iter()
                .map(py_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Json::Obj(entries) => format!(
            "{{{}}}",
            entries
                .iter()
                .map(|(key, item)| format!("{}: {}", py_repr(&Json::Str(key.clone())), py_repr(item)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

// ---------------------------------------------------------------------------
// Audit.
// ---------------------------------------------------------------------------

struct Finding {
    severity: String,
    project: String,
    title: String,
    detail: String,
}

struct Audit {
    out: PathBuf,
    raw: PathBuf,
    projects_filter: HashSet<String>,
    errors: Vec<Json>,
    findings: Vec<Finding>,
    data: Vec<(String, Json)>,
}

impl Audit {
    fn new(out: PathBuf, projects: Vec<String>) -> Audit {
        if let Err(error) = fs::create_dir_all(&out) {
            eprintln!("failed to create {}: {error}", out.display());
            std::process::exit(1);
        }
        let _ = fs::set_permissions(&out, fs::Permissions::from_mode(0o700));
        let raw = out.join("raw");
        if let Err(error) = fs::create_dir_all(&raw) {
            eprintln!("failed to create {}: {error}", raw.display());
            std::process::exit(1);
        }
        let _ = fs::set_permissions(&raw, fs::Permissions::from_mode(0o700));
        Audit {
            out,
            raw,
            projects_filter: projects.into_iter().collect(),
            errors: Vec::new(),
            findings: Vec::new(),
            data: Vec::new(),
        }
    }

    fn data_get(&self, key: &str) -> Option<&Json> {
        self.data.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn data_set(&mut self, key: &str, value: Json) {
        if let Some(entry) = self.data.iter_mut().find(|(k, _)| k == key) {
            entry.1 = value;
        } else {
            self.data.push((key.to_string(), value));
        }
    }

    fn finding(&mut self, severity: &str, project: &str, title: &str, detail: String) {
        self.findings.push(Finding {
            severity: severity.to_string(),
            project: project.to_string(),
            title: title.to_string(),
            detail,
        });
    }

    fn error(&mut self, project: &str, command: &str, message: &str) {
        self.errors.push(jobj! {
            "project" => Json::Str(if project.is_empty() { "_global".to_string() } else { project.to_string() }),
            "command" => Json::Str(command.to_string()),
            "error" => Json::Str(message.to_string()),
        });
    }

    fn write_raw(&self, project: &str, name: &str, value: &Json) {
        let dirname = if project == "_global" {
            "_global".to_string()
        } else {
            slug(project)
        };
        let directory = self.raw.join(dirname);
        if let Err(error) = fs::create_dir_all(&directory) {
            eprintln!("failed to create {}: {error}", directory.display());
            std::process::exit(1);
        }
        let path = directory.join(format!("{}.json", slug(name)));
        let mut text = to_pretty(value);
        text.push('\n');
        if let Err(error) = fs::write(&path, text) {
            eprintln!("failed to write {}: {error}", path.display());
            std::process::exit(1);
        }
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }

    fn capture<S: AsRef<str>>(&mut self, project: &str, name: &str, args: &[S]) -> Json {
        self.capture_timeout(project, name, args, 180)
    }

    fn capture_timeout<S: AsRef<str>>(
        &mut self,
        project: &str,
        name: &str,
        args: &[S],
        timeout: u64,
    ) -> Json {
        let args: Vec<String> = args.iter().map(|arg| arg.as_ref().to_string()).collect();
        let (ok, data, message) = run_readonly(&args, timeout);
        if ok {
            self.write_raw(project, name, &data);
            data
        } else {
            self.error(project, name, &message);
            Json::Null
        }
    }

    fn audit_iam(&mut self, project: &str, policy: &Json) {
        if !matches!(policy, Json::Obj(_)) {
            return;
        }
        for binding in array_or_empty(policy.get("bindings").unwrap_or(&NULL)) {
            let role = binding.get("role").and_then(Json::as_str).unwrap_or("");
            for member in array_or_empty(binding.get("members").unwrap_or(&NULL)) {
                let Some(member) = member.as_str() else {
                    continue;
                };
                if PUBLIC_MEMBERS.contains(&member) {
                    self.finding(
                        "high",
                        project,
                        "public IAM member",
                        format!("{member} has {role}"),
                    );
                }
                if member.starts_with("serviceAccount:") && HIGH_RISK_ROLES.contains(&role) {
                    self.finding(
                        "high",
                        project,
                        "over-privileged service account",
                        format!("{member} has {role}"),
                    );
                }
            }
        }
    }

    fn audit_asset_iam(&mut self, project: &str, policies: &Json) {
        if !matches!(policies, Json::Arr(_)) {
            return;
        }
        for item in array_or_empty(policies) {
            let policy = item.get("policy").unwrap_or(&NULL);
            let resource = get_default(item, "resource", get_default(item, "name", &EMPTY_STR));
            let resource = py_str(resource);
            for binding in array_or_empty(policy.get("bindings").unwrap_or(&NULL)) {
                let role = binding.get("role").and_then(Json::as_str).unwrap_or("");
                for member in array_or_empty(binding.get("members").unwrap_or(&NULL)) {
                    let Some(member) = member.as_str() else {
                        continue;
                    };
                    if PUBLIC_MEMBERS.contains(&member) {
                        self.finding(
                            "high",
                            project,
                            "public resource IAM",
                            format!("{resource} grants {role} to {member}"),
                        );
                    }
                    if member.starts_with("serviceAccount:") && HIGH_RISK_ROLES.contains(&role) {
                        self.finding(
                            "high",
                            project,
                            "over-privileged resource service account",
                            format!("{resource}: {member} has {role}"),
                        );
                    }
                }
            }
        }
    }

    fn audit_service_accounts(&mut self, project: &str, accounts: &Json) -> Json {
        let mut details: Vec<(String, Json)> = Vec::new();
        if !matches!(accounts, Json::Arr(_)) {
            return Json::Obj(details);
        }
        for account in array_or_empty(accounts) {
            let email = match account.get("email").and_then(Json::as_str) {
                Some(email) if !email.is_empty() => email.to_string(),
                _ => continue,
            };
            let keys = self.capture(
                project,
                &format!("sa_keys_{email}"),
                &[
                    "iam",
                    "service-accounts",
                    "keys",
                    "list",
                    "--iam-account",
                    email.as_str(),
                    "--project",
                    project,
                ],
            );
            let policy = self.capture(
                project,
                &format!("sa_iam_{email}"),
                &[
                    "iam",
                    "service-accounts",
                    "get-iam-policy",
                    email.as_str(),
                    "--project",
                    project,
                ],
            );
            self.audit_iam(project, &policy);
            let keys_for_detail = if truthy(&keys) {
                keys.clone()
            } else {
                Json::Arr(Vec::new())
            };
            details.push((
                email.clone(),
                jobj! { "keys" => keys_for_detail, "iam" => policy },
            ));
            if !matches!(keys, Json::Arr(_)) {
                continue;
            }
            for key in array_or_empty(&keys) {
                if key.get("keyType").and_then(Json::as_str) != Some("USER_MANAGED") {
                    continue;
                }
                if let Some(days) = age_days(key.get("validAfterTime").unwrap_or(&NULL)) {
                    if days > 90 {
                        let severity = if days <= 365 { "medium" } else { "high" };
                        let key_name = key.get("name").and_then(Json::as_str).unwrap_or("");
                        self.finding(
                            severity,
                            project,
                            "old service-account key",
                            format!("{email} key {key_name} is {days} days old"),
                        );
                    }
                }
            }
        }
        Json::Obj(details)
    }

    fn audit_api_keys(&mut self, project: &str, keys: &Json) {
        if !matches!(keys, Json::Arr(_)) {
            return;
        }
        for key in array_or_empty(keys) {
            let name = key.get("name").and_then(Json::as_str).unwrap_or("");
            let display = match key.get("displayName") {
                Some(value) => py_str(value),
                None => name.to_string(),
            };
            let restrictions = key.get("restrictions").unwrap_or(&NULL);
            let targets = array_or_empty(restrictions.get("apiTargets").unwrap_or(&NULL));
            let server = array_or_empty(
                restrictions
                    .get("serverKeyRestrictions")
                    .and_then(|r| r.get("allowedIps"))
                    .unwrap_or(&NULL),
            );
            let browser = array_or_empty(
                restrictions
                    .get("browserKeyRestrictions")
                    .and_then(|r| r.get("allowedReferrers"))
                    .unwrap_or(&NULL),
            );
            if targets.is_empty() && server.is_empty() && browser.is_empty() {
                self.finding(
                    "high",
                    project,
                    "unrestricted API key",
                    format!("{display}: no API targets, IPs, or referrers"),
                );
            } else if targets.is_empty() {
                self.finding(
                    "medium",
                    project,
                    "API key without API target restriction",
                    format!("{display}: any enabled API can be called"),
                );
            }
            if let Some(days) = age_days(key.get("createTime").unwrap_or(&NULL)) {
                if days > 365 {
                    self.finding(
                        "low",
                        project,
                        "old API key",
                        format!("{display}: {days} days old"),
                    );
                }
            }
        }
    }

    fn audit_firewall(&mut self, project: &str, rules: &Json) {
        if !matches!(rules, Json::Arr(_)) {
            return;
        }
        for rule in array_or_empty(rules) {
            if rule.get("disabled").map(truthy).unwrap_or(false) {
                continue;
            }
            let ranges: HashSet<&str> = array_or_empty(rule.get("sourceRanges").unwrap_or(&NULL))
                .iter()
                .filter_map(Json::as_str)
                .collect();
            if !(ranges.contains("0.0.0.0/0") || ranges.contains("::/0")) {
                continue;
            }
            let mut ports: HashSet<i64> = HashSet::new();
            let mut all_ports = false;
            for entry in array_or_empty(rule.get("allowed").unwrap_or(&NULL)) {
                let port_list = array_or_empty(entry.get("ports").unwrap_or(&NULL));
                if port_list.is_empty() {
                    all_ports = true;
                }
                for item in port_list {
                    let Some(text) = item.as_str() else {
                        continue;
                    };
                    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
                        if let Ok(port) = text.parse::<i64>() {
                            ports.insert(port);
                        }
                    } else if let Some((first, last)) = text.split_once('-') {
                        if let (Ok(first), Ok(last)) = (first.parse::<i64>(), last.parse::<i64>()) {
                            for port in first..=last {
                                ports.insert(port);
                            }
                        }
                    }
                }
            }
            let mut hit: Vec<i64> = ports
                .iter()
                .copied()
                .filter(|port| SENSITIVE_PORTS.contains(port))
                .collect();
            hit.sort();
            if !hit.is_empty() || all_ports {
                let name = py_str(rule.get("name").unwrap_or(&NULL));
                let allows = if all_ports {
                    "all ports".to_string()
                } else {
                    format!("{hit:?}")
                };
                self.finding(
                    "high",
                    project,
                    "internet-exposed firewall rule",
                    format!("{name} allows {allows} from 0.0.0.0/0"),
                );
            }
        }
    }

    fn audit_buckets(&mut self, project: &str, buckets: &Json) {
        if !matches!(buckets, Json::Arr(_)) {
            return;
        }
        for bucket in array_or_empty(buckets) {
            let name = match bucket.get("name") {
                Some(value) if truthy(value) => value,
                _ => bucket.get("id").unwrap_or(&NULL),
            };
            if !truthy(name) {
                continue;
            }
            let name = py_str(name);
            let gs = format!("gs://{name}");
            let iam = self.capture(
                project,
                &format!("bucket_iam_{name}"),
                &[
                    "storage",
                    "buckets",
                    "get-iam-policy",
                    gs.as_str(),
                    "--project",
                    project,
                ],
            );
            if matches!(iam, Json::Obj(_)) {
                for binding in array_or_empty(iam.get("bindings").unwrap_or(&NULL)) {
                    for member in array_or_empty(binding.get("members").unwrap_or(&NULL)) {
                        if let Some(member) = member.as_str() {
                            if PUBLIC_MEMBERS.contains(&member) {
                                let role = py_str(binding.get("role").unwrap_or(&NULL));
                                self.finding(
                                    "high",
                                    project,
                                    "public bucket",
                                    format!("gs://{name} grants {role} to {member}"),
                                );
                            }
                        }
                    }
                }
            }
            let ubla = bucket
                .get("iamConfiguration")
                .and_then(|config| config.get("uniformBucketLevelAccess"))
                .and_then(|access| access.get("enabled"));
            if matches!(ubla, Some(Json::Bool(false))) {
                self.finding(
                    "low",
                    project,
                    "bucket without uniform access",
                    format!("gs://{name}"),
                );
            }
        }
    }

    fn audit_logging(&mut self, project: &str, sinks: &Json, policies: &Json) {
        if let Json::Arr(items) = sinks {
            for sink in items {
                if sink.get("disabled").map(truthy).unwrap_or(false) {
                    let name = sink.get("name").and_then(Json::as_str).unwrap_or("");
                    self.finding(
                        "medium",
                        project,
                        "disabled logging sink",
                        name.to_string(),
                    );
                }
            }
        }
        if let Json::Arr(items) = policies {
            for policy in items {
                if matches!(policy.get("enabled"), Some(Json::Bool(false))) {
                    let detail = match policy.get("displayName") {
                        Some(value) => py_str(value),
                        None => py_str(get_default(policy, "name", &EMPTY_STR)),
                    };
                    self.finding("medium", project, "disabled alert policy", detail);
                }
            }
        }
    }

    fn run(&mut self) {
        self.data_set("generated_at", Json::Str(now_iso()));
        let version = self.capture("_global", "gcloud_version", &["version"]);
        self.data_set("gcloud_version", version);
        let account = self.capture("_global", "account", &["config", "get-value", "account"]);
        self.data_set("account", account);
        let organizations = self.capture("_global", "organizations", &["organizations", "list"]);
        self.data_set("organizations", organizations.clone());

        let mut org_details: Vec<(String, Json)> = Vec::new();
        for org in array_or_empty(&organizations) {
            let name = org.get("name").and_then(Json::as_str).unwrap_or("");
            let oid = name.rsplit('/').next().unwrap_or("");
            if oid.is_empty() {
                continue;
            }
            let policy = self.capture(
                "_global",
                &format!("org_iam_{oid}"),
                &["organizations", "get-iam-policy", oid],
            );
            self.audit_iam(&format!("org:{oid}"), &policy);
            let folders = self.capture(
                "_global",
                &format!("folders_{oid}"),
                &[
                    "resource-manager",
                    "folders",
                    "list",
                    "--organization",
                    oid,
                ],
            );
            let mut folder_details: Vec<(String, Json)> = Vec::new();
            for folder in array_or_empty(&folders) {
                let folder_name = folder.get("name").and_then(Json::as_str).unwrap_or("");
                let fid = folder_name.rsplit('/').next().unwrap_or("");
                if fid.is_empty() {
                    continue;
                }
                let folder_policy = self.capture(
                    "_global",
                    &format!("folder_iam_{fid}"),
                    &["resource-manager", "folders", "get-iam-policy", fid],
                );
                self.audit_iam(&format!("folder:{fid}"), &folder_policy);
                folder_details.push((
                    fid.to_string(),
                    jobj! { "folder" => folder.clone(), "iam" => folder_policy },
                ));
            }
            org_details.push((
                oid.to_string(),
                jobj! {
                    "organization" => org.clone(),
                    "iam" => policy,
                    "folders" => Json::Obj(folder_details),
                },
            ));
        }
        self.data_set("organization_details", Json::Obj(org_details));
        let billing_accounts =
            self.capture("_global", "billing_accounts", &["billing", "accounts", "list"]);
        self.data_set("billing_accounts", billing_accounts);

        let projects_json = self.capture("_global", "projects", &["projects", "list"]);
        let mut projects: Vec<Json> = match projects_json {
            Json::Arr(items) => items,
            _ => Vec::new(),
        };
        if !self.projects_filter.is_empty() {
            projects.retain(|project| {
                project
                    .get("projectId")
                    .and_then(Json::as_str)
                    .map(|id| self.projects_filter.contains(id))
                    .unwrap_or(false)
            });
        }
        self.data_set("projects", Json::Arr(projects.clone()));

        let mut project_data: Vec<(String, Json)> = Vec::new();
        for project in &projects {
            let pid = match project.get("projectId").and_then(Json::as_str) {
                Some(pid) if !pid.is_empty() => pid.to_string(),
                _ => continue,
            };
            let mut info: Vec<(String, Json)> =
                vec![("project".to_string(), project.clone())];
            let describe = self.capture(&pid, "describe", &["projects", "describe", pid.as_str()]);
            info.push(("describe".to_string(), describe));
            let iam = self.capture(&pid, "iam", &["projects", "get-iam-policy", pid.as_str()]);
            self.audit_iam(&pid, &iam);
            info.push(("iam".to_string(), iam));

            let services = self.capture(
                &pid,
                "services",
                &["services", "list", "--enabled", "--project", pid.as_str()],
            );
            let mut enabled: HashSet<String> = HashSet::new();
            for service in array_or_empty(&services) {
                if let Some(name) = service
                    .get("config")
                    .and_then(|config| config.get("name"))
                    .and_then(Json::as_str)
                {
                    enabled.insert(name.to_string());
                }
            }
            info.push(("services".to_string(), services));
            let mut enabled_sorted: Vec<String> = enabled.iter().cloned().collect();
            enabled_sorted.sort();
            info.push((
                "enabled_services".to_string(),
                Json::Arr(enabled_sorted.into_iter().map(Json::Str).collect()),
            ));

            let accounts = self.capture(
                &pid,
                "service_accounts",
                &["iam", "service-accounts", "list", "--project", pid.as_str()],
            );
            let key_info = self.audit_service_accounts(&pid, &accounts);
            info.push(("service_accounts".to_string(), accounts));
            info.push(("sa_key_info".to_string(), key_info));

            let api_keys = self.capture(
                &pid,
                "api_keys",
                &["services", "api-keys", "list", "--project", pid.as_str()],
            );
            self.audit_api_keys(&pid, &api_keys);
            info.push(("api_keys".to_string(), api_keys.clone()));

            let billing = self.capture(
                &pid,
                "billing",
                &["billing", "projects", "describe", pid.as_str()],
            );
            if matches!(billing.get("billingEnabled"), Some(Json::Bool(false))) {
                self.finding("low", &pid, "billing disabled", pid.clone());
            }
            info.push(("billing".to_string(), billing));

            // Cloud Asset Inventory can work even when the service is not listed
            // in the project's enabled-services output, so always try it.
            let scope = format!("--scope=projects/{pid}");
            let assets = self.capture_timeout(
                &pid,
                "assets",
                &["asset", "search-all-resources", scope.as_str()],
                300,
            );
            let iam_policies = self.capture_timeout(
                &pid,
                "iam_policies",
                &["asset", "search-all-iam-policies", scope.as_str()],
                300,
            );
            self.audit_asset_iam(&pid, &iam_policies);
            let asset_keys = array_or_empty(&assets)
                .iter()
                .filter(|asset| {
                    asset.get("assetType").and_then(Json::as_str)
                        == Some("apikeys.googleapis.com/Key")
                })
                .count();
            if asset_keys > array_or_empty(&api_keys).len() {
                self.finding(
                    "medium",
                    &pid,
                    "API key restrictions not audited",
                    format!(
                        "{asset_keys} key(s) in asset inventory; API Keys API is disabled or unreadable"
                    ),
                );
            }
            info.push(("assets".to_string(), assets));
            info.push(("iam_policies".to_string(), iam_policies));

            if enabled.contains("logging.googleapis.com") {
                let sinks = self.capture(
                    &pid,
                    "logging_sinks",
                    &["logging", "sinks", "list", "--project", pid.as_str()],
                );
                let metrics = self.capture(
                    &pid,
                    "logging_metrics",
                    &["logging", "metrics", "list", "--project", pid.as_str()],
                );
                info.push(("logging_sinks".to_string(), sinks));
                info.push(("logging_metrics".to_string(), metrics));
            } else {
                info.push(("logging_sinks".to_string(), Json::Null));
                info.push(("logging_metrics".to_string(), Json::Null));
            }

            if enabled.contains("monitoring.googleapis.com") {
                let policies = self.capture(
                    &pid,
                    "alert_policies",
                    &["monitoring", "policies", "list", "--project", pid.as_str()],
                );
                let uptime = self.capture(
                    &pid,
                    "uptime_checks",
                    &[
                        "monitoring",
                        "uptime",
                        "list-configs",
                        "--project",
                        pid.as_str(),
                    ],
                );
                let dashboards = self.capture(
                    &pid,
                    "dashboards",
                    &["monitoring", "dashboards", "list", "--project", pid.as_str()],
                );
                info.push(("alert_policies".to_string(), policies));
                info.push(("uptime_checks".to_string(), uptime));
                info.push(("dashboards".to_string(), dashboards));
            } else {
                info.push(("alert_policies".to_string(), Json::Null));
                info.push(("uptime_checks".to_string(), Json::Null));
                info.push(("dashboards".to_string(), Json::Null));
            }

            {
                let sinks = lookup(&info, "logging_sinks");
                let policies = lookup(&info, "alert_policies");
                self.audit_logging(&pid, sinks, policies);
            }

            if enabled.contains("compute.googleapis.com") {
                let compute_project = self.capture(
                    &pid,
                    "compute_project",
                    &["compute", "project-info", "describe", "--project", pid.as_str()],
                );
                let firewall_rules = self.capture(
                    &pid,
                    "firewall_rules",
                    &[
                        "compute",
                        "firewall-rules",
                        "list",
                        "--project",
                        pid.as_str(),
                    ],
                );
                self.audit_firewall(&pid, &firewall_rules);
                info.push(("compute_project".to_string(), compute_project));
                info.push(("firewall_rules".to_string(), firewall_rules));
            } else {
                info.push(("compute_project".to_string(), Json::Null));
                info.push(("firewall_rules".to_string(), Json::Null));
            }

            if enabled.contains("storage.googleapis.com")
                || enabled.contains("storage-api.googleapis.com")
            {
                let buckets = self.capture(
                    &pid,
                    "buckets",
                    &["storage", "buckets", "list", "--project", pid.as_str()],
                );
                self.audit_buckets(&pid, &buckets);
                info.push(("buckets".to_string(), buckets));
            } else {
                info.push(("buckets".to_string(), Json::Null));
            }

            let extra: [(&str, &str, &[&str]); 9] = [
                (
                    "run_services",
                    "run.googleapis.com",
                    &["run", "services", "list", "--project"],
                ),
                (
                    "gke_clusters",
                    "container.googleapis.com",
                    &["container", "clusters", "list", "--project"],
                ),
                (
                    "sql_instances",
                    "sqladmin.googleapis.com",
                    &["sql", "instances", "list", "--project"],
                ),
                (
                    "pubsub_topics",
                    "pubsub.googleapis.com",
                    &["pubsub", "topics", "list", "--project"],
                ),
                (
                    "pubsub_subscriptions",
                    "pubsub.googleapis.com",
                    &["pubsub", "subscriptions", "list", "--project"],
                ),
                (
                    "dns_zones",
                    "dns.googleapis.com",
                    &["dns", "managed-zones", "list", "--project"],
                ),
                (
                    "artifact_repos",
                    "artifactregistry.googleapis.com",
                    &["artifacts", "repositories", "list", "--project"],
                ),
                (
                    "functions",
                    "cloudfunctions.googleapis.com",
                    &["functions", "list", "--project"],
                ),
                (
                    "secrets",
                    "secretmanager.googleapis.com",
                    &["secrets", "list", "--project"],
                ),
            ];
            for (key, api, base_args) in extra {
                if enabled.contains(api) {
                    let mut args: Vec<String> =
                        base_args.iter().map(|arg| arg.to_string()).collect();
                    args.push(pid.clone());
                    let value = self.capture(&pid, key, &args);
                    info.push((key.to_string(), value));
                } else {
                    info.push((key.to_string(), Json::Null));
                }
            }

            if enabled.contains("bigquery.googleapis.com") {
                let datasets = self.capture_bq(&pid);
                info.push(("bigquery_datasets".to_string(), datasets));
            } else {
                info.push(("bigquery_datasets".to_string(), Json::Null));
            }

            project_data.push((pid, Json::Obj(info)));
        }
        self.data_set("project_data", Json::Obj(project_data));

        self.write_report();
    }

    fn capture_bq(&mut self, project: &str) -> Json {
        let mut command = Command::new("bq");
        command
            .arg("ls")
            .arg(format!("--project_id={project}"))
            .arg("--format=json");
        let (status, stdout, stderr) = match run_with_timeout(command, Duration::from_secs(120)) {
            Ok(Some(result)) => result,
            Ok(None) => {
                self.error(project, "bigquery_datasets", "TimeoutExpired");
                return Json::Null;
            }
            Err(error) => {
                let name = io_error_name(&error);
                self.error(project, "bigquery_datasets", &name);
                return Json::Null;
            }
        };
        if !status.success() {
            let text = if stderr.is_empty() {
                String::from_utf8_lossy(&stdout).into_owned()
            } else {
                String::from_utf8_lossy(&stderr).into_owned()
            };
            let lines: Vec<&str> = text.trim().lines().collect();
            let message = match lines.last() {
                Some(line) => truncate_chars(line, 300),
                None => "bq failed".to_string(),
            };
            self.error(project, "bigquery_datasets", &message);
            return Json::Null;
        }
        let text = String::from_utf8_lossy(&stdout).trim().to_string();
        let data = parse_json(&text).unwrap_or_else(|| Json::Arr(Vec::new()));
        self.write_raw(project, "bigquery_datasets", &data);
        data
    }

    fn write_report(&mut self) {
        let projects: Vec<Json> = match self.data_get("projects") {
            Some(Json::Arr(items)) => items.clone(),
            _ => Vec::new(),
        };
        let project_data: Vec<(String, Json)> = match self.data_get("project_data") {
            Some(Json::Obj(entries)) => entries.clone(),
            _ => Vec::new(),
        };

        let mut total_assets = 0usize;
        let mut asset_types: Vec<(String, usize)> = Vec::new();
        for (_, info) in &project_data {
            if let Json::Arr(assets) = lookup(info.as_obj_slice(), "assets") {
                total_assets += assets.len();
                for asset in assets {
                    let name = asset.get("assetType").and_then(Json::as_str).unwrap_or("unknown");
                    if let Some(entry) = asset_types.iter_mut().find(|(key, _)| key == name) {
                        entry.1 += 1;
                    } else {
                        asset_types.push((name.to_string(), 1));
                    }
                }
            }
        }

        let severity_rank = |severity: &str| match severity {
            "high" => 0,
            "medium" => 1,
            "low" => 2,
            _ => 9,
        };
        self.findings.sort_by(|a, b| {
            (
                severity_rank(&a.severity),
                &a.project,
                &a.title,
            )
                .cmp(&(severity_rank(&b.severity), &b.project, &b.title))
        });

        let mut severity_counts: Vec<(String, usize)> = Vec::new();
        for finding in &self.findings {
            if let Some(entry) = severity_counts
                .iter_mut()
                .find(|(key, _)| key == &finding.severity)
            {
                entry.1 += 1;
            } else {
                severity_counts.push((finding.severity.clone(), 1));
            }
        }
        let count_of = |severity: &str| {
            severity_counts
                .iter()
                .find(|(key, _)| key == severity)
                .map(|(_, count)| *count)
                .unwrap_or(0)
        };

        let summary = jobj! {
            "generated_at" => self.data_get("generated_at").cloned().unwrap_or(Json::Null),
            "account" => self.data_get("account").cloned().unwrap_or(Json::Null),
            "projects" => Json::Num(projects.len().to_string()),
            "assets" => Json::Num(total_assets.to_string()),
            "findings" => Json::Obj(severity_counts.iter().map(|(key, count)| (key.clone(), Json::Num(count.to_string()))).collect()),
            "errors" => Json::Num(self.errors.len().to_string()),
        };
        let summary_path = self.out.join("summary.json");
        let mut summary_text = to_pretty(&summary);
        summary_text.push('\n');
        if let Err(error) = fs::write(&summary_path, summary_text) {
            eprintln!("failed to write {}: {error}", summary_path.display());
            std::process::exit(1);
        }
        let _ = fs::set_permissions(&summary_path, fs::Permissions::from_mode(0o600));

        let mut lines: Vec<String> = vec![
            "# Google Cloud read-only audit".to_string(),
            String::new(),
            format!(
                "- Generated: {}",
                py_str(self.data_get("generated_at").unwrap_or(&NULL))
            ),
            format!(
                "- Account: `{}`",
                py_str(self.data_get("account").unwrap_or(&NULL))
            ),
            format!("- Projects: {}", projects.len()),
            format!("- Assets (Cloud Asset Inventory): {total_assets}"),
            format!(
                "- Findings: high={} medium={} low={}",
                count_of("high"),
                count_of("medium"),
                count_of("low")
            ),
            format!("- Command errors: {}", self.errors.len()),
            String::new(),
            "> This audit is read-only. It never creates, updates, deletes, enables, disables,"
                .to_string(),
            "> or exports credentials. Raw JSON is under `raw/`.".to_string(),
            String::new(),
        ];

        lines.push("## Findings".to_string());
        lines.push(String::new());
        if !self.findings.is_empty() {
            lines.push("| Severity | Project | Finding | Detail |".to_string());
            lines.push("| --- | --- | --- | --- |".to_string());
            for finding in &self.findings {
                lines.push(format!(
                    "| {} | `{}` | {} | {} |",
                    finding.severity, finding.project, finding.title, finding.detail
                ));
            }
        } else {
            lines.push("- No findings.".to_string());
        }
        lines.push(String::new());

        lines.push("## Projects".to_string());
        lines.push(String::new());
        lines.push(
            "| Project | Name | State | Assets | Enabled APIs | SAs | Findings |".to_string(),
        );
        lines.push("| --- | --- | --- | --- | --- | --- | --- |".to_string());
        for project in &projects {
            let pid = project.get("projectId").and_then(Json::as_str).unwrap_or("");
            let info = lookup(&project_data, pid);
            let assets = info.get("assets").unwrap_or(&NULL);
            let accounts = info.get("service_accounts").unwrap_or(&NULL);
            let enabled = info.get("enabled_services").unwrap_or(&NULL);
            let asset_cell = match assets {
                Json::Arr(items) => items.len().to_string(),
                _ => "n/a".to_string(),
            };
            let account_cell = match accounts {
                Json::Arr(items) => items.len().to_string(),
                _ => "n/a".to_string(),
            };
            let project_findings = self
                .findings
                .iter()
                .filter(|finding| finding.project == pid)
                .count();
            lines.push(format!(
                "| `{pid}` | {} | {} | {} | {} | {} | {} |",
                project.get("name").and_then(Json::as_str).unwrap_or(""),
                project
                    .get("lifecycleState")
                    .and_then(Json::as_str)
                    .unwrap_or(""),
                asset_cell,
                array_or_empty(enabled).len(),
                account_cell,
                project_findings
            ));
        }
        lines.push(String::new());

        lines.push("## Organizations and folders".to_string());
        lines.push(String::new());
        let org_details: Vec<(String, Json)> = match self.data_get("organization_details") {
            Some(Json::Obj(entries)) => entries.clone(),
            _ => Vec::new(),
        };
        if !org_details.is_empty() {
            lines.push("| Organization | Folders | IAM bindings |".to_string());
            lines.push("| --- | --- | --- |".to_string());
            for (oid, detail) in &org_details {
                let organization = detail.get("organization").unwrap_or(&NULL);
                let iam = detail.get("iam").unwrap_or(&NULL);
                let folders = detail.get("folders").unwrap_or(&NULL);
                let bindings = if matches!(iam, Json::Obj(_)) {
                    array_or_empty(iam.get("bindings").unwrap_or(&NULL))
                        .len()
                        .to_string()
                } else {
                    "n/a".to_string()
                };
                lines.push(format!(
                    "| `{oid}` {} | {} | {} |",
                    organization
                        .get("displayName")
                        .and_then(Json::as_str)
                        .unwrap_or(""),
                    json_len(folders),
                    bindings
                ));
            }
        } else {
            lines.push("- No accessible organizations.".to_string());
        }
        lines.push(String::new());

        lines.push("## API keys".to_string());
        lines.push(String::new());
        let mut key_rows: Vec<String> = Vec::new();
        for project in &projects {
            let pid = project.get("projectId").and_then(Json::as_str).unwrap_or("");
            let info = lookup(&project_data, pid);
            for key in array_or_empty(info.get("api_keys").unwrap_or(&NULL)) {
                let restrictions = key.get("restrictions").unwrap_or(&NULL);
                let targets = array_or_empty(restrictions.get("apiTargets").unwrap_or(&NULL)).len();
                let ips = array_or_empty(
                    restrictions
                        .get("serverKeyRestrictions")
                        .and_then(|r| r.get("allowedIps"))
                        .unwrap_or(&NULL),
                )
                .len();
                let referrers = array_or_empty(
                    restrictions
                        .get("browserKeyRestrictions")
                        .and_then(|r| r.get("allowedReferrers"))
                        .unwrap_or(&NULL),
                )
                .len();
                let created: String = key
                    .get("createTime")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .chars()
                    .take(10)
                    .collect();
                key_rows.push(format!(
                    "| `{pid}` | {} | {} | {} | {} | {} |",
                    key.get("displayName").and_then(Json::as_str).unwrap_or(""),
                    created,
                    targets,
                    ips,
                    referrers
                ));
            }
        }
        if key_rows.is_empty() {
            lines.push("- No API keys.".to_string());
        } else {
            lines.push("| Project | Name | Created | API targets | IPs | Referrers |".to_string());
            lines.push("| --- | --- | --- | --- | --- | --- |".to_string());
            lines.extend(key_rows);
        }
        lines.push(String::new());

        lines.push("## Service accounts".to_string());
        lines.push(String::new());
        let mut sa_rows: Vec<String> = Vec::new();
        for project in &projects {
            let pid = project.get("projectId").and_then(Json::as_str).unwrap_or("");
            let info = lookup(&project_data, pid);
            for (email, detail) in object_or_empty(info.get("sa_key_info").unwrap_or(&NULL)) {
                let keys = array_or_empty(detail.get("keys").unwrap_or(&NULL));
                let user_keys = keys
                    .iter()
                    .filter(|key| key.get("keyType").and_then(Json::as_str) == Some("USER_MANAGED"))
                    .count();
                sa_rows.push(format!(
                    "| `{pid}` | `{email}` | {} | {} |",
                    keys.len(),
                    user_keys
                ));
            }
        }
        if sa_rows.is_empty() {
            lines.push("- No service accounts.".to_string());
        } else {
            lines.push("| Project | Email | Keys | User-managed keys |".to_string());
            lines.push("| --- | --- | --- | --- |".to_string());
            lines.extend(sa_rows);
        }
        lines.push(String::new());

        lines.push("## Asset types".to_string());
        lines.push(String::new());
        if asset_types.is_empty() {
            lines.push("- No assets (Cloud Asset API disabled or no resources).".to_string());
        } else {
            asset_types.sort_by(|a, b| b.1.cmp(&a.1));
            lines.push("| Asset type | Count |".to_string());
            lines.push("| --- | --- |".to_string());
            for (name, count) in asset_types.iter().take(30) {
                lines.push(format!("| `{name}` | {count} |"));
            }
        }
        lines.push(String::new());

        lines.push("## Per-project detail".to_string());
        lines.push(String::new());
        for project in &projects {
            let pid = project.get("projectId").and_then(Json::as_str).unwrap_or("");
            let info = lookup(&project_data, pid);
            lines.push(format!("### `{pid}`"));
            lines.push(String::new());
            lines.push(format!(
                "- State: {}",
                project
                    .get("lifecycleState")
                    .and_then(Json::as_str)
                    .unwrap_or("unknown")
            ));
            lines.push(format!(
                "- Project number: {}",
                py_str(get_default(project, "projectNumber", &EMPTY_STR))
            ));
            lines.push(format!(
                "- Parent: {}",
                to_compact(get_default(project, "parent", &EMPTY_OBJ))
            ));
            lines.push(format!(
                "- Enabled APIs: {}",
                array_or_empty(info.get("enabled_services").unwrap_or(&NULL)).len()
            ));
            lines.push(format!(
                "- Service accounts: {}",
                json_len(info.get("service_accounts").unwrap_or(&NULL))
            ));
            lines.push(format!(
                "- API keys: {}",
                json_len(info.get("api_keys").unwrap_or(&NULL))
            ));
            lines.push(format!(
                "- Resource IAM policies: {}",
                json_len(info.get("iam_policies").unwrap_or(&NULL))
            ));
            lines.push(format!(
                "- Assets: {}",
                json_len(info.get("assets").unwrap_or(&NULL))
            ));
            let billing = info.get("billing").unwrap_or(&NULL);
            if matches!(billing, Json::Obj(_)) {
                lines.push(format!(
                    "- Billing enabled: {}",
                    py_str(billing.get("billingEnabled").unwrap_or(&NULL))
                ));
            }
            lines.push(format!(
                "- Buckets: {}",
                json_len(info.get("buckets").unwrap_or(&NULL))
            ));
            lines.push(format!(
                "- Firewall rules: {}",
                json_len(info.get("firewall_rules").unwrap_or(&NULL))
            ));
            lines.push(format!(
                "- Alert policies: {}",
                json_len(info.get("alert_policies").unwrap_or(&NULL))
            ));
            lines.push(format!(
                "- Uptime checks: {}",
                json_len(info.get("uptime_checks").unwrap_or(&NULL))
            ));
            lines.push(format!(
                "- Logging sinks: {}",
                json_len(info.get("logging_sinks").unwrap_or(&NULL))
            ));
            let project_findings: Vec<&Finding> = self
                .findings
                .iter()
                .filter(|finding| finding.project == pid)
                .collect();
            if !project_findings.is_empty() {
                lines.push("- Findings:".to_string());
                for finding in project_findings {
                    lines.push(format!(
                        "  - {}: {} — {}",
                        finding.severity, finding.title, finding.detail
                    ));
                }
            }
            lines.push(String::new());
        }

        lines.push("## Errors".to_string());
        lines.push(String::new());
        if self.errors.is_empty() {
            lines.push("- None.".to_string());
        } else {
            lines.push("| Project | Command | Error |".to_string());
            lines.push("| --- | --- | --- |".to_string());
            for error in &self.errors {
                lines.push(format!(
                    "| `{}` | `{}` | {} |",
                    error.get("project").and_then(Json::as_str).unwrap_or(""),
                    error.get("command").and_then(Json::as_str).unwrap_or(""),
                    error.get("error").and_then(Json::as_str).unwrap_or("")
                ));
            }
        }
        lines.push(String::new());

        let report_path = self.out.join("report.md");
        if let Err(error) = fs::write(&report_path, lines.join("\n")) {
            eprintln!("failed to write {}: {error}", report_path.display());
            std::process::exit(1);
        }
        let _ = fs::set_permissions(&report_path, fs::Permissions::from_mode(0o600));
        println!("report: {}", report_path.display());
        println!("summary: {}", self.out.join("summary.json").display());
    }
}

// Helper so a Json object can be viewed as an entry slice without pattern noise.
impl Json {
    fn as_obj_slice(&self) -> &[(String, Json)] {
        match self {
            Json::Obj(entries) => entries,
            _ => &[],
        }
    }
}

// ---------------------------------------------------------------------------
// CLI.
// ---------------------------------------------------------------------------

struct Args {
    projects: Vec<String>,
    out: Option<PathBuf>,
}

fn print_help() {
    println!("usage: gcp-readonly-audit [-h] [--project PROJECT] [--out OUT]");
    println!();
    println!("Read-only Google Cloud audit");
    println!();
    println!("options:");
    println!("  -h, --help         show this help message and exit");
    println!("  --project PROJECT  limit to this project (repeatable)");
    println!("  --out OUT          output directory");
}

fn usage_error(message: &str) -> ! {
    eprintln!("usage: gcp-readonly-audit [-h] [--project PROJECT] [--out OUT]");
    eprintln!("gcp-readonly-audit: error: {message}");
    std::process::exit(2);
}

fn parse_args() -> Args {
    let mut projects = Vec::new();
    let mut out = None;
    let mut iter = env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            "--project" => match iter.next() {
                Some(value) => projects.push(value),
                None => usage_error("argument --project: expected one argument"),
            },
            "--out" => match iter.next() {
                Some(value) => out = Some(PathBuf::from(value)),
                None => usage_error("argument --out: expected one argument"),
            },
            _ if arg.starts_with("--project=") => {
                projects.push(arg["--project=".len()..].to_string());
            }
            _ if arg.starts_with("--out=") => {
                out = Some(PathBuf::from(&arg["--out=".len()..]));
            }
            _ => usage_error(&format!("unrecognized arguments: {arg}")),
        }
    }
    Args { projects, out }
}

fn main() {
    let args = parse_args();
    let default_out = env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".local")
        .join("share")
        .join("gcp-audit");
    let out = args.out.unwrap_or_else(|| default_out.join(now_stamp()));
    let mut audit = Audit::new(out, args.projects);
    audit.run();
}
