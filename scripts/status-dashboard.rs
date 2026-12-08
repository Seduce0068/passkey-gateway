#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// 現在の運用状況を1ページに集約（docs/STATUS.md）

use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const BACKUP_ROOT: &str = "/mnt/timeshift/dsh-passkey-backup";
const RUNTIME_DIR: &str = "/run/user/1000";
const DBUS_ADDRESS: &str = "unix:path=/run/user/1000/bus";

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{home}/document/deepseek-harness/default-workspace/passkey-gateway");
    let output_path = format!("{root}/docs/STATUS.md");
    let now = command_text("date", &["-Is"]);
    let latest = newest_backup();
    let mut page = String::new();

    add(&mut page, "# 状況ダッシュボード");
    add(&mut page, "");
    add(&mut page, &format!("更新: {now}"));
    add(&mut page, "");

    add(&mut page, "## 健康");
    if env::var("DSH_HEALTH_IN_PROGRESS").unwrap_or_default() == "1" {
        // 健康点検から呼ばれた場合は直近ログの最終ブロックだけを使う（再帰防止）
        let log = fs::read_to_string(format!("{root}/docs/health.log")).unwrap_or_default();
        let mut block = String::new();
        for line in log.lines() {
            if line.contains("===== ") {
                block.clear();
            }
            block.push_str(line);
            block.push('\n');
        }
        for line in block.lines() {
            if important(line) {
                add(&mut page, &format!("    {line}"));
            }
        }
    } else {
        let text = Command::new(format!("{root}/scripts/health-report.sh"))
            .env("DSH_DASHBOARD_IN_PROGRESS", "1")
            .env("XDG_RUNTIME_DIR", RUNTIME_DIR)
            .env("DBUS_SESSION_BUS_ADDRESS", DBUS_ADDRESS)
            .stderr(Stdio::null())
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
            .unwrap_or_default();
        for line in text.lines() {
            if important(line) {
                add(&mut page, &format!("    {line}"));
            }
        }
    }
    add(&mut page, "");

    add(&mut page, "## バックアップ");
    let latest_name = latest.as_deref().unwrap_or("none");
    let du_target = latest.as_deref().unwrap_or("/nonexistent");
    add(
        &mut page,
        &format!("- 最新: {} ({})", basename(latest_name), du_size(du_target)),
    );
    let verify_log = fs::read_to_string(format!("{root}/docs/backup-verify.log")).unwrap_or_default();
    let last_pass = verify_log
        .lines()
        .filter(|line| line.contains("== PASS"))
        .last()
        .unwrap_or("");
    add(&mut page, &format!("- 深部検証: {}", cut_pass(last_pass)));
    let (auto_count, other_count) = backup_counts();
    add(
        &mut page,
        &format!("- 世代数: {auto_count} / 非auto: {other_count}"),
    );
    add(&mut page, "");

    add(&mut page, "## セキュリティ");
    if Path::new(&format!("{root}/docs/security-scan.log")).is_file() {
        add(
            &mut page,
            &format!(
                "- 最終スキャン: {}",
                last_line(&format!("{root}/docs/security-scan.log"))
            ),
        );
    }
    if Path::new(&format!("{root}/docs/selftest.log")).is_file() {
        add(
            &mut page,
            &format!(
                "- selftest: {}",
                last_matching(&format!("{root}/docs/selftest.log"), "RESULT")
            ),
        );
    }
    let token = github_token(&home);
    if !token.is_empty() {
        for repo in ["dsh-config", "grobalOpencodeSettings", "jarvis", "workflows"] {
            let state = ci_state(&token, repo);
            add(
                &mut page,
                &format!("- CI {repo}: {}", if state.is_empty() { "取得失敗" } else { &state }),
            );
        }
    }
    add(&mut page, "");

    add(&mut page, "## パッチ（承認待ち）");
    let proposals = Command::new("bash")
        .arg(format!("{root}/docs/agents-skills-review-proposals/validate.sh"))
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
        .unwrap_or_default();
    for line in proposals.lines() {
        if line.contains("READY") || line.contains("result") {
            add(&mut page, &format!("    {line}"));
        }
    }
    add(&mut page, "");

    add(&mut page, "## リポジトリ");
    for repo in [
        format!("{home}/document/deepseek-harness/default-workspace/dsh-config-export"),
        format!("{home}/ドキュメント/作業用/jarvis/jarvis"),
        format!("{home}/.config/opencode"),
    ] {
        add(
            &mut page,
            &format!(
                "- {}: uncommitted={} unpushed={}",
                basename(&repo),
                git_uncommitted(&repo),
                git_unpushed(&repo)
            ),
        );
    }
    add(&mut page, "");

    add(&mut page, "## タイマー次回");
    let timers = Command::new("systemctl")
        .args(["--user", "list-timers", "--all", "--no-pager"])
        .env("XDG_RUNTIME_DIR", RUNTIME_DIR)
        .env("DBUS_SESSION_BUS_ADDRESS", DBUS_ADDRESS)
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
        .unwrap_or_default();
    let mut shown = 0;
    for line in timers.lines() {
        if !line.contains("dsh-") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 5 {
            add(
                &mut page,
                &format!(
                    "- {} {} {} {}",
                    fields[2],
                    fields[3],
                    fields[4],
                    fields[fields.len() - 1]
                ),
            );
            shown += 1;
            if shown == 6 {
                break;
            }
        }
    }
    add(&mut page, "");

    add(&mut page, "## jarvisデプロイ");
    let drift = format!("{home}/ドキュメント/作業用/jarvis/jarvis/infra/scripts/check-deploy-drift.sh");
    if is_executable(&drift) {
        let text = Command::new("bash")
            .arg(&drift)
            .stderr(Stdio::null())
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
            .unwrap_or_default();
        add(&mut page, &format!("    {}", text.lines().last().unwrap_or("")));
    }
    add(&mut page, "");

    add(&mut page, "## 要対応（root/承認）");
    let pending = fs::read_to_string(format!("{root}/docs/pending-root-actions.md")).unwrap_or_default();
    let mut pending_shown = 0;
    for line in pending.lines() {
        let Some(rest) = line.strip_prefix("## ") else {
            continue;
        };
        if rest.starts_with('🔴') || rest.starts_with('🟠') || rest.starts_with('🟡') || rest.starts_with('🟢') {
            add(&mut page, &format!("- {rest}"));
            pending_shown += 1;
            if pending_shown == 8 {
                break;
            }
        }
    }

    if let Err(error) = fs::write(&output_path, page) {
        eprintln!("status-dashboard: {error}");
    }
    let _ = Command::new("chmod").args(["600", &output_path]).status();
    println!("updated: {output_path}");
}

