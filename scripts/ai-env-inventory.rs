#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// Read-only inventory for the AI environment (opencode / DSH / skills / MCP).
// 元: ai-env-inventory.py
//
// Writes a Markdown report under ~/.local/share/ai-env-review/.
// No secrets are printed or written.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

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

    /// Python の len() 相当（数値など長さを持たない型は None）。
    fn py_len(&self) -> Option<usize> {
        match self {
            Json::Str(s) => Some(s.chars().count()),
            Json::Arr(items) => Some(items.len()),
            Json::Obj(fields) => Some(fields.len()),
            _ => None,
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

fn run(cmd: &[&str]) -> Option<std::process::Output> {
    let mut c = Command::new(cmd[0]);
    c.args(&cmd[1..]);
    c.output().ok()
}

fn first_line(cmd: &[&str]) -> String {
    match run(cmd) {
        Some(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let text = if stdout.is_empty() { stderr } else { stdout };
            text.trim().lines().next().unwrap_or("missing").to_string()
        }
        None => "missing".to_string(),
    }
}

/// (行数, UTF-8 バイト数)。errors="replace" 相当。
fn size(path: &Path) -> (usize, usize) {
    let raw = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&raw).to_string();
    (text.lines().count(), text.as_bytes().len())
}

fn skill_ids(path: &Path) -> Vec<String> {
    if !path.is_dir() {
        return Vec::new();
    }
    let mut ids = Vec::new();
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("SKILL.md").is_file() {
                ids.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    ids.sort();
    ids
}

/// pathlib.Path.glob("*.md") 相当（非再帰・隠しファイルも対象）。
fn count_files(path: &Path, suffix: &str) -> usize {
    if !path.is_dir() {
        return 0;
    }
    let mut count = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().ends_with(suffix) {
                count += 1;
            }
        }
    }
    count
}

fn count_rglob(base: &Path, needle: &str) -> usize {
    let mut count = 0;
    let mut stack = vec![base.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(needle) {
                count += 1;
            }
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                stack.push(entry.path());
            }
        }
    }
    count
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

fn resolve(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok()
}

