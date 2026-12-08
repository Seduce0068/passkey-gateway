#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// ホームの秘密残存・権限の定期スキャン（値を表示しない）
// 元: security-scan-home.sh（std のみ。秘密値は pattern:relpath だけを出力する）
//
// 2026-12-02: 全走査が 240 秒を超えて verify-all をタイムアウトさせていたため、
// ディレクトリ単位で枝刈りする walk へ変更した（rglob は skip 判定の前に
// キャッシュやツールチェーンへ降りてしまい、400 万ファイルを走査していた）。

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const SKIP_NAMES: &[&str] = &[
    ".cache", "node_modules", ".bun", ".cargo", ".rustup", ".npm", ".npm-global", ".vscode",
    ".vscode-server", ".git", "target", "references", ".devin", ".gemini", ".antigravity-ide",
    ".var", "opencode_opencoderust", "repos", "desktop", "site-packages", "uv", ".elan",
    ".gradle", ".m2", ".android", ".conda", ".pyenv", "venv", ".venv", "__pycache__",
    "snap", ".Trash",
];
const SKIP_PREFIXES: &[&str] = &[
    ".config/microsoft-edge", ".mozilla", ".config/BraveSoftware", ".config/google-chrome",
    ".config/chromium", ".config/Code/Cache", ".config/Code/CachedData", ".config/Code/User/History",
    "ドキュメント/作業用/opencode/", "repos/onoderakeita/opencode/",
    ".local/share/pnpm/", ".local/share/flatpak/", ".local/share/fnm/", ".local/share/uv/",
    ".local/share/mise/", ".local/share/bun/", ".local/share/android-sdk/", ".local/share/kiri/",
    ".local/share/Trash/", ".local/share/opencode/snapshot/", ".local/share/opencode/mcp/",
    ".local/share/opencode/log/", "go/pkg/mod/", ".android/avd/",
    // セッション/会話ログの保管庫は巨大。設定・秘密の走査対象から外す（値は別途扱わない）
    ".dsh/storages/", ".dsh/profiles/", ".dsh/logs/",
    ".dsh-agentrouter/storages/", ".dsh-agentrouter/profiles/", ".dsh-agentrouter/logs/",
];
const ALLOW: &[&str] = &[
    ".config/opencode/dsh.env", ".config/opencode/.env", ".config/opencode/.envc",
    ".local/share/opencode/auth.json", ".local/share/opencode/data/auth.json",
    ".dsh/.credentials.yaml", ".omo/agent/auth.json",
    ".dsh/.env", ".dsh-agentrouter/.env",
];
const BINARY_SUFFIXES: &[&str] = &[
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".pdf", ".zip", ".gz", ".xz", ".zst",
    ".deb", ".rpm", ".iso", ".mp4", ".woff", ".woff2", ".ttf",
];
// world-writable の除外（従来踏襲）
const WW_SKIP: &[&str] = &[".nix-profile", "ダウンロード", "desktop", ".local/share", ".config", "bin/"];

const SKIP_BYTES: u64 = 512 * 1024;

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

/// 拡張子を小文字で返す（os.path.splitext(name)[1].lower() 相当）。
fn lower_ext(name: &str) -> String {
    match Path::new(name).extension() {
        Some(ext) => format!(".{}", ext.to_string_lossy().to_lowercase()),
        None => String::new(),
    }
}

