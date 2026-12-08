#!/usr/bin/env rust-script
#![forbid(unsafe_code)]
// 入口 Caddy と上流の「停止」と「ハング（接続は受けるが応答しない）」を 15 秒間隔で検出する。
// 読み取り専用。復旧は watchdog（対象別の再起動）に任せる。
//
// 判定（--max-time で打ち切る。接続確立の有無で停止とハングを分ける）:
//   connect 失敗 / code=000・connect=0  → DOWN
//   connect 成功 / code=000             → HANG（受けたが応答しない）
//   code は返るが予算超過            → SLOW
//   期待しない status                → BAD
// 連続 3 回（約 45 秒）で 1 回だけ通知する。
// 元: gate-guard.sh

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn script_root() -> PathBuf {
    let arg0 = env::args_os().next().unwrap_or_default();
    let path = PathBuf::from(arg0);
    let absolute = if path.is_absolute() {
        path
    } else {
        env::current_dir().unwrap_or_default().join(path)
    };
    let parent = absolute.parent().map(Path::to_path_buf).unwrap_or_default();
    fs::canonicalize(parent.join("..")).unwrap_or(parent)
}

fn run_stdout(cmd: &str, args: &[&str]) -> String {
    match Command::new(cmd).args(args).output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    }
}

fn date_is() -> String {
    run_stdout("date", &["-Is"]).trim().to_string()
}

fn is_executable(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// site.env の `KEY=value` を読む（shell の source 相当の最小実装）。
fn site_value(path: &str, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let mut found = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                let v = v.trim();
                let v = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v);
                let v = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).unwrap_or(v);
                found = Some(v.to_string());
            }
        }
    }
    found
}