fn add(page: &mut String, text: &str) {
    page.push_str(text);
    page.push('\n');
}

fn important(line: &str) -> bool {
    line.contains("WARN") || line.contains("FAIL") || line.contains("SUMMARY")
}

fn basename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn command_text(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default()
}

fn newest_backup() -> Option<String> {
    let mut entries: Vec<(String, SystemTime)> = Vec::new();
    for entry in fs::read_dir(BACKUP_ROOT).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("auto-") {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(UNIX_EPOCH);
        entries.push((entry.path().to_string_lossy().to_string(), modified));
    }
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    entries.first().map(|(path, _)| path.clone())
}

fn backup_counts() -> (usize, usize) {
    let mut auto = 0;
    let mut other = 0;
    if let Ok(entries) = fs::read_dir(BACKUP_ROOT) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("auto-") {
                auto += 1;
            } else if entry.path().is_dir() {
                other += 1;
            }
        }
    }
    (auto, other)
}

fn du_size(path: &str) -> String {
    Command::new("du")
        .args(["-sh", path])
        .stderr(Stdio::null())
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .split('\t')
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .unwrap_or_default()
}

// cut -d' ' -f1,3-
fn cut_pass(line: &str) -> String {
    let fields: Vec<&str> = line.split(' ').collect();
    if fields.len() >= 3 {
        format!("{} {}", fields[0], fields[2..].join(" "))
    } else {
        fields.first().copied().unwrap_or("").to_string()
    }
}

fn last_line(path: &str) -> String {
    fs::read_to_string(path)
        .map(|text| text.lines().last().unwrap_or("").to_string())
        .unwrap_or_default()
}

fn last_matching(path: &str, needle: &str) -> String {
    fs::read_to_string(path)
        .map(|text| {
            text.lines()
                .filter(|line| line.contains(needle))
                .last()
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default()
}

fn github_token(home: &str) -> String {
    fs::read_to_string(format!("{home}/.config/opencode/dsh.env"))
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("GITHUB_MCP_TOKEN=")
                    .map(|value| value.to_string())
            })
        })
        .unwrap_or_default()
}

fn ci_state(token: &str, repo: &str) -> String {
    let output = Command::new("curl")
        .args([
            "-q",
            "-s",
            "--max-time",
            "8",
            "-H",
            &format!("Authorization: Bearer {token}"),
            "-H",
            "Accept: application/vnd.github+json",
            &format!("https://api.github.com/repos/onoderakeita/{repo}/actions/runs?per_page=1"),
        ])
        .stderr(Stdio::null())
        .output();
    let body = match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).to_string(),
        Err(_) => return String::new(),
    };
    let Some(json) = Parser::parse(&body) else {
        return String::new();
    };
    let run = json
        .get("workflow_runs")
        .and_then(|value| value.as_array())
        .and_then(|items| items.first());
    match run {
        Some(run) => format!(
            "{}/{}",
            run.get("status").map(Json::text).unwrap_or_else(|| "None".to_string()),
            run.get("conclusion").map(Json::text).unwrap_or_else(|| "None".to_string())
        ),
        None => "no-run".to_string(),
    }
}

fn git_uncommitted(repo: &str) -> usize {
    Command::new("git")
        .args(["-C", repo, "status", "--porcelain"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).lines().count())
        .unwrap_or(0)
}

fn git_unpushed(repo: &str) -> String {
    Command::new("git")
        .args(["-C", repo, "rev-list", "--count", "@{u}..HEAD"])
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default()
}

fn is_executable(path: &str) -> bool {
    fs::metadata(path)
        .map(|metadata| {
            use std::os::unix::fs::PermissionsExt;
            metadata.permissions().mode() & 0o111 != 0
        })
        .unwrap_or(false)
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

    // Python の f-string が None / True / False / 数値 / 文字列を表示する形に寄せる。
    fn text(&self) -> String {
        match self {
            Json::Null => "None".to_string(),
            Json::Bool(true) => "True".to_string(),
            Json::Bool(false) => "False".to_string(),
            Json::Number(value) => value.clone(),
            Json::Str(value) => value.clone(),
            Json::Array(_) | Json::Object(_) => String::new(),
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
