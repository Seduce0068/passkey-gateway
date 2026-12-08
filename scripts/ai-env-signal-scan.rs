#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// Collect weekly AI-environment signals (releases and issues) via gh.
// 元: ai-env-signal-scan.py
//
// Read-only. Writes a Markdown digest under ~/.local/share/ai-env-review/signals/.
// No secrets are printed or written. Judgment is left to the weekly Triage.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const REPOS: &[&str] = &[
    "sst/opencode",
    "deepseek-ai/deepseek-harness",
    "modelcontextprotocol/modelcontextprotocol",
];
const ISSUE_QUERIES: &[(&str, &str)] = &[
    ("sst/opencode", "best practice"),
    ("sst/opencode", "anti-pattern"),
    ("modelcontextprotocol/modelcontextprotocol", "best practice"),
];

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

    fn as_bool(&self) -> Option<bool> {
        if let Json::Bool(b) = self {
            Some(*b)
        } else {
            None
        }
    }

    /// Python の真偽値判定。
    fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(items) => !items.is_empty(),
            Json::Obj(fields) => !fields.is_empty(),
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

enum GhJson {
    Data(Json),
    Err(String),
}

fn gh_json(args: &[String]) -> GhJson {
    let out = match Command::new("gh").args(args).output() {
        Ok(out) => out,
        Err(exc) => {
            eprintln!("{}", exc);
            std::process::exit(1);
        }
    };
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let text = if !stderr.trim().is_empty() { stderr } else { stdout };
        let trimmed = text.trim();
        let short: String = trimmed.chars().take(200).collect();
        return GhJson::Err(short);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let text = if stdout.is_empty() { "[]" } else { &stdout };
    match parse_json(text) {
        Some(value) => GhJson::Data(value),
        None => GhJson::Err("JSONDecodeError".to_string()),
    }
}

fn script_dir() -> PathBuf {
    if let Some(path) = env::var_os("RUST_SCRIPT_PATH") {
        if let Some(parent) = PathBuf::from(path).parent() {
            return parent.to_path_buf();
        }
    }
    if let Some(arg0) = env::args_os().next() {
        let p = PathBuf::from(arg0);
        if p.extension().map(|e| e == "rs").unwrap_or(false) {
            if let Some(parent) = p.parent() {
                return parent.to_path_buf();
            }
        }
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn snapshot_path() -> Option<PathBuf> {
    let name = "model-catalog-snapshot.py";
    let mut candidates = vec![script_dir()];
    if let Ok(cwd) = env::current_dir() {
        candidates.push(cwd.join("scripts"));
        candidates.push(cwd);
    }
    if let Some(home) = env::var_os("HOME") {
        candidates.push(
            PathBuf::from(home).join("document/deepseek-harness/default-workspace/passkey-gateway/scripts"),
        );
    }
    candidates.into_iter().map(|dir| dir.join(name)).find(|p| p.is_file())
}

fn jstr(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(s)) => s.clone(),
        Some(Json::Null) | None => "None".to_string(),
        Some(other) => format!("{:?}", other),
    }
}

