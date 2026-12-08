#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::Command;

fn home() -> String { env::var("HOME").unwrap_or_default() }

fn main() {
    let home = home();
    let lab_home = env::var("DSH_LAB_HOME").unwrap_or_else(|_| format!("{}/.dsh-lab", home));
    let lab_port: String = env::var("DSH_LAB_PORT").unwrap_or_else(|_| "3180".to_string());
    let lab_unit = "dsh-lab";
    let prod_home = format!("{}/.dsh", home);
    let dsh_bin = format!("{}/.npm-global/bin/dsh", home);

    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().cloned().unwrap_or_default();

    match cmd.as_str() {
        "setup" => {
            let mut count = 6usize;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--count" {
                    if i + 1 < args.len() { count = args[i+1].parse().unwrap_or(6); i += 2; continue; }
                    eprintln!("unknown option: {}", args[i]); std::process::exit(1);
                } else {
                    eprintln!("unknown option: {}", args[i]); std::process::exit(1);
                }
            }
            if !std::path::Path::new(&format!("{}/sessions", prod_home)).is_dir() {
                eprintln!("no production sessions at {}/sessions", prod_home);
                std::process::exit(1);
            }
            let _ = fs::create_dir_all(&lab_home);
            println!("building {}", lab_home);
            build_samples(&prod_home, &lab_home, count);
            println!("do not run setup while the lab is up");
        }
        "start" => {
            let active = Command::new("systemctl").args(["--user","is-active",&format!("{}.service", lab_unit)]).output().map(|o| o.status.success()).unwrap_or(false);
            if active { println!("already running"); return; }
            if !std::path::Path::new(&lab_home).is_dir() { eprintln!("run 'setup' first"); std::process::exit(1); }
            let _ = Command::new("systemctl").args(["--user","reset-failed",&format!("{}.service", lab_unit)]).status();
            let path_env = format!("{}/.npm-global/bin:/usr/local/bin:/usr/bin:/bin", home);
            let mut child = Command::new("systemd-run");
            child.args(["--user", &format!("--unit={}", lab_unit), "--collect"]);
            child.arg("/usr/bin/env").arg("-i")
                .arg(format!("HOME={}", home))
                .arg(format!("DSH_HOME={}", lab_home))
                .arg(format!("PATH={}", path_env))
                .arg("/usr/bin/bwrap").arg("--dev-bind").arg("/").arg("/")
                .arg("--ro-bind").arg(&prod_home).arg(&prod_home)
                .arg("--ro-bind").arg(format!("{}/.dsh-agentrouter", home)).arg(format!("{}/.dsh-agentrouter", home))
                .arg("--chdir").arg(&home)
                .arg(&dsh_bin).arg("web").arg("--host").arg("127.0.0.1").arg("--port").arg(&lab_port).arg("--no-open");
            child.stdout(std::process::Stdio::null());
            let status = child.status();
            if !status.map(|s| s.success()).unwrap_or(false) { eprintln!("failed to start {}", lab_unit); std::process::exit(1); }
            println!("starting {} on 127.0.0.1:{}", lab_unit, lab_port);
            for _ in 0..45 {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let code = Command::new("curl").args(["-s","-o","/dev/null","-w","%{http_code}","--max-time","2",&format!("http://127.0.0.1:{}/", lab_port)]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|_| "000".to_string());
                match code.as_str() { "200" | "302" | "303" | "401" => { println!("ready (HTTP {})", code); return; } _ => {} }
            }
            eprintln!("lab did not answer on :{} (journalctl --user -u {})", lab_port, lab_unit);
            std::process::exit(1);
        }
        "stop" => {
            let _ = Command::new("systemctl").args(["--user","stop",&format!("{}.service", lab_unit)]).status();
            println!("stopped");
        }
        "status" => {
            let unit_status = Command::new("systemctl").args(["--user","is-active",&format!("{}.service", lab_unit)]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
            let size = Command::new("du").args(["-sh",&lab_home]).output().map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("").to_string()).unwrap_or_default();
            let http = Command::new("curl").args(["-s","-o","/dev/null","-w","%{http_code}","--max-time","2",&format!("http://127.0.0.1:{}/", lab_port)]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|_| "000".to_string());
            let sessions = Command::new("bash").arg("-c").arg(format!("find '{}/sessions' -name 'session.v4.jsonl.zstd' 2>/dev/null | wc -l", lab_home)).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
            println!("unit: {}", unit_status);
            println!("home: {} ({})", lab_home, size);
            println!("port: {} -> HTTP {}", lab_port, http);
            println!("sessions: {}", sessions);
        }
        "url" => {
            println!("http://127.0.0.1:{}/", lab_port);
        }
        _ => {
            eprintln!("usage: dsh-lab.sh setup [--count N] | start | stop | status | url");
            std::process::exit(1);
        }
    }
}

fn build_samples(prod: &str, lab: &str, count: usize) {
    let py = r#"
import glob, json, os, shutil, sys, datetime

prod, lab, count = sys.argv[1], sys.argv[2], int(sys.argv[3])
files = glob.glob(os.path.join(prod, 'sessions', '*', '*', 'session.v4.jsonl.zstd'))
if not files:
    sys.exit('no production sessions to sample')
files.sort(key=os.path.getsize, reverse=True)

sizes = sorted(os.path.getsize(f) for f in files)
median_size = sizes[len(sizes) // 2]
chosen = files[: max(1, count - 1)]
median = min(files, key=lambda f: abs(os.path.getsize(f) - median_size))
if median not in chosen:
    chosen.append(median)

dst_sessions = os.path.join(lab, 'sessions')
os.makedirs(dst_sessions, exist_ok=True)
projects = {}
copied = 0
for src in chosen:
    session_dir = os.path.dirname(src)
    project = os.path.basename(os.path.dirname(session_dir))
    session_id = os.path.basename(session_dir)
    target = os.path.join(dst_sessions, project, session_id)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    if not os.path.isdir(target):
        shutil.copytree(session_dir, target)
        copied += 1
    projects.setdefault(project, []).append(session_id)

now = datetime.datetime.now(datetime.timezone.utc).astimezone().isoformat(timespec='seconds')
workspaces = {}
for project, ids in projects.items():
    wid = f"lab-{abs(hash(project)) % (10**12):012d}"
    workspaces[wid] = {
        'path': os.path.join(os.path.expanduser('~'), 'lab', project),
        'title': f"lab · {project[:40]}",
        'sessionIds': sorted(ids),
        'createdAt': now,
        'updatedAt': now,
    }

storages = os.path.join(lab, 'storages')
os.makedirs(storages, exist_ok=True)
unit = {'name': 'workspace', 'version': 2}
doc = {
    'unit': unit,
    'global': {
        'initialized': True,
        'defaultWorkspaceId': next(iter(workspaces)),
        'workspaceIds': sorted(workspaces),
        'archivedSessionIds': [],
        'pinnedSessionIds': [],
    },
    'tables': {'workspaces': workspaces},
}
with open(os.path.join(storages, 'workspace.json'), 'w') as fh:
    json.dump(doc, fh, ensure_ascii=False, indent=2)

print(f"copied {copied} session dir(s) across {len(workspaces)} workspace(s)")
"#;
    use std::io::Write;
    let mut child = Command::new("python3").arg("-").arg(prod).arg(lab).arg(count.to_string()).stdin(std::process::Stdio::piped()).spawn().unwrap();
    if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(py.as_bytes()); }
    let _ = child.wait();
}