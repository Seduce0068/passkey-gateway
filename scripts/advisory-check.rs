#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// ゲート基盤の依存（Caddy/oauth2-proxy/Pocket ID）の最新版・advisory を月次確認する。
// 元: advisory-check.sh（advisory_parse.py の解析は同一ロジックを内蔵）

use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use std::process::Command;

// ---------------------------------------------------------------------------
// JSON（std のみ）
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

    fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self {
            Some(s)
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
        self.pos += 1; // '{'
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
        self.pos += 1; // '['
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
// advisory 判定（advisory_parse.py と同一）
// ---------------------------------------------------------------------------

fn nums(value: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in value.chars() {
        if c.is_ascii_digit() {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(cur.parse().unwrap_or(0));
            cur.clear();
            if out.len() == 3 {
                return out;
            }
        }
    }
    if !cur.is_empty() && out.len() < 3 {
        out.push(cur.parse().unwrap_or(0));
    }
    out
}

fn semver_matches(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            if let Some((matched, len)) = match_semver(&bytes[i..]) {
                out.push(matched);
                i += len;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn match_semver(bytes: &[u8]) -> Option<(String, usize)> {
    let mut i = 0;
    for part in 0..3 {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        if part < 2 {
            if bytes.get(i) != Some(&b'.') {
                return None;
            }
            i += 1;
        }
    }
    let text = std::str::from_utf8(&bytes[..i]).ok()?.to_string();
    Some((text, i))
}

fn str_or_none(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(s)) => s.clone(),
        _ => "None".to_string(),
    }
}

fn advisory_summary(body: &str, pinned: &str) -> String {
    let data = match parse_json(body) {
        Some(value) => value,
        None => return "取得失敗".to_string(),
    };
    let mut flagged: Vec<String> = Vec::new();
    if let Some(advisories) = data.as_arr() {
        for advisory in advisories {
            let vulnerabilities = advisory
                .get("vulnerabilities")
                .and_then(|v| v.as_arr())
                .unwrap_or(&[]);
            for vuln in vulnerabilities {
                let patched = vuln
                    .get("patched_versions")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                for patched_version in semver_matches(patched) {
                    let current = nums(pinned);
                    if !current.is_empty() && current < nums(&patched_version) {
                        flagged.push(format!(
                            "{}:{}(patched {})",
                            str_or_none(advisory.get("ghsa_id")),
                            str_or_none(advisory.get("severity")),
                            patched_version
                        ));
                        break;
                    }
                }
            }
        }
    }
    if flagged.is_empty() {
        "none".to_string()
    } else {
        flagged[..flagged.len().min(4)].join(",")
    }
}

// ---------------------------------------------------------------------------
// 補助
// ---------------------------------------------------------------------------

fn run_stdout(cmd: &str, args: &[&str]) -> String {
    match Command::new(cmd).args(args).output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    }
}

fn date_is() -> String {
    run_stdout("date", &["-Is"]).trim().to_string()
}

fn append(path: &str, text: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(text.as_bytes());
    }
}

fn read_or_empty(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// `grep -oE '^KEY=.*' | cut -d= -f2-` 相当（最初の一致行）。
fn env_file_value(path: &str, key: &str) -> String {
    let prefix = format!("{}=", key);
    for line in read_or_empty(path).lines() {
        if let Some(rest) = line.strip_prefix(&prefix) {
            return rest.to_string();
        }
    }
    String::new()
}

/// 最初に現れる `prefix + \d+\.\d+\.\d+` のバージョン部分。
fn first_version(hay: &str, prefix: &str) -> String {
    let mut from = 0;
    while let Some(pos) = hay[from..].find(prefix) {
        let start = from + pos + prefix.len();
        if let Some(version) = match_version(&hay.as_bytes()[start..]) {
            return version;
        }
        from = start;
    }
    String::new()
}

fn match_version(bytes: &[u8]) -> Option<String> {
    let mut i = 0;
    for part in 0..3 {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        if part < 2 {
            if bytes.get(i) != Some(&b'.') {
                return None;
            }
            i += 1;
        }
    }
    std::str::from_utf8(&bytes[..i]).ok().map(|s| s.to_string())
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let log = format!("{}/docs/advisory-check.log", root);
    let token = env_file_value(&format!("{}/.config/opencode/dsh.env", home), "GITHUB_MCP_TOKEN");
    let timestamp = date_is();

    if token.is_empty() {
        let message = format!("{} SKIP: tokenなし", timestamp);
        println!("{}", message);
        append(&log, &format!("{}\n", message));
        return;
    }

    // 現行スタックの compose を参照する（compose.staging.yaml は退役済み）
    let compose = read_or_empty(&format!("{}/trial/compose.trial.yaml", root));
    let compose_reg = read_or_empty(&format!("{}/register/compose.register.yaml", root));
    let pinned_caddy = first_version(&compose, "caddy:");
    let pinned_oauth = first_version(&compose, "oauth2-proxy:v");
    let pinned_pocket = first_version(&compose_reg, "pocket-id:v");

    let repos: [(&str, &str, &str); 3] = [
        ("caddy", "caddyserver/caddy", pinned_caddy.as_str()),
        ("oauth2-proxy", "oauth2-proxy/oauth2-proxy", pinned_oauth.as_str()),
        ("pocket-id", "pocket-id/pocket-id", pinned_pocket.as_str()),
    ];

    let auth = format!("Authorization: Bearer {}", token);
    let mut output = format!("== advisory check {}\n", timestamp);
    let mut fail = false;

    for (name, repo, pinned) in repos {
        let latest_body = run_stdout(
            "curl",
            &[
                "-q",
                "-s",
                "--max-time",
                "15",
                "-H",
                &auth,
                "-H",
                "Accept: application/vnd.github+json",
                &format!("https://api.github.com/repos/{}/releases/latest", repo),
            ],
        );
        let latest = parse_json(&latest_body)
            .and_then(|v| v.get("tag_name").and_then(|t| t.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| "?".to_string());
        let latest = latest.trim_start_matches('v').to_string();

        let advisories_body = run_stdout(
            "curl",
            &[
                "-q",
                "-s",
                "--max-time",
                "20",
                "-H",
                &auth,
                "-H",
                "Accept: application/vnd.github+json",
                &format!("https://api.github.com/repos/{}/security-advisories?per_page=30", repo),
            ],
        );
        let warn = advisory_summary(&advisories_body, pinned);
        if warn != "none" && warn != "取得失敗" {
            fail = true;
        }
        output.push_str(&format!(
            "  {:<14} pinned={:<8} latest={:<8} advisory={}\n",
            name,
            if pinned.is_empty() { "?" } else { pinned },
            latest,
            warn
        ));
    }

    print!("{}", output);
    append(&log, &output);
    std::process::exit(if fail { 1 } else { 0 });
}