fn main() {
    let now_iso = Command::new("date")
        .arg("+%Y-%m-%dT%H:%M:%S%:z")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let iso_week = Command::new("date")
        .arg("+%G-%V")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "1970-01".to_string());
    let (year, week) = match iso_week.split_once('-') {
        Some((y, w)) => (y.to_string(), w.parse::<u32>().unwrap_or(1)),
        None => ("1970".to_string(), 1),
    };
    let week_tag = format!("{}-W{:02}", year, week);

    let out_dir = PathBuf::from(env::var_os("HOME").unwrap_or_default())
        .join(".local/share/ai-env-review/signals");
    let _ = fs::create_dir_all(&out_dir);
    let path = out_dir.join(format!("{}.md", week_tag));

    let mut lines: Vec<String> = vec![
        format!("# Weekly AI environment signals {}", week_tag),
        String::new(),
        format!("Generated: {}", now_iso),
        String::new(),
        "## Releases".to_string(),
        String::new(),
    ];

    for repo in REPOS {
        let data = gh_json(&[
            "release".into(),
            "list".into(),
            "-R".into(),
            (*repo).into(),
            "--limit".into(),
            "5".into(),
            "--json".into(),
            "tagName,name,publishedAt,isPrerelease".into(),
        ]);
        lines.push(format!("### {}", repo));
        lines.push(String::new());
        match data {
            GhJson::Err(err) => lines.push(format!("- ERROR: {}", err)),
            GhJson::Data(value) if !value.truthy() => lines.push("- no releases".to_string()),
            GhJson::Data(value) => {
                for rel in value.as_arr().unwrap_or(&[]) {
                    let pre = if rel.get("isPrerelease").and_then(|v| v.as_bool()).unwrap_or(false) {
                        " (pre-release)"
                    } else {
                        ""
                    };
                    let published = rel
                        .get("publishedAt")
                        .and_then(|v| v.as_str())
                        .map(|s| s.chars().take(10).collect::<String>())
                        .unwrap_or_default();
                    let name = match rel.get("name") {
                        Some(Json::Str(s)) => s.clone(),
                        _ => String::new(),
                    };
                    lines.push(format!("- `{}` {}{} — {}", jstr(rel.get("tagName")), published, pre, name));
                }
            }
        }
        lines.push(String::new());
    }

    lines.push("## Issues / Discussions".to_string());
    lines.push(String::new());
    for (repo, query) in ISSUE_QUERIES {
        let data = gh_json(&[
            "issue".into(),
            "list".into(),
            "-R".into(),
            (*repo).into(),
            "--search".into(),
            (*query).into(),
            "--limit".into(),
            "3".into(),
            "--json".into(),
            "title,url,updatedAt".into(),
        ]);
        lines.push(format!("### {} — {}", repo, query));
        lines.push(String::new());
        match data {
            GhJson::Err(err) => {
                if err.contains("disabled issues") {
                    lines.push("- issues disabled".to_string());
                } else {
                    lines.push(format!("- ERROR: {}", err));
                }
            }
            GhJson::Data(value) if !value.truthy() => lines.push("- no results".to_string()),
            GhJson::Data(value) => {
                for item in value.as_arr().unwrap_or(&[]) {
                    let updated = item
                        .get("updatedAt")
                        .and_then(|v| v.as_str())
                        .map(|s| s.chars().take(10).collect::<String>())
                        .unwrap_or_default();
                    lines.push(format!(
                        "- {} — {} ({})",
                        jstr(item.get("title")),
                        jstr(item.get("url")),
                        updated
                    ));
                }
            }
        }
        lines.push(String::new());
    }

    lines.push("## Model catalog diff".to_string());
    lines.push(String::new());
    match snapshot_path() {
        None => lines.push("- ERROR: FileNotFoundError".to_string()),
        Some(snapshot) => {
            match Command::new("python3").arg(&snapshot).output() {
                Err(exc) => lines.push(format!("- ERROR: {}", exc.kind())),
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let output: Vec<&str> = stdout.trim().lines().collect();
                    if !output.is_empty() {
                        let start = output.len().saturating_sub(4);
                        for line in &output[start..] {
                            lines.push(format!("- {}", line));
                        }
                    }
                    if !out.status.success() {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        let text = if stderr.trim().is_empty() { stdout.to_string() } else { stderr.to_string() };
                        let detail: Vec<&str> = text.trim().lines().collect();
                        match detail.last() {
                            Some(last) => lines.push(format!("- ERROR: {}", last)),
                            None => lines.push(format!(
                                "- ERROR: {}",
                                out.status.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".to_string())
                            )),
                        }
                    }
                }
            }
        }
    }
    lines.push(String::new());

    for line in [
        "## Triage",
        "",
        "- [ ] 公式の変更を確認した",
        "- [ ] コミュニティの主張を一次情報で裏付けした",
        "- [ ] 0〜3 件に絞り、`docs/ai-env-improvement-log.md` に記録した",
        "- [ ] 週次では採用を決めず、watch / test / reject のいずれかにした",
        "- [ ] セキュリティ・認証・決済・データ破壊はセキュリティレビューへ回した",
        "- [ ] キャンペーン枠は低リスク作業だけに限定し、終了日を決めた",
        "",
    ] {
        lines.push(line.to_string());
    }

    let _ = fs::write(&path, lines.join("\n"));
    println!("signal digest: {}", path.display());
}
