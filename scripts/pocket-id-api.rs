#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// Pocket ID 管理 API の最小操作。キーは ~/.config/pocket-id/api-key（0600）
// または POCKET_ID_API_KEY から読む。
//
// キーは Administration -> API Keys で作成（作成者 admin の権限で動作）。
// ヘッダは X-API-KEY。一覧は pagination[page]/pagination[limit] を受ける。

use std::env;
use std::fs;
use std::process::{Command, exit};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let base = env::var("POCKET_ID_URL").unwrap_or_else(|_| "https://id.serpent.pp.ua".to_string());
    let home = env::var("HOME").unwrap_or_default();
    let key_file = env::var("POCKET_ID_KEY_FILE")
        .unwrap_or_else(|_| format!("{home}/.config/pocket-id/api-key"));
    let mut key = env::var("POCKET_ID_API_KEY").unwrap_or_default();
    if key.is_empty() {
        if let Ok(text) = fs::read_to_string(&key_file) {
            key = text.replace('\n', "");
        }
    }
    if key.is_empty() {
        die(&format!(
            "API key not found ({key_file} or POCKET_ID_API_KEY)"
        ));
    }

    let command = env::args().nth(1).unwrap_or_else(|| "verify".to_string());
    match command.as_str() {
        "verify" => {
            let json = fetch_json(&base, &key, "/api/users?pagination[limit]=1");
            match json.get("pagination") {
                Some(pagination) => println!(
                    "ok total_users={}",
                    pagination
                        .get("totalItems")
                        .map(Json::jq)
                        .unwrap_or_else(|| "null".to_string())
                ),
                None => println!(
                    "error: {}",
                    json.get("error")
                        .map(Json::jq)
                        .unwrap_or_else(|| "unknown".to_string())
                ),
            }
        }
        "users" => {
            let json = fetch_json(&base, &key, "/api/users?pagination[limit]=100");
            for item in json.get("data").and_then(Json::as_array).unwrap_or(&[]) {
                println!(
                    "{}\tadmin={}\tdisabled={}",
                    field(item, "email"),
                    field(item, "isAdmin"),
                    field(item, "disabled")
                );
            }
        }
        "clients" => {
            let json = fetch_json(&base, &key, "/api/oidc/clients?pagination[limit]=100");
            for item in json.get("data").and_then(Json::as_array).unwrap_or(&[]) {
                println!(
                    "{}\t{}\tpublic={}\tpkce={}",
                    field(item, "id"),
                    field(item, "name"),
                    field(item, "isPublic"),
                    field(item, "pkceEnabled")
                );
            }
        }
        // OIDC クライアントのセキュリティ設定を監査する（読み取りのみ）。
        "client-audit" => {
            let json = fetch_json(&base, &key, "/api/oidc/clients?pagination[limit]=100");
            println!(
                "{:<38} {:<14} {:<6} {:<6} {:<4} {:<4} {:<4}",
                "id", "name", "public", "pkce", "par", "reau", "skip"
            );
            let mut high = false;
            for item in json.get("data").and_then(Json::as_array).unwrap_or(&[]) {
                let id = field(item, "id");
                let name = field(item, "name");
                let is_public = field(item, "isPublic");
                let pkce = field(item, "pkceEnabled");
                let par = field(item, "requiresPushedAuthorizationRequests");
                let reauth = field(item, "requiresReauthentication");
                let skip = field(item, "skipConsent");
                let callbacks = item
                    .get("callbackUrls")
                    .map(Json::jq)
                    .unwrap_or_else(|| "null".to_string());
                println!(
                    "{id:<38} {name:<14.14} {is_public:<6} {pkce:<6} {par:<4} {reauth:<4} {skip:<4}"
                );
                if is_public == "true" && pkce == "false" {
                    println!("HIGH: {name} is public without PKCE");
                    high = true;
                }
                if par == "true" {
                    println!("HIGH: {name} requires PAR (oauth2-proxy is incompatible)");
                    high = true;
                }
                if callbacks.contains("\"http://")
                    && !(callbacks.contains("http://127.0.0.1")
                        || callbacks.contains("http://localhost"))
                {
                    println!("HIGH: {name} has a non-local http:// callback");
                    high = true;
                }
            }
            println!("result: {}", if high { "HIGH findings" } else { "OK" });
            exit(if high { 1 } else { 0 });
        }
        "api-keys" => {
            let json = fetch_json(&base, &key, "/api/api-keys?pagination[limit]=100");
            for item in json.get("data").and_then(Json::as_array).unwrap_or(&[]) {
                println!(
                    "{}\tcreated={}\tlastUsed={}\texpires={}",
                    field(item, "name"),
                    field(item, "createdAt"),
                    field_or(item, "lastUsedAt", "-"),
                    field(item, "expiresAt")
                );
            }
        }
        "audit" => {
            let json = fetch_json(
                &base,
                &key,
                "/api/audit-logs/all?pagination[limit]=50&sort[column]=createdAt&sort[direction]=desc",
            );
            for item in json.get("data").and_then(Json::as_array).unwrap_or(&[]) {
                println!(
                    "{}\t{}\t{}",
                    field(item, "createdAt"),
                    field(item, "event"),
                    field_or(item, "ipAddress", "-")
                );
            }
        }
        "config" => {
            let json = fetch_json(&base, &key, "/api/application-configuration/all");
            println!("{}", pretty(&json));
        }
        _ => die(&format!(
            "usage: {} {{verify|users|clients|client-audit|api-keys|audit|config}}",
            env::args().next().unwrap_or_default()
        )),
    }
}

