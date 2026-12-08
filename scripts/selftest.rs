#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// リポジトリ内スクリプト・設定・ドキュメントリンクの自己検査
// 元: selftest.sh

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// ---------------------------------------------------------------------------
// 補助
// ---------------------------------------------------------------------------

fn run_ok(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn which(bin: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        let candidate = dir.join(bin);
        if let Ok(meta) = fs::metadata(&candidate) {
            if meta.is_file() && meta.permissions().mode() & 0o111 != 0 {
                return Some(candidate);
            }
        }
    }
    None
}

use std::os::unix::fs::PermissionsExt;

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn date_is() -> String {
    Command::new("date")
        .arg("-Is")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// bash の `dir/*.suffix` 相当（隠しファイルは含めない、辞書順）。
fn list_files(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') && path.is_file() && name.ends_with(suffix) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn strip_prefix_root(path: &Path, root: &str) -> String {
    let text = path.to_string_lossy().into_owned();
    let prefix = format!("{}/", root);
    text.strip_prefix(&prefix).unwrap_or(&text).to_string()
}

// ---------------------------------------------------------------------------
// JSON 検証（std のみ）
// ---------------------------------------------------------------------------

struct Validator<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Validator<'a> {
    fn valid(text: &'a str) -> bool {
        let mut v = Validator { bytes: text.as_bytes(), pos: 0 };
        v.skip_ws();
        if !v.value() {
            return false;
        }
        v.skip_ws();
        v.pos == v.bytes.len()
    }

    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn value(&mut self) -> bool {
        self.skip_ws();
        match self.bytes.get(self.pos).copied() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string(),
            Some(b't') => self.literal("true"),
            Some(b'f') => self.literal("false"),
            Some(b'n') => self.literal("null"),
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            _ => false,
        }
    }

    fn literal(&mut self, word: &str) -> bool {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            true
        } else {
            false
        }
    }

    fn object(&mut self) -> bool {
        self.pos += 1; // '{'
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return true;
        }
        loop {
            self.skip_ws();
            if !self.string() {
                return false;
            }
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return false;
            }
            self.pos += 1;
            if !self.value() {
                return false;
            }
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return true;
                }
                _ => return false,
            }
        }
    }

    fn array(&mut self) -> bool {
        self.pos += 1; // '['
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return true;
        }
        loop {
            if !self.value() {
                return false;
            }
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return true;
                }
                _ => return false,
            }
        }
    }

    fn string(&mut self) -> bool {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return false;
        }
        self.pos += 1;
        while let Some(&c) = self.bytes.get(self.pos) {
            self.pos += 1;
            match c {
                b'"' => return true,
                b'\\' => {
                    let esc = match self.bytes.get(self.pos) {
                        Some(&x) => x,
                        None => return false,
                    };
                    self.pos += 1;
                    match esc {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                        b'u' => {
                            if self.pos + 4 > self.bytes.len()
                                || !self.bytes[self.pos..self.pos + 4].iter().all(|x| x.is_ascii_hexdigit())
                            {
                                return false;
                            }
                            self.pos += 4;
                        }
                        _ => return false,
                    }
                }
                0x00..=0x1f => return false,
                _ => {}
            }
        }
        false
    }

    fn number(&mut self) -> bool {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        let integer = self.pos;
        while matches!(self.bytes.get(self.pos), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == integer {
            return false;
        }
        if self.bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            let fraction = self.pos;
            while matches!(self.bytes.get(self.pos), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == fraction {
                return false;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exponent = self.pos;
            while matches!(self.bytes.get(self.pos), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == exponent {
                return false;
            }
        }
        self.pos > start
    }
}

fn json_valid(text: &str) -> bool {
    Validator::valid(text)
}

/// jsonc 用に `//` コメントを文字列外だけ除去する（元の strip() 相当）。
fn strip_js_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let n = chars.len();
    let mut in_string = false;
    while i < n {
        let c = chars[i];
        if in_string {
            out.push(c);
            if c == '\\' && i + 1 < n {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < n && chars[i + 1] == '/' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn collect_json(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_json(&path, out);
            } else if path
                .file_name()
                .map(|name| name.to_string_lossy().ends_with(".json"))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
}

/// PyYAML がある場合のみ YAML を検証する（元と同じく無ければスキップ）。
fn yaml_check(root: &str) -> (Vec<String>, usize) {
    let script = r#"
import pathlib, sys
try:
    import yaml
except ImportError:
    print('COUNT 0')
    sys.exit(0)
root = pathlib.Path(sys.argv[1]); bad = 0
class L(yaml.SafeLoader): pass
L.add_multi_constructor('tag:yaml.org,2002:js', lambda l, s, n: None)
for p in list(root.glob('*.yml')) + list(root.rglob('*.yaml')) + list(root.glob('*.compose.yml')):
    t = p.read_text(errors='ignore')
    if '{{' in t:
        continue
    try:
        yaml.load(t, Loader=L)
    except Exception:
        print('  NG(yaml): ' + p.name)
        bad += 1
print('COUNT %d' % bad)
"#;
    match Command::new("python3").arg("-c").arg(script).arg(root).output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            let mut lines = Vec::new();
            let mut count = 0;
            for line in text.lines() {
                if let Some(n) = line.strip_prefix("COUNT ") {
                    count = n.parse().unwrap_or(0);
                } else {
                    lines.push(line.to_string());
                }
            }
            (lines, count)
        }
        Err(_) => (Vec::new(), 0),
    }
}

/// `[text](target)` を列挙する（元の正規表現相当）。
fn markdown_links(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(close) = chars[i + 1..].iter().position(|&c| c == ']') {
                let close = i + 1 + close;
                if close > i + 1 && chars.get(close + 1) == Some(&'(') {
                    if let Some(paren) = chars[close + 2..].iter().position(|&c| c == ')') {
                        let target: String = chars[close + 2..close + 2 + paren].iter().collect();
                        out.push(target);
                        i = close + 2 + paren + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

fn doc_links(root: &str) -> usize {
    let docs = PathBuf::from(format!("{}/docs", root));
    let mut bad = 0;
    let mut files: Vec<PathBuf> = list_files(&docs, ".md");
    files.sort();
    for md in files {
        let text = match fs::read_to_string(&md) {
            Ok(text) => text,
            Err(_) => continue,
        };
        for target in markdown_links(&text) {
            let target = target.split('#').next().unwrap_or("");
            if target.is_empty() || target.starts_with("http") || target.starts_with("mailto:") {
                continue;
            }
            let candidate = if target.starts_with('/') {
                PathBuf::from(target)
            } else {
                md.parent().unwrap_or(Path::new(".")).join(target)
            };
            if !candidate.exists() {
                if bad < 5 {
                    println!("  NG(link): {} -> {}", md.file_name().unwrap_or_default().to_string_lossy(), target);
                }
                bad += 1;
            }
        }
    }
    println!("  doc links: NG={}", bad);
    bad
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let root = format!("{}/document/deepseek-harness/default-workspace/passkey-gateway", home);
    let mut fail = false;

    println!("== selftest ==");

    // 1) shell構文
    let mut sh_ok = 0;
    let mut sh_ng = 0;
    let mut shell_files = list_files(&PathBuf::from(format!("{}/scripts", root)), ".sh");
    shell_files.extend(list_files(
        &PathBuf::from(format!("{}/docs/agents-skills-review-proposals", root)),
        ".sh",
    ));
    for file in &shell_files {
        if run_ok("bash", &["-n", &file.to_string_lossy()]) {
            sh_ok += 1;
        } else {
            println!("  NG(shell): {}", strip_prefix_root(file, &root));
            sh_ng += 1;
            fail = true;
        }
    }
    println!("  shell syntax: OK={} NG={}", sh_ok, sh_ng);

    // 1b) jarvisのスクリプト構文（存在する場合）
    let mut jok = 0;
    let mut jng = 0;
    for file in list_files(
        &PathBuf::from(format!("{}/ドキュメント/作業用/jarvis/jarvis/infra/scripts", home)),
        ".sh",
    ) {
        if run_ok("bash", &["-n", &file.to_string_lossy()]) {
            jok += 1;
        } else {
            println!(
                "  NG(jarvis shell): {}",
                file.file_name().unwrap_or_default().to_string_lossy()
            );
            jng += 1;
            fail = true;
        }
    }
    if jok > 0 {
        println!("  jarvis infra shell: OK={} NG={}", jok, jng);
    }

    // 2) python構文
    let mut py_ok = 0;
    let mut py_ng = 0;
    for file in list_files(&PathBuf::from(format!("{}/scripts", root)), ".py") {
        if run_ok("python3", &["-m", "py_compile", &file.to_string_lossy()]) {
            py_ok += 1;
        } else {
            println!("  NG(python): {}", strip_prefix_root(&file, &root));
            py_ng += 1;
            fail = true;
        }
    }
    let _ = fs::remove_dir_all(format!("{}/scripts/__pycache__", root));
    println!("  python syntax: OK={} NG={}", py_ok, py_ng);

    // 3) 必須ファイル
    let required = [
        "scripts/health-report.sh",
        "scripts/backup-offsite.sh",
        "scripts/verify-backup.sh",
        "scripts/root-helper.sh",
        "scripts/status-dashboard.sh",
        "scripts/security-scan-home.sh",
        "scripts/advisory-check.sh",
        "scripts/start-gate-stack.sh",
        "scripts/watchdog.sh",
        "docs/INDEX.md",
        "docs/STATUS.md",
        "docs/pending-root-actions.md",
    ];
    let mut missing = 0;
    for file in required {
        if !Path::new(&format!("{}/{}", root, file)).is_file() {
            println!("  NG(missing): {}", file);
            missing += 1;
            fail = true;
        }
    }
    println!("  required files: missing={}", missing);

    // 4) JSON/YAML（主要設定）
    let mut py_lines: Vec<String> = Vec::new();
    let mut bad = 0usize;
    let mut json_files = Vec::new();
    collect_json(&PathBuf::from(&root), &mut json_files);
    for file in &json_files {
        let valid = fs::read_to_string(file).map(|text| json_valid(&text)).unwrap_or(false);
        if !valid {
            py_lines.push(format!("  NG(json): {}", file.file_name().unwrap_or_default().to_string_lossy()));
            bad += 1;
        }
    }
    for file in list_files(&PathBuf::from(&root), ".jsonc") {
        let valid = fs::read_to_string(&file)
            .map(|text| json_valid(&strip_js_comments(&text)))
            .unwrap_or(false);
        if !valid {
            py_lines.push(format!("  NG(json): {}", file.file_name().unwrap_or_default().to_string_lossy()));
            bad += 1;
        }
    }
    let (yaml_lines, yaml_bad) = yaml_check(&root);
    py_lines.extend(yaml_lines);
    bad += yaml_bad;
    py_lines.push(format!("  JSON/YAML: NG={}", bad));
    let py_out = py_lines.join("\n");
    if bad > 0 {
        println!("{}", py_out);
        fail = true;
    }
    for line in py_lines.iter().filter(|line| !line.starts_with("  JSON/YAML:")) {
        println!("{}", line);
    }

    // 5) ドキュメントリンク
    if doc_links(&root) > 0 {
        fail = true;
    }

    // 6) 外部プラグイン・ツール・Leanポリシー検証
    let merge_js = format!("{}/.dsh/plugins/dsh-credentials-merge/index.js", home);
    if Path::new(&merge_js).is_file() && which("node").is_some() {
        if run_ok("node", &["--check", &merge_js]) {
            println!("  OK   node --check: dsh-credentials-merge/index.js");
        } else {
            println!("  NG   node --check: dsh-credentials-merge/index.js");
            fail = true;
        }
    }
    for bin in ["agy-judge", "worker-dispatch"] {
        let bin_path = format!("{}/.local/bin/{}", home, bin);
        if is_executable(Path::new(&bin_path)) {
            if run_ok(&bin_path, &["--help"]) {
                println!("  OK   {} --help", bin);
            } else {
                println!("  NG   {} --help", bin);
                fail = true;
            }
        }
    }
    let pg_dir = format!("{}/document/deepseek-harness/default-workspace/policy-guard", home);
    let lake_bin = which("lake").unwrap_or_else(|| PathBuf::from(format!("{}/.elan/bin/lake", home)));
    if is_executable(&lake_bin) && Path::new(&pg_dir).is_dir() && Path::new(&format!("{}/CheckAxioms.lean", pg_dir)).exists() {
        let out = Command::new(&lake_bin)
            .args(["env", "lean", "CheckAxioms.lean"])
            .current_dir(&pg_dir)
            .output();
        let (ok, text) = match out {
            Ok(out) => (
                out.status.success(),
                format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
            ),
            Err(_) => (false, String::new()),
        };
        if ok && !text.contains("sorryAx") {
            println!("  OK   policy-guard axioms (no sorryAx)");
        } else {
            println!("  NG   policy-guard axioms");
            fail = true;
        }
    }

    let result = if !fail { "PASS" } else { "FAIL" };

    println!("== caddy / compose の静的検証 ==");
    if which("docker").is_some() {
        for file in ["trial/caddy/Caddyfile.gate", "login-entry/Caddyfile.login"] {
            let mounted = format!("{}/{}:/etc/caddy/Caddyfile:ro", root, file);
            let ok = run_ok(
                "docker",
                &[
                    "run",
                    "--rm",
                    "--env",
                    "PUBLIC_HOST=app.serpent.pp.ua",
                    "--env",
                    "ID_HOST=id.serpent.pp.ua",
                    "--env",
                    "CODE_HOST=code.serpent.pp.ua",
                    "-v",
                    &mounted,
                    "caddy:2-alpine",
                    "caddy",
                    "validate",
                    "--config",
                    "/etc/caddy/Caddyfile",
                    "--adapter",
                    "caddyfile",
                ],
            );
            if ok {
                println!("  OK   caddy validate: {}", file);
            } else {
                println!("  NG   caddy validate: {}", file);
                fail = true;
            }
        }
        for dir in ["trial", "login-entry", "register"] {
            let args: Vec<String> = match dir {
                "trial" => vec![
                    "-f".into(),
                    format!("{}/trial/compose.trial.yaml", root),
                    "-f".into(),
                    format!("{}/trial/compose.trial.override.yaml", root),
                ],
                "login-entry" => vec!["-f".into(), format!("{}/login-entry/compose.login.yaml", root)],
                _ => vec!["-f".into(), format!("{}/register/compose.register.yaml", root)],
            };
            let mut command = Command::new("docker");
            command.arg("compose");
            for arg in &args {
                command.arg(arg);
            }
            let ok = command
                .args(["config", "-q"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                println!("  OK   compose config: {}", dir);
            } else {
                println!("  NG   compose config: {}", dir);
                fail = true;
            }
        }
    } else {
        println!("  --   docker が無いためスキップ");
    }

    println!("== unit tests ==");
    for test in list_files(&PathBuf::from(format!("{}/scripts", root)), ".py")
        .into_iter()
        .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("test_")).unwrap_or(false))
    {
        let out = Command::new("timeout")
            .args(["120", "python3", &test.to_string_lossy()])
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .output();
        let ok = out.as_ref().map(|o| o.status.success()).unwrap_or(false);
        if let Ok(out) = &out {
            let mut combined = out.stdout.clone();
            combined.extend_from_slice(&out.stderr);
            let _ = fs::write("/tmp/selftest-unittest.log", combined);
        }
        if ok {
            println!("  OK   {}", test.file_name().unwrap_or_default().to_string_lossy());
        } else {
            println!("  NG   {}", test.file_name().unwrap_or_default().to_string_lossy());
            fail = true;
        }
    }

    println!("== ゲート回帰検証 ==");
    let verify_gate = format!("{}/scripts/verify-gate.sh", root);
    if is_executable(Path::new(&verify_gate)) {
        let out = Command::new("timeout")
            .args(["180", &verify_gate])
            .output();
        let ok = out.as_ref().map(|o| o.status.success()).unwrap_or(false);
        if let Ok(out) = &out {
            let mut combined = out.stdout.clone();
            combined.extend_from_slice(&out.stderr);
            let _ = fs::write("/tmp/selftest-gate.log", combined);
        }
        if ok {
            println!("  OK   verify-gate.sh");
        } else {
            println!("  NG   verify-gate.sh（/tmp/selftest-gate.log）");
            fail = true;
        }
    }

    println!("== RESULT: {} ==", result);
    // health-report が鮮度判定できるよう、時刻付きで記録する
    let log_path = env::var("SELFTEST_LOG").unwrap_or_else(|_| docs_log_path());
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&log_path) {
        use std::io::Write;
        let _ = writeln!(file, "{} RESULT: {}", date_is(), result);
    }
    std::process::exit(if fail { 1 } else { 0 });
}

fn docs_log_path() -> String {
    let arg0 = env::args_os().next().unwrap_or_default();
    let path = PathBuf::from(arg0);
    let absolute = if path.is_absolute() {
        path
    } else {
        env::current_dir().unwrap_or_default().join(path)
    };
    let dir = absolute.parent().map(Path::to_path_buf).unwrap_or_default();
    dir.join("../docs/selftest.log").to_string_lossy().into_owned()
}