fn has_prefixed_token(text: &str, prefix: &str, allowed: fn(u8) -> bool, min: usize) -> bool {
    let bytes = text.as_bytes();
    let pre = prefix.as_bytes();
    if pre.is_empty() {
        return false;
    }
    let mut i = 0;
    while i + pre.len() <= bytes.len() {
        if &bytes[i..i + pre.len()] == pre {
            let mut n = 0;
            let mut j = i + pre.len();
            while j < bytes.len() && allowed(bytes[j]) {
                n += 1;
                j += 1;
            }
            if n >= min {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn is_alnum_underscore(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_alnum_dash_underscore(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_upper_digit(b: u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_digit()
}

/// patterns 辞書の順序（github, openrouter, nvidia, aws, gitlab, anthropic）を保つ。
fn secret_pattern(text: &str) -> Option<&'static str> {
    if has_prefixed_token(text, "github_pat_", is_alnum_underscore, 30)
        || has_prefixed_token(text, "ghp_", is_alnum_underscore, 30)
    {
        return Some("github");
    }
    if has_prefixed_token(text, "sk-or-v1-", |b| b.is_ascii_alphanumeric(), 30) {
        return Some("openrouter");
    }
    if has_prefixed_token(text, "nvapi-", is_alnum_dash_underscore, 20) {
        return Some("nvidia");
    }
    if has_prefixed_token(text, "AKIA", is_upper_digit, 16) {
        return Some("aws");
    }
    if has_prefixed_token(text, "glpat-", is_alnum_dash_underscore, 20) {
        return Some("gitlab");
    }
    if has_prefixed_token(text, "sk-ant-", is_alnum_dash_underscore, 20) {
        return Some("anthropic");
    }
    None
}

struct Scan {
    hits: Vec<String>,
    ww: Vec<String>,
    scanned: usize,
    skipped_dirs: usize,
}

impl Scan {
    fn walk(&mut self, dir: &Path, rel_dir: &str) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(_) => return,
        };
        let mut dirs: Vec<(String, PathBuf)> = Vec::new();
        let mut files: Vec<(String, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                let rel = if rel_dir == "." { name.clone() } else { format!("{}/{}", rel_dir, name) };
                if SKIP_NAMES.contains(&name.as_str()) {
                    self.skipped_dirs += 1;
                    continue;
                }
                let with_slash = format!("{}/", rel);
                if SKIP_PREFIXES.iter().any(|pre| with_slash.starts_with(pre)) {
                    self.skipped_dirs += 1;
                    continue;
                }
                dirs.push((rel, entry.path()));
            } else {
                files.push((name, entry.path()));
            }
        }
        for (name, path) in files {
            self.check_file(&name, &path, rel_dir);
        }
        for (rel, path) in dirs {
            self.walk(&path, &rel);
        }
    }

    fn check_file(&mut self, name: &str, path: &Path, rel_dir: &str) {
        let rel = if rel_dir == "." { name.to_string() } else { format!("{}/{}", rel_dir, name) };
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(_) => return,
        };
        if meta.file_type().is_symlink() {
            return;
        }
        // 資格情報の world-writable 判定（秘密スキャンより軽いので先に実施）
        if meta.permissions().mode() & 0o002 != 0 && !WW_SKIP.iter().any(|pre| rel.starts_with(pre)) {
            self.ww.push(rel.clone());
        }
        if ALLOW.contains(&rel.as_str()) {
            return;
        }
        if meta.len() > SKIP_BYTES {
            return;
        }
        if BINARY_SUFFIXES.contains(&lower_ext(name).as_str()) {
            return;
        }
        self.scanned += 1;
        let mut raw = Vec::new();
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(_) => return,
        };
        if file.take(SKIP_BYTES + 1).read_to_end(&mut raw).is_err() {
            return;
        }
        if raw[..raw.len().min(4096)].contains(&0) {
            return;
        }
        let text = String::from_utf8_lossy(&raw)
            .replace("AKIAIOSFODNN7EXAMPLE", "");
        if let Some(pattern) = secret_pattern(&text) {
            self.hits.push(format!("{}:{}", pattern, rel));
        }
    }
}

fn now_iso() -> String {
    // datetime.now().astimezone().isoformat(timespec='seconds') 相当
    match std::process::Command::new("date").arg("+%Y-%m-%dT%H:%M:%S%:z").output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => "unknown".to_string(),
    }
}

fn main() {
    let home = home();
    let root = home.join("document/deepseek-harness/default-workspace/passkey-gateway");
    let log = root.join("docs/security-scan.log");

    let mut scan = Scan { hits: Vec::new(), ww: Vec::new(), scanned: 0, skipped_dirs: 0 };
    scan.walk(&home, ".");

    // 資格情報の権限
    let mut badperm: Vec<String> = Vec::new();
    for rel in [
        ".config/opencode/dsh.env", ".config/opencode/.env", ".config/opencode/.envc",
        ".local/share/opencode/auth.json", ".ssh/authorized_keys", ".config/github/token.env",
        ".dsh/.credentials.yaml", ".cloudflared/config.yml", ".cloudflared/token", ".config/cloudflare/api-token",
        ".config/homeassistant/muse-token", ".config/homeassistant/muse-access.env",
        ".config/homeassistant/muse-relay.env", ".config/opencode/secrets/context7.key",
        ".config/opencode/secrets/gemini.key", ".config/opencode/secrets/jarvis-admin-token",
        ".config/opencode/secrets/logfare.key", ".config/opencode/secrets/radeon.key",
        ".config/cloudflare/pc-bridge-token", ".config/cloudflare/pc-bridge-access.env",
        ".config/cloudflare/pc-bridge-gw.env", ".config/cloudflare/pc-bridge-ntfy.env",
    ] {
        let p = home.join(rel);
        if p.exists() {
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if meta.permissions().mode() & 0o077 != 0 {
                    badperm.push(rel.to_string());
                }
            }
        }
    }

    let ok = scan.hits.is_empty() && scan.ww.is_empty() && badperm.is_empty();
    let mut out = format!(
        "{} {} secrets={} world_writable={} bad_perms={} scanned={} skipped_dirs={}",
        now_iso(),
        if ok { "PASS" } else { "FAIL" },
        scan.hits.len(),
        scan.ww.len(),
        badperm.len(),
        scan.scanned,
        scan.skipped_dirs
    );
    if !ok {
        for h in scan.hits.iter().take(10) {
            out.push_str(&format!("\n  secret: {}", h));
        }
        for w in scan.ww.iter().take(10) {
            out.push_str(&format!("\n  world-writable: {}", w));
        }
        for b in badperm.iter().take(5) {
            out.push_str(&format!("\n  bad-perm: {}", b));
        }
    }

    println!("{}", out);
    if let Some(parent) = log.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&log) {
        let _ = writeln!(f, "{}", out);
    }
    std::process::exit(if ok { 0 } else { 1 });
}