fn die(message: &str) -> ! {
    eprintln!("pocket-id-api: {message}");
    exit(1)
}

fn parse_json(text: &str) -> Option<Json> {
    Parser::parse(text)
}

// 非 2xx を明示的に失敗させる（jq が無言で空を返すのを防ぐ）。
fn fetch_json(base: &str, key: &str, path: &str) -> Json {
    let temp = temp_path();
    let output = Command::new("curl")
        .args([
            "-g",
            "-sS",
            "--max-time",
            "20",
            "-H",
            &format!("X-API-KEY: {key}"),
            "-o",
            &temp,
            "-w",
            "%{http_code}",
        ])
        .arg(format!("{base}{path}"))
        .output();
    let code = match output {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => "000".to_string(),
    };
    let body = fs::read(&temp).unwrap_or_default();
    let _ = fs::remove_file(&temp);
    if code != "200" {
        let detail = parse_json(&String::from_utf8_lossy(&body))
            .and_then(|json| {
                json.get("code")
                    .or_else(|| json.get("error"))
                    .map(Json::jq)
            })
            .unwrap_or_default();
        eprintln!("pocket-id-api: HTTP {code} {detail}");
        exit(1);
    }
    match parse_json(&String::from_utf8_lossy(&body)) {
        Some(json) => json,
        None => {
            eprintln!("pocket-id-api: invalid JSON response");
            exit(1)
        }
    }
}

fn temp_path() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    env::temp_dir()
        .join(format!("pocket-id-api-{}-{nanos}", std::process::id()))
        .to_string_lossy()
        .to_string()
}

fn field(value: &Json, key: &str) -> String {
    value.get(key).map(Json::jq).unwrap_or_else(|| "null".to_string())
}

// jq の `.key // "default"`（null と false だけが既定値に落ちる）。
fn field_or(value: &Json, key: &str, fallback: &str) -> String {
    match value.get(key) {
        Some(Json::Null) | Some(Json::Bool(false)) | None => fallback.to_string(),
        Some(other) => other.jq(),
    }
}

fn quote(value: &str) -> String {
    let mut result = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            c if (c as u32) < 0x20 => result.push_str(&format!("\\u{:04x}", c as u32)),
            c => result.push(c),
        }
    }
    result.push('"');
    result
}

fn pretty(value: &Json) -> String {
    let mut out = String::new();
    write_pretty(value, 0, &mut out);
    out
}

fn write_pretty(value: &Json, indent: usize, out: &mut String) {
    match value {
        Json::Array(items) if !items.is_empty() => {
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                push_indent(out, indent + 1);
                write_pretty(item, indent + 1, out);
                if index + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_indent(out, indent);
            out.push(']');
        }
        Json::Object(entries) if !entries.is_empty() => {
            out.push_str("{\n");
            for (index, (key, item)) in entries.iter().enumerate() {
                push_indent(out, indent + 1);
                out.push_str(&quote(key));
                out.push_str(": ");
                write_pretty(item, indent + 1, out);
                if index + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_indent(out, indent);
            out.push('}');
        }
        other => out.push_str(&other.compact()),
    }
}

fn push_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push_str("  ");
    }
}