fn main() {
    let home = home();
    let agents = home.join(".agents");
    let opencode = home.join(".config/opencode");
    let dsh = home.join(".dsh");
    let dsh_ar = home.join(".dsh-agentrouter");
    let out = home.join(".local/share/ai-env-review");

    let skill_paths = [agents.join("skills"), opencode.join("skills"), home.join(".claude/skills")];
    let antigravity = home.join(".gemini/config/skills");
    let project_agents = [
        home.join("ドキュメント/作業用/userscript/userscript/AGENTS.md"),
        home.join("ドキュメント/作業用/Policy_discussion_casualconversation/AGENTS.md"),
    ];

    let mut warnings: Vec<String> = Vec::new();
    let _ = fs::create_dir_all(&out);

    let now_iso = Command::new("date")
        .arg("+%Y-%m-%dT%H:%M:%S%:z")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let month = Command::new("date")
        .arg("+%Y-%m")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let path = out.join(format!("{}.md", month));

    let versions: Vec<(&str, String)> = vec![
        ("opencode", first_line(&["opencode", "--version"])),
        ("dsh", first_line(&["dsh", "--version"])),
        ("node", first_line(&["node", "--version"])),
        ("python", first_line(&["python3", "--version"])),
    ];

    let mut agents_sizes: Vec<(String, (usize, usize))> = Vec::new();
    let mut agent_files = vec![agents.join("AGENTS.md"), opencode.join("AGENTS.md")];
    agent_files.extend(project_agents.iter().cloned());
    for p in agent_files {
        if p.exists() {
            agents_sizes.push((p.display().to_string(), size(&p)));
        }
    }
    for (p, (lines, nbytes)) in &agents_sizes {
        if *lines > 200 || *nbytes > 15360 {
            warnings.push(format!("AGENTS.md が目安超過: {} ({} 行 / {} B)", p, lines, nbytes));
        }
    }

    let mut skills: Vec<(String, Vec<String>)> = Vec::new();
    for p in &skill_paths {
        skills.push((p.display().to_string(), skill_ids(p)));
    }
    let mut all_ids: Vec<(String, Vec<String>)> = Vec::new();
    for (base, ids) in &skills {
        for skill_id in ids {
            match all_ids.iter_mut().find(|(id, _)| id == skill_id) {
                Some((_, bases)) => bases.push(base.clone()),
                None => all_ids.push((skill_id.clone(), vec![base.clone()])),
            }
        }
    }
    let overlaps: Vec<(String, Vec<String>)> =
        all_ids.iter().filter(|(_, bases)| bases.len() > 1).cloned().collect();
    let mut legacy: Vec<(String, Vec<String>)> = Vec::new();
    for (skill_id, bases) in &overlaps {
        let canonical = agents.join("skills").join(skill_id);
        let mut others = Vec::new();
        for base in bases {
            if Path::new(base) == agents.join("skills") {
                continue;
            }
            let p = Path::new(base).join(skill_id);
            if is_symlink(&p) && resolve(&p).is_some() && resolve(&p) == resolve(&canonical) {
                continue;
            }
            others.push(base.clone());
        }
        if !others.is_empty() {
            legacy.push((skill_id.clone(), others));
        }
    }
    if !legacy.is_empty() {
        warnings.push(format!("旧パスのスキル複製: {} 件", legacy.len()));
    }

    let mut symlinks: Vec<PathBuf> = Vec::new();
    if antigravity.is_dir() {
        if let Ok(entries) = fs::read_dir(&antigravity) {
            symlinks.extend(entries.flatten().map(|e| e.path()));
        }
    }
    let broken_links: Vec<&PathBuf> =
        symlinks.iter().filter(|p| is_symlink(p) && !p.exists()).collect();
    if !broken_links.is_empty() {
        warnings.push(format!("壊れたスキル symlink: {} 件", broken_links.len()));
    }

    // Portability heuristic: skills that mention a specific harness.
    // A hit is not a defect; it marks an asset that may need an adapter on migration.
    let harness_names = ["opencode", "dsh", "deepseek harness", "gemini", "antigravity", "muse"];
    let mut canonical_skill_files: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(agents.join("skills")) {
        for entry in entries.flatten() {
            let p = entry.path().join("SKILL.md");
            if p.exists() {
                canonical_skill_files.push(p);
            }
        }
    }
    let mut harness_bound: Vec<(String, Vec<&str>)> = Vec::new();
    for p in &canonical_skill_files {
        let raw = fs::read(p).unwrap_or_default();
        let text = String::from_utf8_lossy(&raw).to_lowercase();
        let hits: Vec<&str> = harness_names.iter().copied().filter(|name| text.contains(name)).collect();
        if !hits.is_empty() {
            let id = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned());
            harness_bound.push((id.unwrap_or_default(), hits));
        }
    }
    let references_count = count_files(&agents.join("references"), ".md");
    let profile_count = count_files(&agents.join("profile"), ".md");

    let mcp_count: i64 = match fs::read_to_string(agents.join("mcp.json")).ok().and_then(|t| parse_json(&t)) {
        Some(registry) => {
            let value = registry.get("servers").unwrap_or(&registry);
            match value.py_len() {
                Some(n) => n as i64,
                None => {
                    warnings.push("mcp.json を読めない".to_string());
                    -1
                }
            }
        }
        None => {
            warnings.push("mcp.json を読めない".to_string());
            -1
        }
    };

    let mut dsh_rc: Option<i32> = None;
    let mut dsh_servers: Option<usize> = None;
    match run(&["dsh", "--profile", "web", "--dump-config"]) {
        Some(out) => {
            let rc = out.status.code().unwrap_or(-1);
            dsh_rc = Some(rc);
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            dsh_servers = Some(combined.matches("serverName:").count());
            if rc != 0 {
                warnings.push("dsh --dump-config が失敗".to_string());
            }
        }
        None => warnings.push("dsh --dump-config がタイムアウト/実行不可".to_string()),
    }

    let mut opencode_rc: Option<i32> = None;
    match run(&["opencode", "mcp", "list"]) {
        Some(out) => {
            let rc = out.status.code().unwrap_or(-1);
            opencode_rc = Some(rc);
            if rc != 0 {
                warnings.push("opencode mcp list が失敗".to_string());
            }
        }
        None => warnings.push("opencode mcp list がタイムアウト/実行不可".to_string()),
    }

    let mut unpinned: Vec<String> = Vec::new();
    for p in [
        opencode.join("opencode.jsonc"),
        dsh.join("profiles/web/cordis.patch.yml"),
        agents.join("mcp.json"),
    ] {
        if p.exists() {
            let text = fs::read_to_string(&p).unwrap_or_default();
            if text.contains("@latest") {
                unpinned.push(p.display().to_string());
            }
        }
    }
    if !unpinned.is_empty() {
        warnings.push(format!("@latest の未固定参照: {} ファイル", unpinned.len()));
    }

    let mut broken_refs: Vec<String> = Vec::new();
    let settings = agents.join("AGENTS.md");
    if settings.exists() {
        let text = fs::read_to_string(&settings).unwrap_or_default();
        for r in find_all(&text, "references/") {
            // references/[a-z0-9-]+\.md
            let rest = &text[r + "references/".len()..];
            let mut end = 0;
            for c in rest.chars() {
                if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' {
                    end += c.len_utf8();
                } else {
                    break;
                }
            }
            if end == 0 || !rest[end..].starts_with(".md") {
                continue;
            }
            let reference = format!("references/{}.md", &rest[..end]);
            if !broken_refs.contains(&reference) {
                broken_refs.push(reference);
            }
        }
        broken_refs.retain(|r| !agents.join(r).is_file());
    }
    if !broken_refs.is_empty() {
        warnings.push(format!("AGENTS.md の参照切れ: {} 件", broken_refs.len()));
    }

    let mut backups = 0;
    for base in [&agents, &opencode, &dsh, &dsh_ar] {
        if base.is_dir() {
            backups += count_rglob(base, ".bak");
        }
    }
    if backups > 0 {
        warnings.push(format!("バックアップ/一時ファイル: {} 件", backups));
    }

    let plugins_dir = if opencode.join("plugin").is_dir() {
        opencode.join("plugin")
    } else {
        opencode.join("plugins")
    };
    let mut plugins: Vec<String> = Vec::new();
    if plugins_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&plugins_dir) {
            plugins = entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        }
    }
    plugins.sort();

    let commands = count_files(&opencode.join("commands"), ".md");
    let agents_count = count_files(&opencode.join("agents"), ".md");

    let mut lines: Vec<String> = vec![
        format!("# AI environment inventory {}", month),
        String::new(),
        format!("Generated: {}", now_iso),
        String::new(),
        "## Versions".to_string(),
        String::new(),
        "| Tool | Version |".to_string(),
        "| --- | --- |".to_string(),
    ];
    for (k, v) in &versions {
        lines.push(format!("| {} | {} |", k, v));
    }
    lines.extend(["".to_string(), "## Context budget".to_string(), "".to_string(), "| File | Lines | Bytes |".to_string(), "| --- | --- | --- |".to_string()]);
    for (p, (nlines, nbytes)) in &agents_sizes {
        lines.push(format!("| {} | {} | {} |", p, nlines, nbytes));
    }
    lines.extend([
        "".to_string(),
        "## Skills".to_string(),
        "".to_string(),
        format!("- paths: {}", skills.len()),
        format!("- unique IDs: {}", all_ids.len()),
        format!("- legacy copies: {}", legacy.len()),
    ]);
    let mut legacy_sorted = legacy.clone();
    legacy_sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for (skill_id, bases) in &legacy_sorted {
        lines.push(format!("  - `{}`: {}", skill_id, bases.join(", ")));
    }
    lines.extend([
        "".to_string(),
        format!("- Antigravity entries: {}", symlinks.len()),
        format!("- broken symlinks: {}", broken_links.len()),
    ]);
    lines.extend([
        "".to_string(),
        "## Portability".to_string(),
        "".to_string(),
        format!("- canonical skills: {}", canonical_skill_files.len()),
        format!("- skills mentioning a harness: {} (heuristic; add an adapter on migration)", harness_bound.len()),
        format!("- references: {} files", references_count),
        format!("- profile docs: {} files", profile_count),
        format!("- legacy skill copies: {}", legacy.len()),
    ]);
    harness_bound.sort_by(|a, b| a.0.cmp(&b.0));
    for (skill_id, hits) in &harness_bound {
        lines.push(format!("  - `{}`: {}", skill_id, hits.join(", ")));
    }
    lines.extend([
        "".to_string(),
        "## MCP".to_string(),
        "".to_string(),
        format!("- registry servers: {}", mcp_count),
        format!("- dsh web servers: {} (rc={})", opt(dsh_servers), opt(dsh_rc)),
        format!("- opencode mcp list rc: {}", opt(opencode_rc)),
    ]);
    lines.extend([
        "".to_string(),
        "## Plugins / commands / agents".to_string(),
        "".to_string(),
        format!("- plugins: {}", plugins.len()),
    ]);
    for name in &plugins {
        lines.push(format!("  - {}", name));
    }
    lines.extend([format!("- commands: {}", commands), format!("- agents: {}", agents_count)]);
    lines.extend(["".to_string(), "## Drift / anti-patterns".to_string(), "".to_string()]);
    if warnings.is_empty() {
        lines.push("- none".to_string());
    } else {
        for w in &warnings {
            lines.push(format!("- WARN: {}", w));
        }
    }
    for line in [
        "",
        "## Quarterly scorecard (starter set; replace with the Dimension Brief)",
        "",
        "| Dimension | Score 1-5 | Evidence |",
        "| --- | --- | --- |",
        "| 快適さ |  |  |",
        "| 美しさ |  |  |",
        "| 整頓性 |  |  |",
        "| 効率性 |  |  |",
        "| 機能性 |  |  |",
        "| プラグイン |  |  |",
        "| 設定 |  |  |",
        "| 品質 |  |  |",
        "| 公式ベストプラクティス |  |  |",
        "| コミュニティ |  |  |",
        "| 乖離 / アンチパターン |  |  |",
        "| 可搬性（ハーネス非依存） |  |  |",
        "| 脱出性（移行・復元） |  |  |",
        "",
    ] {
        lines.push(line.to_string());
    }

    let _ = fs::write(&path, lines.join("\n"));
    println!("report: {}", path.display());
    println!("warnings: {}", warnings.len());
}

fn opt<T: ToString>(value: Option<T>) -> String {
    match value {
        Some(v) => v.to_string(),
        None => "None".to_string(),
    }
}

/// 最初の一致位置だけを返す search 相当。
fn find_all(text: &str, needle: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(idx) = text[start..].find(needle) {
        out.push(start + idx);
        start += idx + needle.len();
    }
    out
}
