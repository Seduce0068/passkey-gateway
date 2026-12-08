#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// 個人GitHubリポジトリ全体のレビュー（読み取り専用）。
// 元: github-repo-review.py
//
// - リポジトリメタデータ / README・LICENSE・CI・テスト・lockfile
// - publicリポジトリの危険なGitHub Actions / secret-scanning・dependabotアラート
// - ローカルcloneの状態（未コミット・未push・追跡秘匿ファイル）
// 出力: docs/github-personal-repo-review-<date>.md
//
// std のみのため HTTPS は curl、JSON は同梱の最小パーサで処理する。

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

static TOKEN: OnceLock<String> = OnceLock::new();

// ---------------------------------------------------------------------------
// 最小 JSON パーサ（std のみ）
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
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

    fn as_i64(&self) -> Option<i64> {
        if let Json::Num(n) = self {
            Some(*n as i64)
        } else {
            None
        }
    }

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
// 共通ヘルパ
// ---------------------------------------------------------------------------

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

fn read_text_lossy(path: &Path) -> String {
    let raw = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&raw).into_owned()
}

fn git(p: &Path, timeout: u64, args: &[&str]) -> String {
    let out = Command::new("timeout")
        .arg(timeout.to_string())
        .arg("git")
        .arg("-C")
        .arg(p)
        .args(args)
        .output();
    match out {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

fn config_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn token() -> Result<String, String> {
    let path = home().join(".config/opencode/dsh.env");
    let text = fs::read_to_string(path).map_err(|_| "GITHUB_MCP_TOKEN not found".to_string())?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("GITHUB_MCP_TOKEN=") {
            return Ok(rest.trim().to_string());
        }
    }
    Err("GITHUB_MCP_TOKEN not found".to_string())
}

/// urllib.request 相当（curl。トークンは argv に出さず設定として stdin で渡す）。
fn api(path: &str) -> (i32, Option<Json>) {
    let token = TOKEN.get().cloned().unwrap_or_default();
    let url = format!("https://api.github.com{}", path);
    let mut cmd = Command::new("timeout");
    cmd.arg("20").arg("curl");
    cmd.args([
        "-sS", "-L", "-K", "-", "-w", "\n%{http_code}", "--max-time", "20", "-H",
        "Accept: application/vnd.github+json", "-H", "User-Agent: dsh-repo-review", &url,
    ]);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(_) => return (0, None),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let header = format!("header = \"Authorization: Bearer {}\"\n", config_escape(&token));
        let _ = stdin.write_all(header.as_bytes());
    }
    let out = match child.wait_with_output() {
        Ok(out) => out,
        Err(_) => return (0, None),
    };
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, code) = match stdout.rsplit_once('\n') {
        Some((body, code)) => (body.to_string(), code.trim().to_string()),
        None => (stdout.clone(), "000".to_string()),
    };
    let code: i32 = code.parse().unwrap_or(0);
    if code == 0 || code >= 400 {
        return (code, None);
    }
    if body.trim().is_empty() || body.trim() == "null" {
        return (code, None);
    }
    match parse_json(&body) {
        Some(Json::Null) | None => (0, None),
        Some(value) => (code, Some(value)),
    }
}

fn py_opt(value: &Option<String>) -> String {
    match value {
        Some(v) => v.clone(),
        None => "None".to_string(),
    }
}

// ---------------------------------------------------------------------------
// パターン判定
// ---------------------------------------------------------------------------

fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// (^|/)(\.env(\..+)?|\.npmrc|\.pypirc|\.netrc|id_(rsa|ed25519|ecdsa)|.*\.(pem|key|p12|pfx)|.*\.(token|secret))$
fn sensitive(path: &str) -> bool {
    let base = basename(path).to_lowercase();
    if base.starts_with(".env") && (base == ".env" || base[4..].starts_with('.')) {
        return true;
    }
    if matches!(base.as_str(), ".npmrc" | ".pypirc" | ".netrc") {
        return true;
    }
    if matches!(base.as_str(), "id_rsa" | "id_ed25519" | "id_ecdsa") {
        return true;
    }
    [".pem", ".key", ".p12", ".pfx", ".token", ".secret"].iter().any(|s| base.ends_with(s))
}

