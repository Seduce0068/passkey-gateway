#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// 個人リポジトリの棚卸し（ローカル vs GitHub）。読み取り専用。
// 出力: passkey-gateway/docs/github-inventory-latest.md
// 元: github-inventory.sh（埋め込み Python を std のみで移植）

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// ---------------------------------------------------------------------------
// JSON（std のみ）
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

    fn as_bool(&self) -> bool {
        matches!(self, Json::Bool(true))
    }

    fn as_i64(&self) -> i64 {
        if let Json::Num(n) = self {
            *n as i64
        } else {
            0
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
// 補助
// ---------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> String {
    // subprocess.run(timeout=10): timeout で打ち切る
    match Command::new("timeout")
        .arg("10")
        .arg("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stderr(Stdio::null())
        .output()
    {
        Ok(out) if out.status.code() != Some(124) => {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        _ => String::new(),
    }
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

fn python_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

struct Local {
    path: String,
    remote: Option<String>,
    branch: String,
    #[allow(dead_code)]
    head: String,
    dirty: usize,
    ahead: Option<i64>,
    behind: Option<i64>,
}

struct Repo {
    full_name: String,
    default_branch: String,
    private: bool,
    pushed_at: String,
    open_issues: i64,
}

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let out_path = format!("{}/docs/github-inventory-latest.md", root);
    let env_file = format!("{}/.config/opencode/dsh.env", home);

    let token = fs::read_to_string(&env_file)
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("GITHUB_MCP_TOKEN=").map(|rest| rest.to_string()))
        })
        .unwrap_or_default();
    if token.is_empty() {
        eprintln!("GITHUB_MCP_TOKEN が見つかりません");
        std::process::exit(1);
    }

    let gh_path = format!("/tmp/gh-inventory-{}.json", std::process::id());
    // トークンは stdin 経由（argv に出さない）
    let config = format!(
        "header = \"Authorization: Bearer {}\"\nheader = \"Accept: application/vnd.github+json\"\nuser-agent = \"dsh-inventory\"\nurl = \"https://api.github.com/user/repos?per_page=100&affiliation=owner&sort=updated\"\n",
        token
    );
    let curl = Command::new("curl")
        .args(["-q", "--noproxy", "*", "-sS", "-K", "-", "-o", &gh_path])
        .stdin(Stdio::piped())
        .status_with_stdin(&config);
    if !curl {
        eprintln!("GitHub API 失敗");
        let _ = fs::remove_file(&gh_path);
        std::process::exit(1);
    }

    let gh_text = fs::read_to_string(&gh_path).unwrap_or_default();
    let gh_json = match parse_json(&gh_text) {
        Some(value) => value,
        None => {
            let _ = fs::remove_file(&gh_path);
            eprintln!("GitHub API の応答を解析できません");
            std::process::exit(1);
        }
    };

    // gh_by_name: full_name をキーにした順序保持マップ（重複は後の値で上書き）
    let mut gh_by_name: Vec<Repo> = Vec::new();
    if let Some(items) = gh_json.as_arr() {
        for item in items {
            let repo = Repo {
                full_name: item.get("full_name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                default_branch: item
                    .get("default_branch")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                private: item.get("private").map(|v| v.as_bool()).unwrap_or(false),
                pushed_at: item.get("pushed_at").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                open_issues: item.get("open_issues_count").map(|v| v.as_i64()).unwrap_or(0),
            };
            if let Some(existing) = gh_by_name.iter_mut().find(|r| r.full_name == repo.full_name) {
                *existing = repo;
            } else {
                gh_by_name.push(repo);
            }
        }
    }

    // `affiliation=owner` already restricts the API result to the token account's
    // repositories; use that account as the owner filter for the local remotes.
    let gh_owner = gh_by_name
        .first()
        .map(|r| r.full_name.split('/').next().unwrap_or("").to_string())
        .unwrap_or_default();
    let personal_names: BTreeSet<String> = gh_by_name
        .iter()
        .filter(|r| r.full_name.starts_with(&format!("{}/", gh_owner)))
        .map(|r| r.full_name.clone())
        .collect();
    let personal_list: Vec<&Repo> = gh_by_name
        .iter()
        .filter(|r| personal_names.contains(&r.full_name))
        .collect();

    // ------------------------------------------------------------ ローカル探索
    let mut bases: Vec<String> = vec![
        home.clone(),
        format!("{}/ドキュメント/作業用", home),
        format!("{}/ドキュメント/作業用/rustscript", home),
        format!("{}/ドキュメント/作業用/userscript", home),
        format!("{}/ドキュメント/作業用/jarvis", home),
        format!("{}/.config", home),
        format!("{}/.openclaw", home),
        format!("{}/.codex", home),
        format!("{}/document/deepseek-harness/default-workspace", home),
        format!("{}/ドキュメント/作業用/opencode_opencoderust/opencoderust", home),
    ];
    if !gh_owner.is_empty() {
        // 元は特定アカウントの ~/repos/<name> を直書きしていた。公開リポにユーザー名を
        // 残さないため、API が返したオーナー名から動的に組み立てる。
        bases.push(format!("{}/repos/{}", home, gh_owner));
    }

    let mut cands: BTreeSet<PathBuf> = BTreeSet::new();
    let mut seen_real: HashSet<PathBuf> = HashSet::new();
    for base in bases {
        let directory = PathBuf::from(&base);
        if !directory.exists() {
            continue;
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(&directory)
            .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        // b.glob('*/*') 相当（* は隠しファイルに一致しない）
        let first_level: Vec<PathBuf> = entries
            .iter()
            .filter(|p| !p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(false))
            .cloned()
            .collect();
        for child in first_level {
            if child.is_dir() {
                if let Ok(inner) = fs::read_dir(&child) {
                    for entry in inner.flatten() {
                        let path = entry.path();
                        if !entry.file_name().to_string_lossy().starts_with('.') {
                            entries.push(path);
                        }
                    }
                }
            }
        }
        for path in entries {
            if path.join(".git").exists() {
                let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                if seen_real.insert(real) {
                    cands.insert(path);
                }
            }
        }
    }

    let mut locals: Vec<Local> = Vec::new();
    for path in &cands {
        let url = git(path, &["remote", "get-url", "origin"]);
        let remote = if url.contains("github.com") {
            let tail = url.split("github.com").last().unwrap_or("");
            let tail = tail.trim_start_matches(|c| c == ':' || c == '/');
            Some(if let Some(stripped) = tail.strip_suffix(".git") {
                stripped.to_string()
            } else {
                tail.to_string()
            })
        } else {
            None
        };
        let branch = git(path, &["branch", "--show-current"]);
        let head = git(path, &["rev-parse", "--short=8", "HEAD"]);
        let dirty = git(path, &["status", "--porcelain"])
            .lines()
            .filter(|line| !line.is_empty())
            .count();
        let (ahead, behind) = if remote.is_some() {
            let a = git(path, &["rev-list", "--count", "@{u}..HEAD"]);
            let b = git(path, &["rev-list", "--count", "HEAD..@{u}"]);
            (
                if all_digits(&a) { a.parse::<i64>().ok() } else { None },
                if all_digits(&b) { b.parse::<i64>().ok() } else { None },
            )
        } else {
            (None, None)
        };
        locals.push(Local {
            path: path.to_string_lossy().into_owned(),
            remote,
            branch,
            head,
            dirty,
            ahead,
            behind,
        });
    }

    let local_remotes: HashSet<String> = locals.iter().filter_map(|r| r.remote.clone()).collect();
    let show = |path: &str| path.replace(&home, "/home/<user>");
    let now = run_date();

    // ------------------------------------------------------------ レポート生成
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("# GitHub 個人リポジトリ棚卸し（{}）\n", now));
    lines.push(format!(
        "- GitHub側リポジトリ: **{}件**（オーナー所有）",
        personal_list.len()
    ));
    lines.push(format!("- ローカルで検出したGitリポジトリ: **{}件**", locals.len()));
    lines.push(String::new());
    lines.push("## 1. 要対応（ローカルに未コミット変更）\n".to_string());
    lines.push("| ローカルパス | ブランチ | 未コミット | GitHub | 状態 |".to_string());
    lines.push("|---|---|---|---|---|".to_string());
    let mut dirty_rows: Vec<&Local> = locals.iter().filter(|r| r.dirty > 0).collect();
    dirty_rows.sort_by_key(|r| std::cmp::Reverse(r.dirty));
    for r in &dirty_rows {
        let github = match &r.remote {
            Some(remote) if personal_names.contains(remote) => "連携あり",
            Some(_) => "第三者",
            None => "**リモートなし**",
        };
        let state = if r.ahead.map(|n| n > 0).unwrap_or(false) {
            "要push"
        } else {
            "バックアップ対象"
        };
        lines.push(format!(
            "| `{}` | {} | **{}** | {} | {} |",
            show(&r.path),
            if r.branch.is_empty() { "-" } else { &r.branch },
            r.dirty,
            github,
            state
        ));
    }
    if dirty_rows.is_empty() {
        lines.push("| （なし） | | | | |".to_string());
    }
    lines.push(String::new());
    lines.push("## 2. 未pushコミット（ローカルが進んでいる）\n".to_string());
    let ahead_rows: Vec<&Local> = locals
        .iter()
        .filter(|r| r.ahead.map(|n| n > 0).unwrap_or(false))
        .filter(|r| r.remote.as_ref().map(|x| personal_names.contains(x)).unwrap_or(false))
        .collect();
    if !ahead_rows.is_empty() {
        lines.push("| ローカルパス | ブランチ | 未push |".to_string());
        lines.push("|---|---|---|".to_string());
        for r in &ahead_rows {
            lines.push(format!(
                "| `{}` | {} | {} |",
                show(&r.path),
                r.branch,
                r.ahead.unwrap_or(0)
            ));
        }
    } else {
        lines.push("- なし（個人リポジトリはすべて同期済み）".to_string());
    }
    lines.push(String::new());
    lines.push("## 3. GitHubにあるがローカル未clone\n".to_string());
    let missing: Vec<&String> = personal_names
        .iter()
        .filter(|name| !local_remotes.contains(*name))
        .collect();
    if !missing.is_empty() {
        for name in &missing {
            let repo = gh_by_name.iter().find(|r| &r.full_name == *name);
            if let Some(repo) = repo {
                lines.push(format!(
                    "- `{}`（default: {}, private={}）",
                    name,
                    repo.default_branch,
                    python_bool(repo.private)
                ));
            }
        }
    } else {
        lines.push("- なし".to_string());
    }
    lines.push(String::new());
    lines.push("## 4. ローカルのみ（GitHubリモートなし）\n".to_string());
    let no_remote: Vec<&Local> = locals.iter().filter(|r| r.remote.is_none()).collect();
    if !no_remote.is_empty() {
        for r in &no_remote {
            lines.push(format!(
                "- `{}`（{}, 未コミット {}）",
                show(&r.path),
                if r.branch.is_empty() { "-" } else { &r.branch },
                r.dirty
            ));
        }
    } else {
        lines.push("- なし".to_string());
    }
    lines.push(String::new());
    let mut dup: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in &locals {
        if let Some(remote) = &r.remote {
            if remote.starts_with(&format!("{}/", gh_owner)) {
                dup.entry(remote.clone()).or_default().push(r.path.clone());
            }
        }
    }
    lines.push("## 5. 重複クローン（同一個人リモートの複数ローカル）\n".to_string());
    let dups: Vec<(&String, &Vec<String>)> = dup.iter().filter(|(_, v)| v.len() > 1).collect();
    if !dups.is_empty() {
        for (name, paths) in dups {
            let joined = paths
                .iter()
                .map(|p| format!("`{}`", show(p)))
                .collect::<Vec<_>>()
                .join(" / ");
            lines.push(format!("- `{}`: {}", name, joined));
        }
    } else {
        lines.push("- なし".to_string());
    }
    lines.push(String::new());
    lines.push("## 6. GitHub未確認のリモート（PATの選択範囲外/改名/削除の可能性）\n".to_string());
    let broken: Vec<&Local> = locals
        .iter()
        .filter(|r| {
            r.remote
                .as_ref()
                .map(|remote| {
                    remote.starts_with(&format!("{}/", gh_owner))
                        && !gh_by_name.iter().any(|g| &g.full_name == remote)
                })
                .unwrap_or(false)
        })
        .collect();
    if !broken.is_empty() {
        for r in &broken {
            lines.push(format!(
                "- `{}` → `{}`（APIから見えない: PAT対象外か改名/削除）",
                show(&r.path),
                r.remote.clone().unwrap_or_default()
            ));
        }
    } else {
        lines.push("- なし".to_string());
    }
    lines.push(String::new());
    lines.push("## 7. 個人リポジトリ一覧（GitHub）\n".to_string());
    lines.push("| リポジトリ | default | private | 最終push | open issues |".to_string());
    lines.push("|---|---|---|---|---|".to_string());
    let mut sorted_personal: Vec<&Repo> = personal_list.clone();
    sorted_personal.sort_by(|a, b| a.full_name.cmp(&b.full_name));
    for repo in &sorted_personal {
        lines.push(format!(
            "| `{}` | {} | {} | {} | {} |",
            repo.full_name,
            repo.default_branch,
            python_bool(repo.private),
            repo.pushed_at.chars().take(10).collect::<String>(),
            repo.open_issues
        ));
    }
    lines.push(String::new());
    lines.push("## 8. 第三者clone（参考・管理対象外）\n".to_string());
    let mut third: Vec<&Local> = locals
        .iter()
        .filter(|r| {
            r.remote
                .as_ref()
                .map(|remote| !personal_names.contains(remote))
                .unwrap_or(false)
        })
        .collect();
    third.sort_by(|a, b| a.path.cmp(&b.path));
    for r in &third {
        let mut extra: Vec<String> = Vec::new();
        if r.behind.map(|n| n > 0).unwrap_or(false) {
            extra.push(format!("遅れ{}", r.behind.unwrap_or(0)));
        }
        if r.dirty > 0 {
            extra.push(format!("変更{}", r.dirty));
        }
        lines.push(format!(
            "- `{}` ({}){}",
            show(&r.path),
            r.remote.clone().unwrap_or_default(),
            extra.join(" / ")
        ));
    }
    lines.push(String::new());
    lines.push(
        "_読み取り専用の自動レポート。ローカルリポジトリの状態とGitHub APIの突合結果。_".to_string(),
    );

    let report = format!("{}\n", lines.join("\n"));
    if fs::write(&out_path, report).is_err() {
        eprintln!("  書き込み失敗: {}", out_path);
        let _ = fs::remove_file(&gh_path);
        std::process::exit(1);
    }
    println!("  作成: {}", out_path);
    println!(
        "  要対応(未コミット): {}件 / 未push: {}件 / 未clone: {}件",
        dirty_rows.len(),
        ahead_rows.len(),
        missing.len()
    );
    let _ = fs::remove_file(&gh_path);
}

fn run_date() -> String {
    match Command::new("date").arg("+%Y-%m-%d %H:%M").output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

trait StatusWithStdin {
    fn status_with_stdin(&mut self, config: &str) -> bool;
}

impl StatusWithStdin for Command {
    fn status_with_stdin(&mut self, config: &str) -> bool {
        match self.stdin(Stdio::piped()).spawn() {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(config.as_bytes());
                }
                child.wait().map(|s| s.success()).unwrap_or(false)
            }
            Err(_) => false,
        }
    }
}