// 最小限の JSON パーサ（std のみ）。
#[derive(Clone, Debug)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    // jq の文字列補間と同じ表現（文字列は生、bool/数値/null はリテラル）。
    fn jq(&self) -> String {
        match self {
            Json::Null => "null".to_string(),
            Json::Bool(value) => value.to_string(),
            Json::Number(value) => value.clone(),
            Json::Str(value) => value.clone(),
            Json::Array(items) => {
                let inner: Vec<String> = items.iter().map(Json::compact).collect();
                format!("[{}]", inner.join(","))
            }
            Json::Object(entries) => {
                let inner: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| format!("{}:{}", quote(key), value.compact()))
                    .collect();
                format!("{{{}}}", inner.join(","))
            }
        }
    }

    fn compact(&self) -> String {
        match self {
            Json::Str(value) => quote(value),
            other => other.jq(),
        }
    }
}

struct Parser {
    chars: Vec<char>,
    position: usize,
}

impl Parser {
    fn parse(text: &str) -> Option<Json> {
        let mut parser = Parser {
            chars: text.chars().collect(),
            position: 0,
        };
        let value = parser.value()?;
        parser.skip_ws();
        if parser.position == parser.chars.len() {
            Some(value)
        } else {
            None
        }
    }

    fn skip_ws(&mut self) {
        while matches!(
            self.chars.get(self.position).copied(),
            Some(' ') | Some('\t') | Some('\n') | Some('\r')
        ) {
            self.position += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn expect(&mut self, expected: char) -> Option<()> {
        if self.peek()? == expected {
            self.position += 1;
            Some(())
        } else {
            None
        }
    }

    fn value(&mut self) -> Option<Json> {
        self.skip_ws();
        match self.peek()? {
            'n' => {
                self.literal("null")?;
                Some(Json::Null)
            }
            't' => {
                self.literal("true")?;
                Some(Json::Bool(true))
            }
            'f' => {
                self.literal("false")?;
                Some(Json::Bool(false))
            }
            '"' => self.string().map(Json::Str),
            '[' => self.array(),
            '{' => self.object(),
            _ => self.number(),
        }
    }

    fn literal(&mut self, text: &str) -> Option<()> {
        for expected in text.chars() {
            if self.peek()? != expected {
                return None;
            }
            self.position += 1;
        }
        Some(())
    }

    fn string(&mut self) -> Option<String> {
        self.expect('"')?;
        let mut result = String::new();
        loop {
            let ch = self.peek()?;
            self.position += 1;
            match ch {
                '"' => return Some(result),
                '\\' => {
                    let escape = self.peek()?;
                    self.position += 1;
                    match escape {
                        '"' => result.push('"'),
                        '\\' => result.push('\\'),
                        '/' => result.push('/'),
                        'b' => result.push('\u{0008}'),
                        'f' => result.push('\u{000c}'),
                        'n' => result.push('\n'),
                        'r' => result.push('\r'),
                        't' => result.push('\t'),
                        'u' => {
                            let mut code = self.hex4()?;
                            if (0xD800..0xDC00).contains(&code)
                                && self.peek() == Some('\\')
                                && self.chars.get(self.position + 1) == Some(&'u')
                            {
                                let saved = self.position;
                                self.position += 2;
                                match self.hex4() {
                                    Some(low) if (0xDC00..0xE000).contains(&low) => {
                                        code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                    }
                                    _ => self.position = saved,
                                }
                            }
                            result.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        _ => return None,
                    }
                }
                _ => result.push(ch),
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..4 {
            value = value * 16 + self.peek()?.to_digit(16)?;
            self.position += 1;
        }
        Some(value)
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.position;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.' | 'e' | 'E') {
                self.position += 1;
            } else {
                break;
            }
        }
        if self.position == start {
            None
        } else {
            Some(Json::Number(self.chars[start..self.position].iter().collect()))
        }
    }

    fn array(&mut self) -> Option<Json> {
        self.expect('[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.position += 1;
            return Some(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.peek()? {
                ',' => self.position += 1,
                ']' => {
                    self.position += 1;
                    return Some(Json::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn object(&mut self) -> Option<Json> {
        self.expect('{')?;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.position += 1;
            return Some(Json::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            self.expect(':')?;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek()? {
                ',' => self.position += 1,
                '}' => {
                    self.position += 1;
                    return Some(Json::Object(entries));
                }
                _ => return None,
            }
        }
    }
}