fn count_run(bytes: &[u8], start: usize, allowed: fn(u8) -> bool) -> usize {
    let mut i = start;
    while i < bytes.len() && allowed(bytes[i]) {
        i += 1;
    }
    i - start
}

/// ghp_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9]{24,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----
fn secret_match(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"ghp_") {
            let n = count_run(b, i + 4, |c| c.is_ascii_alphanumeric());
            if n >= 30 {
                return Some(text[i..i + 4 + n].to_string());
            }
        }
        if rest.starts_with(b"github_pat_") {
            let n = count_run(b, i + 11, |c| c.is_ascii_alphanumeric() || c == b'_');
            if n >= 20 {
                return Some(text[i..i + 11 + n].to_string());
            }
        }
        if rest.starts_with(b"sk-") {
            let n = count_run(b, i + 3, |c| c.is_ascii_alphanumeric());
            if n >= 24 {
                return Some(text[i..i + 3 + n].to_string());
            }
        }
        if rest.starts_with(b"AKIA") {
            let n = count_run(b, i + 4, |c| c.is_ascii_uppercase() || c.is_ascii_digit());
            if n >= 16 {
                return Some(text[i..i + 4 + 16].to_string());
            }
        }
        if rest.starts_with(b"-----BEGIN ") {
            let marker = b"PRIVATE KEY-----";
            let mut j = b.len();
            while j >= i + 11 + marker.len() {
                let start = j - marker.len();
                if b[start..j] == *marker
                    && b[i + 11..start].iter().all(|c| c.is_ascii_uppercase() || *c == b' ')
                {
                    return Some(text[i..j].to_string());
                }
                j -= 1;
            }
        }
        i += 1;
    }
    None
}

fn lockfile(path: &str) -> bool {
    const NAMES: &[&str] = &[
        "Cargo.lock", "package-lock.json", "pnpm-lock.yaml", "yarn.lock", "poetry.lock",
        "Pipfile.lock", "go.sum",
    ];
    NAMES.contains(&basename(path).as_str())
}

fn test_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let in_dir = path
        .split('/')
        .any(|part| part == "test" || part == "tests" || part == "__tests__");
    let _ = lower;
    in_dir || path.contains("_test.") || path.contains(".test.") || path.contains("_spec.")
}

fn code_file(path: &str) -> bool {
    const EXTS: &[&str] = &[
        ".rs", ".ts", ".tsx", ".js", ".jsx", ".py", ".go", ".sh", ".c", ".cpp", ".java", ".kt",
        ".toml",
    ];
    let lower = path.to_lowercase();
    EXTS.iter().any(|ext| lower.ends_with(ext))
}

fn strip_yaml_comments(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        let line = match line.find(" #") {
            Some(idx) => &line[..idx],
            None => line,
        };
        out.push(line.to_string());
    }
    out.join("\n")
}