fn log_line(log: &str, text: &str) {
    if let Ok(meta) = fs::metadata(log) {
        if meta.len() > 524288 {
            let _ = fs::rename(log, format!("{}.1", log));
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(file, "{} {}", date_is(), text);
    }
}

fn listening(port: &str) -> bool {
    !run_stdout("ss", &["-ltnH", &format!("sport = :{}", port)]).trim().is_empty()
}

fn classify(name: &str, url: &str, expect: &str, budget: &str, header: &str) -> String {
    let mut args: Vec<&str> = vec![
        "-q", "--noproxy", "*", "-s", "-o", "/dev/null", "-w", "%{http_code} %{time_connect} %{time_total}",
        "--max-time", budget,
    ];
    if !header.is_empty() {
        args.push("-H");
        args.push(header);
    }
    args.push(url);
    let out = run_stdout("curl", &args);
    let fields: Vec<&str> = out.split_whitespace().collect();
    let mut code = fields.first().copied().unwrap_or("");
    let connect = fields.get(1).copied().unwrap_or("");
    let total = fields.get(2).copied().unwrap_or("");
    if code.is_empty() || code == "000" {
        code = "000";
    }

    if code == "000" {
        // 接続が確立していれば「受けたが応答しない」＝ハング、確立しなければ停止
        let connected = connect.parse::<f64>().unwrap_or(0.0) > 0.0;
        if connected {
            return format!("{}=HANG({}s)", name, total);
        }
        return format!("{}=DOWN({}s)", name, total);
    }

    let expected = match expect {
        "any" => true,
        "2xx3xx" => code.len() == 3 && (code.starts_with('2') || code.starts_with('3')),
        _ => code == expect,
    };
    if expected {
        return String::new();
    }

    // 応答はあるが期待と違う／予算ぎりぎり
    let elapsed = total.parse::<f64>().unwrap_or(0.0);
    let limit = budget.parse::<f64>().unwrap_or(0.0);
    if elapsed >= limit * 0.9 {
        format!("{}=SLOW({}s/{})", name, total, code)
    } else {
        format!("{}=BAD({})", name, code)
    }
}

fn main() {
    let root = script_root().to_string_lossy().into_owned();
    let log = env::var("GATE_GUARD_LOG").unwrap_or_else(|_| format!("{}/docs/gate-guard.log", root));
    let state_dir = env::var("GATE_GUARD_STATE_DIR").unwrap_or_else(|_| {
        format!("{}/dsh-gate-guard", env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string()))
    });
    let _ = fs::create_dir_all(&state_dir);
    let _ = fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o700));
    let miss_file = format!("{}/miss", state_dir);
    let alerted_file = format!("{}/alerted", state_dir);
    let notify =
        env::var("GATE_GUARD_NOTIFY").unwrap_or_else(|_| format!("{}/.local/bin/dsh-notify.sh", env::var("HOME").unwrap_or_default()));

    let site = format!("{}/site.env", root);
    let public_host = site_value(&site, "PUBLIC_HOST")
        .or_else(|| env::var("PUBLIC_HOST").ok())
        .unwrap_or_else(|| "app.serpent.pp.ua".to_string());

    // 既定値は本番。試験時は環境変数で差し替える。
    let ports = env::var("GATE_GUARD_PORTS").unwrap_or_else(|_| "14443 14445 14446".to_string());
    // name|url|expect|budget|extra-header
    let default_probes = format!(
        "entry-caddy|http://127.0.0.1:14490/__health|200|2|\n\
         gate-caddy|http://127.0.0.1:14491/__health|200|2|\n\
         oauth2-agent|http://127.0.0.1:14181/ping|200|2|\n\
         oauth2-code|http://127.0.0.1:14183/ping|200|2|\n\
         pocket-id|http://127.0.0.1:14111/.well-known/openid-configuration|200|3|\n\
         dsh|http://127.0.0.1:3081/|any|5|\n\
         opencode|http://127.0.0.1:49374/|2xx3xx|8|\n\
         ingress-app|http://127.0.0.1:14445/|302|3|Host: {}",
        public_host
    );
    let probes = env::var("GATE_GUARD_PROBES").unwrap_or(default_probes);

    let mut down: Vec<String> = Vec::new();
    for port in ports.split_whitespace() {
        if !listening(port) {
            down.push(format!(":{}={}", port, "MISSING_LISTENER"));
        }
    }
    for probe in probes.lines() {
        let fields: Vec<&str> = probe.splitn(5, '|').collect();
        let name = fields.first().copied().unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let url = fields.get(1).copied().unwrap_or("");
        let expect = fields.get(2).copied().unwrap_or("");
        let budget = fields.get(3).copied().unwrap_or("");
        let header = fields.get(4).copied().unwrap_or("");
        let result = classify(name, url, expect, budget, header);
        if !result.is_empty() {
            down.push(result);
        }
    }

    if down.is_empty() {
        if Path::new(&miss_file).exists() || Path::new(&alerted_file).exists() {
            let previous = fs::read_to_string(&miss_file).unwrap_or_else(|_| "unknown".to_string());
            log_line(&log, &format!("recovered (was: {} consecutive misses)", previous.trim()));
            let _ = fs::remove_file(&miss_file);
            let _ = fs::remove_file(&alerted_file);
        }
        return;
    }

    let previous: i64 = fs::read_to_string(&miss_file).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let miss = previous + 1;
    let _ = fs::write(&miss_file, format!("{}\n", miss));
    let detail = down.join(" ");

    if miss < 3 {
        // デプロイ中の 15 秒未満の揺れでログを埋めない
        if miss == 1 {
            log_line(&log, &format!("miss #1: {}", detail));
        }
        return;
    }
    if Path::new(&alerted_file).exists() {
        return;
    }
    let _ = fs::write(&alerted_file, "");

    let kind = if detail.contains("HANG") {
        "HANG"
    } else if detail.contains("DOWN") {
        "DOWN"
    } else {
        "DEGRADED"
    };

    let ps_snapshot = run_stdout(
        "docker",
        &["ps", "-a", "--filter", "name=dsh-passkey", "--format", "{{.Names}}={{.State}}"],
    );
    let ps_snapshot = ps_snapshot.lines().collect::<Vec<_>>().join(" ");
    log_line(
        &log,
        &format!(
            "ALERT kind={} miss={} detail={} containers=[{}]",
            kind, miss, detail, ps_snapshot
        ),
    );
    eprintln!("gate-guard: {} ({} misses)", detail, miss);

    if is_executable(&notify) {
        let _ = Command::new(&notify)
            .arg(format!("DSH gate {}: {}", kind, detail))
            .arg("high")
            .arg(format!(
                "{}回連続。watchdog が対象別に再起動します。詳細: docs/gate-guard.log",
                miss
            ))
            .status();
    }
}