fn base64_decode(input: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for b in input.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

/// urllib.parse.quote(wf)（safe='/'）
fn quote_path(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn curl_has_pipe_shell(text: &str) -> bool {
    for line in text.lines() {
        let Some(curl) = line.find("curl") else { continue };
        let rest = &line[curl..];
        for (idx, _) in rest.match_indices('|') {
            let after = rest[idx + 1..].trim_start();
            if after.starts_with("sh") || after.starts_with("bash") {
                return true;
            }
        }
    }
    false
}

fn uses_branch_pin(text: &str) -> bool {
    let bytes = text.as_bytes();
    let needle = b"uses:";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let owner_start = j;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'_' | b'.' | b'-')) {
                j += 1;
            }
            if j == owner_start || bytes.get(j) != Some(&b'/') {
                i += 1;
                continue;
            }
            j += 1;
            let repo_start = j;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'_' | b'.' | b'-')) {
                j += 1;
            }
            if j == repo_start || bytes.get(j) != Some(&b'@') {
                i += 1;
                continue;
            }
            j += 1;
            for pin in ["master", "main", "HEAD"] {
                if text[j..].starts_with(pin) {
                    let end = j + pin.len();
                    let boundary = text[end..].chars().next().map(|c| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(true);
                    if boundary {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

fn permissions_write_all(text: &str) -> bool {
    let mut hay = text;
    while let Some(idx) = hay.find("permissions:") {
        let rest = &hay[idx + "permissions:".len()..];
        if rest.trim_start().starts_with("write-all") {
            return true;
        }
        hay = &hay[idx + "permissions:".len()..];
    }
    false
}

fn title_interpolation(text: &str) -> bool {
    let mut start = 0;
    while let Some(idx) = text[start..].find("${{") {
        let begin = start + idx + 3;
        let rest = text[begin..].trim_start();
        if rest.starts_with("github.event.") {
            if let Some(end) = rest.find("}}") {
                let segment = &rest[..end];
                if segment.contains("title") {
                    return true;
                }
            }
        }
        start = begin;
    }
    false
}

fn risky_patterns(text: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    if text.contains("pull_request_target") {
        out.push("pull_request_target");
    }
    if permissions_write_all(text) {
        out.push("write-all permissions");
    }
    if uses_branch_pin(text) {
        out.push("action pinned to branch");
    }
    if curl_has_pipe_shell(text) {
        out.push("curl pipe shell");
    }
    if title_interpolation(text) {
        out.push("github.event.*title interpolation");
    }
    out
}

/// re.search(r'github\.com[:/]([^/]+/[^/.]+)', url)
fn github_slug(url: &str) -> Option<String> {
    let idx = url.find("github.com")?;
    let rest = &url[idx + "github.com".len()..];
    let mut chars = rest.chars();
    match chars.next()? {
        ':' | '/' => {}
        _ => return None,
    }
    let rest = &rest[1..];
    let owner: String = rest.chars().take_while(|c| *c != '/').collect();
    if owner.is_empty() {
        return None;
    }
    let after = &rest[owner.len() + 1..];
    let repo: String = after.chars().take_while(|c| *c != '/' && *c != '.').collect();
    if repo.is_empty() {
        return None;
    }
    Some(format!("{}/{}", owner, repo))
}

// ---------------------------------------------------------------------------
// データ
// ---------------------------------------------------------------------------

enum Dependabot {
    Count(i64),
    Err(String),
}

struct Row {
    name: String,
    private: bool,
    fork: bool,
    archived: bool,
    default_branch: String,
    pushed: String,
    size_kb: i64,
    language: Option<String>,
    description: Option<String>,
    readme: bool,
    license_file: bool,
    ci: Vec<String>,
    tests: usize,
    lockfiles: Vec<String>,
    protection: Option<String>,
    secret_alerts: Option<usize>,
    secret_types: Vec<String>,
    dependabot: Option<Dependabot>,
    parent: Option<String>,
    risky: Vec<String>,
    risky_high: Vec<String>,
    local: Option<String>,
    dirty: usize,
    ahead: i64,
    tracked_sensitive: Vec<String>,
    tracked_secret_values: Vec<(String, String)>,
    docs_only: bool,
}

fn string_field(value: Option<&Json>) -> Option<String> {
    value.and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn main() {
    let home = home();
    let home_prefix = format!("{}/", home.display());
    let root = home.join("document/deepseek-harness/default-workspace/passkey-gateway");
    let today = Command::new("date")
        .arg("+%Y-%m-%d")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let out_path = root.join("docs").join(format!("github-personal-repo-review-{}.md", today));

    let token = match token() {
        Ok(token) => token,
        Err(message) => {
            eprintln!("{}", message);
            std::process::exit(1);
        }
    };
    let _ = TOKEN.set(token);

    // --- ローカル個人cloneの索引（inventoryと同じ探索） ---
    let bases = [
        home.clone(),
        home.join("ドキュメント/作業用"),
        home.join("ドキュメント/作業用/rustscript"),
        home.join("ドキュメント/作業用/userscript"),
        home.join("ドキュメント/作業用/jarvis"),
        home.join("ドキュメント/作業用/opencode_opencoderust/opencoderust"),
        home.join(".config"),
        home.join(".openclaw"),
        home.join(".codex"),
        home.join("repos/onoderakeita"),
    ];
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut locals: Vec<(String, PathBuf)> = Vec::new();
    for base in &bases {
        if !base.exists() {
            continue;
        }
        let mut entries: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = fs::read_dir(base) {
            entries.extend(rd.flatten().map(|e| e.path()));
        }
        for entry in entries.clone() {
            if entry.is_dir() {
                if let Ok(rd) = fs::read_dir(&entry) {
                    entries.extend(rd.flatten().map(|e| e.path()));
                }
            }
        }
        for p in entries {
            if !p.join(".git").exists() {
                continue;
            }
            let real = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if seen.contains(&real) {
                continue;
            }
            seen.push(real);
            let url = git(&p, 15, &["remote", "get-url", "origin"]);
            if let Some(slug) = github_slug(&url) {
                if !locals.iter().any(|(k, _)| *k == slug) {
                    locals.push((slug, p));
                }
            }
        }
    }

    // --- リポジトリ一覧 ---
    let (st, repos) = api("/user/repos?per_page=100&affiliation=owner&sort=updated");
    if st != 200 {
        eprintln!("list repos failed: {}", st);
        std::process::exit(1);
    }
    let mut personal: Vec<&Json> = Vec::new();
    if let Some(repos) = repos.as_ref().and_then(|r| r.as_arr()) {
        for r in repos {
            let login = r.get("owner").and_then(|o| o.get("login")).and_then(|v| v.as_str());
            if login == Some("onoderakeita") {
                personal.push(r);
            }
        }
    }

    let mut rows: Vec<Row> = Vec::new();
    for r in personal {
        let full = r.get("full_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let private = matches!(r.get("private"), Some(Json::Bool(true)));
        let fork = matches!(r.get("fork"), Some(Json::Bool(true)));
        let archived = matches!(r.get("archived"), Some(Json::Bool(true)));
        let default_branch =
            r.get("default_branch").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let pushed = r.get("pushed_at").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect();
        let size_kb = r.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
        let language = string_field(r.get("language"));
        let description = string_field(r.get("description"));
        let mut parent = r.get("parent").and_then(|p| p.get("full_name")).and_then(|v| v.as_str()).map(|s| s.to_string());

        // fork parent (list response may omit it)
        if fork && parent.is_none() {
            let (s2, detail) = api(&format!("/repos/{}", full));
            if s2 == 200 {
                if let Some(detail) = detail {
                    parent = detail.get("parent").and_then(|p| p.get("full_name")).and_then(|v| v.as_str()).map(|s| s.to_string());
                }
            }
        }

        // root contents
        let (s, cont) = api(&format!("/repos/{}/contents/", full));
        let mut readme = false;
        let mut license_file = false;
        if s == 200 {
            if let Some(items) = cont.as_ref().and_then(|c| c.as_arr()) {
                let names: Vec<String> = items
                    .iter()
                    .filter_map(|c| c.get("name").and_then(|v| v.as_str()))
                    .map(|n| n.to_lowercase())
                    .collect();
                readme = names.iter().any(|n| n.starts_with("readme"));
                license_file = names.iter().any(|n| n.starts_with("license") || n.starts_with("licence") || n.starts_with("copying"));
            }
        }

        // tree (workflows/tests/lockfiles)
        let (s, tree) = api(&format!("/repos/{}/git/trees/{}?recursive=1", full, default_branch));
        let mut paths: Vec<String> = Vec::new();
        if s == 200 {
            if let Some(tree) = tree.as_ref().filter(|t| t.truthy()) {
                if let Some(items) = tree.get("tree").and_then(|t| t.as_arr()) {
                    for t in items {
                        if t.get("type").and_then(|v| v.as_str()) == Some("blob") {
                            if let Some(path) = t.get("path").and_then(|v| v.as_str()) {
                                paths.push(path.to_string());
                            }
                        }
                    }
                }
            }
        }
        let code_files = paths.iter().filter(|p| code_file(p)).count();
        let docs_only = code_files == 0;
        let ci: Vec<String> = paths
            .iter()
            .filter(|p| p.starts_with(".github/workflows/") && (p.ends_with(".yml") || p.ends_with(".yaml")))
            .cloned()
            .collect();
        let tests = paths.iter().filter(|p| test_path(p)).count();
        let lockfiles: Vec<String> = paths.iter().filter(|p| lockfile(p)).cloned().collect();

        // branches count
        let (s, brs) = api(&format!("/repos/{}/branches?per_page=100", full));
        let _branches: Option<usize> = if s == 200 {
            brs.as_ref().and_then(|b| b.as_arr()).map(|b| b.len())
        } else {
            None
        };

        // protection (public repos matter)
        let mut protection: Option<String> = None;
        if !private {
            let (s, _prot) = api(&format!("/repos/{}/branches/{}/protection", full, default_branch));
            protection = Some(if s == 200 {
                "enabled".to_string()
            } else if s == 404 {
                "none".to_string()
            } else {
                format!("unknown({})", s)
            });
        }

        // alerts
        let (s, alerts) = api(&format!("/repos/{}/secret-scanning/alerts?per_page=100", full));
        let mut secret_alerts: Option<usize> = None;
        let mut secret_types: Vec<String> = Vec::new();
        if s == 200 {
            if let Some(items) = alerts.as_ref().and_then(|a| a.as_arr()) {
                let open: Vec<&Json> = items
                    .iter()
                    .filter(|a| a.get("state").and_then(|v| v.as_str()) == Some("open"))
                    .collect();
                secret_alerts = Some(open.len());
                let mut types: BTreeSet<String> = BTreeSet::new();
                for a in &open {
                    types.insert(a.get("secret_type").and_then(|v| v.as_str()).unwrap_or("?").to_string());
                }
                secret_types = types.into_iter().collect();
            }
        }
        let (s, db) = api(&format!("/repos/{}/dependabot/alerts?per_page=100&state=open", full));
        let dependabot: Option<Dependabot> = if s == 200 {
            db.as_ref().and_then(|d| d.as_arr()).map(|d| Dependabot::Count(d.len() as i64))
        } else if s == 403 || s == 404 {
            None
        } else {
            Some(Dependabot::Err(format!("err({})", s)))
        };

        // workflow content scan
        let mut risky: Vec<String> = Vec::new();
        let mut risky_high: Vec<String> = Vec::new();
        for wf in &ci {
            let (s, c) = api(&format!("/repos/{}/contents/{}", full, quote_path(wf)));
            if s != 200 {
                continue;
            }
            let Some(c) = c else { continue };
            let Some(content) = c.get("content").and_then(|v| v.as_str()) else { continue };
            let decoded = base64_decode(content);
            let text = strip_yaml_comments(&String::from_utf8_lossy(&decoded));
            let prt = text.contains("pull_request_target");
            let has_secrets = text.contains("secrets.");
            if prt && has_secrets {
                risky_high.push(format!("{}: pull_request_target + secrets", wf));
            }
            for label in risky_patterns(&text) {
                if label == "pull_request_target" {
                    if !prt {
                        continue;
                    }
                    if !has_secrets {
                        risky.push(format!("{}: pull_request_target（secrets未使用）", wf));
                        continue;
                    }
                }
                risky.push(format!("{}: {}", wf, label));
            }
        }

        // local clone
        let mut local: Option<String> = None;
        let mut dirty = 0usize;
        let mut ahead = 0i64;
        let mut tracked_sensitive: Vec<String> = Vec::new();
        let mut tracked_secret_values: Vec<(String, String)> = Vec::new();
        if let Some((_, lp)) = locals.iter().find(|(k, _)| *k == full) {
            local = Some(lp.display().to_string().replace(&home_prefix, ""));
            dirty = git(lp, 15, &["status", "--porcelain"]).lines().count();
            let a = git(lp, 15, &["rev-list", "--count", "@{u}..HEAD"]);
            ahead = if !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) {
                a.parse().unwrap_or(-1)
            } else {
                -1
            };
            let tracked: Vec<String> = git(lp, 15, &["ls-files"]).lines().map(|l| l.to_string()).collect();
            if !fork {
                tracked_sensitive = tracked.iter().filter(|f| sensitive(f)).take(5).cloned().collect();
            }
            if !fork {
                for f in &tracked {
                    let fp = lp.join(f);
                    if !fp.is_file() {
                        continue;
                    }
                    if fp.metadata().map(|m| m.len() > 512 * 1024).unwrap_or(true) {
                        continue;
                    }
                    let text = read_text_lossy(&fp);
                    if let Some(m) = secret_match(&text) {
                        let short: String = m.chars().take(6).collect();
                        tracked_secret_values.push((f.clone(), format!("{}...", short)));
                    }
                    if tracked_secret_values.len() >= 3 {
                        break;
                    }
                }
            }
        }

        rows.push(Row {
            name: full,
            private,
            fork,
            archived,
            default_branch,
            pushed,
            size_kb,
            language,
            description,
            readme,
            license_file,
            ci,
            tests,
            lockfiles,
            protection,
            secret_alerts,
            secret_types,
            dependabot,
            parent,
            risky,
            risky_high,
            local,
            dirty,
            ahead,
            tracked_sensitive,
            tracked_secret_values,
            docs_only,
        });
    }

    // --- レポート ---
    let now = Command::new("date")
        .arg("+%Y-%m-%d %H:%M")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let mut lines: Vec<String> = vec![
        format!("# 個人GitHubリポジトリ レビュー（{}）\n", now),
        format!("- 対象: **{}リポジトリ**（onoderakeita所有）", rows.len()),
        format!(
            "- public: {}件 / private: {}件",
            rows.iter().filter(|r| !r.private).count(),
            rows.iter().filter(|r| r.private).count()
        ),
        format!(
            "- fork: {}件 / archived: {}件",
            rows.iter().filter(|r| r.fork).count(),
            rows.iter().filter(|r| r.archived).count()
        ),
        String::new(),
    ];

    fn sec(lines: &mut Vec<String>, title: &str, items: &[String]) {
        lines.push(format!("## {}\n", title));
        if items.is_empty() {
            lines.push("- なし".to_string());
        } else {
            lines.extend(items.iter().cloned());
        }
        lines.push(String::new());
    }

    // P0: secrets / risky workflows
    let mut p0: Vec<String> = Vec::new();
    for r in rows.iter().filter(|r| !r.fork) {
        if !r.tracked_secret_values.is_empty() {
            let files = r
                .tracked_secret_values
                .iter()
                .map(|(f, _)| format!("`{}`", f))
                .collect::<Vec<_>>()
                .join(", ");
            p0.push(format!("- **{}**: 追跡ファイルに秘密値の疑い → {}", r.name, files));
        }
        if r.secret_alerts.map(|n| n > 0).unwrap_or(false) {
            let types = if r.secret_types.is_empty() {
                String::new()
            } else {
                format!("（{}）", r.secret_types.join(", "))
            };
            p0.push(format!(
                "- **{}**: secret-scanningアラート {}件{}",
                r.name,
                r.secret_alerts.unwrap_or(0),
                types
            ));
        }
        for x in &r.risky_high {
            p0.push(format!("- **{}**: 高危険workflow → {}", r.name, x));
        }
    }
    sec(&mut lines, "1. P0 セキュリティ（要確認）", &p0);

    // 参考: 秘匿系ファイル名だが実値なし（サンプル/設定）
    let mut refs: Vec<String> = Vec::new();
    for r in &rows {
        if !r.tracked_sensitive.is_empty() && r.tracked_secret_values.is_empty() {
            refs.push(format!(
                "- {}: {}（サンプル/設定の可能性・実値検出なし）",
                r.name,
                r.tracked_sensitive.iter().map(|x| format!("`{}`", x)).collect::<Vec<_>>().join(", ")
            ));
        }
    }
    if !refs.is_empty() {
        lines.push("## 1.1 参考（実値なし）\n".to_string());
        lines.extend(refs);
        lines.push(String::new());
    }

    // P1: hygiene
    let mut p1: Vec<String> = Vec::new();
    for r in rows.iter().filter(|r| !r.fork) {
        let mut issues: Vec<String> = Vec::new();
        if !r.readme {
            issues.push("READMEなし".to_string());
        }
        if !r.private && r.protection.as_deref() == Some("none") {
            issues.push("publicでブランチ保護なし".to_string());
        }
        if r.ci.is_empty() && !r.docs_only {
            issues.push("CIなし".to_string());
        }
        let lang = r.language.as_deref().unwrap_or("");
        if r.lockfiles.is_empty()
            && matches!(lang, "Rust" | "TypeScript" | "JavaScript")
            && !r.docs_only
        {
            issues.push("lockfileなし".to_string());
        }
        match &r.dependabot {
            None | Some(Dependabot::Count(0)) => {}
            Some(Dependabot::Count(n)) => issues.push(format!("dependabotアラート{}件", n)),
            Some(Dependabot::Err(e)) => issues.push(format!("dependabotアラート{}件", e)),
        }
        if r.ahead > 0 {
            issues.push(format!("未push {}", r.ahead));
        }
        if r.dirty > 0 {
            issues.push(format!("未コミット {}", r.dirty));
        }
        if !issues.is_empty() {
            p1.push(format!("- **{}**: {}", r.name, issues.join(" / ")));
        }
    }
    sec(&mut lines, "2. P1 品質・衛生", &p1);

    // P2: stale / docs
    let today_days = days_from_date(&today).unwrap_or(0);
    let mut stale: Vec<String> = Vec::new();
    let mut nodesc: Vec<String> = Vec::new();
    let mut nolic: Vec<String> = Vec::new();
    for r in rows.iter().filter(|r| !r.fork) {
        let days = match days_from_date(&r.pushed) {
            Some(d) => today_days - d,
            None => 0,
        };
        if days > 180 {
            stale.push(format!("{}（{}日前）", r.name, days));
        }
        if r.description.as_deref().map(|d| d.is_empty()).unwrap_or(true) {
            nodesc.push(r.name.clone());
        }
        if !r.license_file {
            nolic.push(r.name.clone());
        }
    }
    let mut p2: Vec<String> = Vec::new();
    if !stale.is_empty() {
        p2.push(format!("- 長期更新なし（180日超）: {}", stale.join(", ")));
    }
    if !nodesc.is_empty() {
        p2.push(format!("- description未設定: {}", nodesc.join(", ")));
    }
    if !nolic.is_empty() {
        p2.push(format!("- LICENSEなし（private含む）: {}", nolic.join(", ")));
    }
    sec(&mut lines, "3. P2 ドキュメント・鮮度", &p2);

    // publicリポジトリのリスクまとめ
    let mut public: Vec<&Row> = rows.iter().filter(|r| !r.private).collect();
    if !public.is_empty() {
        public.sort_by(|a, b| a.name.cmp(&b.name));
        lines.push("## 3.2 publicリポジトリのリスク\n".to_string());
        lines.push("| リポジトリ | fork | サイズ | secretアラート | ブランチ保護 | 備考 |".to_string());
        lines.push("|---|---|---|---|---|---|".to_string());
        for r in &public {
            let mut note: Vec<String> = Vec::new();
            if r.fork {
                note.push(format!("上流: {}", r.parent.clone().unwrap_or_else(|| "不明".to_string())));
            }
            if !r.risky_high.is_empty() {
                note.push("高危険workflow".to_string());
            }
            if r.size_kb > 200000 {
                note.push("大容量fork".to_string());
            }
            lines.push(format!(
                "| {} | {} | {}KB | {} | {} | {} |",
                r.name,
                if r.fork { "fork" } else { "-" },
                r.size_kb,
                r.secret_alerts.map(|n| n.to_string()).unwrap_or_else(|| "-".to_string()),
                r.protection.clone().unwrap_or_else(|| "-".to_string()),
                if note.is_empty() { "-".to_string() } else { note.join(" / ") }
            ));
        }
        lines.push(String::new());
        lines.push("- public forkは上流コードをそのまま公開するため、上流のシークレットスキャン検知が引き継がれる（実害は上流判断）".to_string());
        lines.push("- 所有リポジトリ（例: workflows）はブランチ保護とActions権限の見直しを推奨".to_string());
        lines.push(String::new());
    }

    // informational: fork-derived findings
    let mut fork_hits: Vec<String> = Vec::new();
    for r in rows.iter().filter(|r| r.fork) {
        if r.secret_alerts.map(|n| n > 0).unwrap_or(false) {
            let types = if r.secret_types.is_empty() {
                String::new()
            } else {
                format!("（{}）", r.secret_types.join(", "))
            };
            fork_hits.push(format!(
                "- {} ← {}: secret-scanning {}件{}（上流コード。テスト用フィクスチャの可能性）",
                r.name,
                r.parent.clone().unwrap_or_else(|| "上流".to_string()),
                r.secret_alerts.unwrap_or(0),
                types
            ));
        }
        for x in &r.risky_high {
            fork_hits.push(format!(
                "- {} ← {}: 高危険workflow {}",
                r.name,
                r.parent.clone().unwrap_or_else(|| "上流".to_string()),
                x
            ));
        }
    }
    if !fork_hits.is_empty() {
        lines.push("## 1.1 情報: fork由来の検知（対応は上流判断）\n".to_string());
        lines.extend(fork_hits);
        lines.push(String::new());
    }

    // fork summary
    let forks: Vec<&Row> = rows.iter().filter(|r| r.fork).collect();
    if !forks.is_empty() {
        lines.push("## 3.1 forkの状態（上流由来）\n".to_string());
        for r in &forks {
            let local = r.local.as_ref().map(|l| format!(", local: {}", l)).unwrap_or_default();
            lines.push(format!(
                "- {} ← {}（default: {}, 最終push {}{}）",
                r.name,
                py_opt(&r.parent),
                r.default_branch,
                r.pushed,
                local
            ));
        }
        lines.push(String::new());
    }

    // notices: low-risk workflow findings (owned repos only)
    let mut notice: Vec<String> = Vec::new();
    for r in rows.iter().filter(|r| !r.fork && !r.private) {
        for x in &r.risky {
            notice.push(format!("- {}: {}（secrets未使用・低リスク）", r.name, x));
        }
    }
    if !notice.is_empty() {
        lines.push("## 4. 注意事項（低リスク）\n".to_string());
        lines.extend(notice);
        lines.push(String::new());
    }

    // per repo table
    lines.push("## 4. リポジトリ別一覧\n".to_string());
    lines.push("| リポジトリ | 公開 | fork | 最終push | サイズ | README | LICENSE | CI | テスト | local | 状態 |".to_string());
    lines.push("|---|---|---|---|---|---|---|---|---|---|---|".to_string());
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    for r in sorted {
        let mut state: Vec<String> = Vec::new();
        if r.archived {
            state.push("archived".to_string());
        }
        if r.dirty > 0 {
            state.push(format!("dirty{}", r.dirty));
        }
        if r.ahead > 0 {
            state.push(format!("ahead{}", r.ahead));
        }
        if !r.risky.is_empty() && !r.private {
            state.push("risky-wf".to_string());
        }
        lines.push(format!(
            "| {} | {} | {} | {} | {}KB | {} | {} | {} | {} | {} | {} |",
            r.name,
            if r.private { "private" } else { "**public**" },
            if r.fork { "fork" } else { "" },
            r.pushed,
            r.size_kb,
            if r.readme { "✓" } else { "✗" },
            if r.license_file { "✓" } else { "✗" },
            r.ci.len(),
            r.tests,
            if r.local.is_some() { "✓" } else { "-" },
            if state.is_empty() { "ok".to_string() } else { state.join(" ") }
        ));
    }
    lines.push(String::new());
    lines.push("## 5. 注記".to_string());
    lines.push("- secret-scanning / dependabot アラートAPIはトークン権限により `None`（未取得）の場合がある".to_string());
    lines.push("- `risky-wf` はGitHub Actionsの静的パターン検出（誤検知を含む）".to_string());
    lines.push("- ローカルcloneの状態はreview時点".to_string());

    let _ = fs::write(&out_path, format!("{}\n", lines.join("\n")));
    println!("report: {}", out_path.display());
    println!(
        "repos={} p0={} p1={} p2={}",
        rows.len(),
        p0.len(),
        p1.len(),
        p2.len()
    );
}

fn days_from_date(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    Some(days_from_civil(y, m, d))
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
