#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// 残ったroot作業を一括実行（既定は乾燥実行、--applyで実行）
// 前提: ${USER}が対話的にsudo（パスワード入力）できること

use std::env;
use std::fs::File;
use std::io::Write;
use std::process::{Command, Stdio};

fn main() {
    let apply = env::args().nth(1).as_deref() == Some("--apply");
    let home = env::var("HOME").unwrap_or_default();
    let user = env::var("USER").unwrap_or_default();
    let root = format!("{home}/document/deepseek-harness/default-workspace/passkey-gateway");
    let jr = format!("{home}/ドキュメント/作業用/jarvis/jarvis");
    let is_root = is_root();

    println!(
        "== pending root actions ({}) ==",
        if apply { "APPLY" } else { "DRY-RUN" }
    );

    println!("-- 1. Warp署名鍵の更新");
    if apply {
        let key = Command::new("curl")
            .args(["-fsSL", "https://releases.warp.dev/linux/keys/warp.asc"])
            .output()
            .map(|output| output.stdout)
            .unwrap_or_default();
        let armored = pipe("gpg", &["--dearmor"], &key);
        let path = "/etc/apt/trusted.gpg.d/warpdotdev.gpg";
        if is_root {
            println!("+ tee {path}");
            feed("tee", &[path], &armored);
        } else {
            println!("+ sudo tee {path}");
            feed("sudo", &["tee", path], &armored);
        }
    } else {
        println!("  DRY: curl ... | sudo tee /etc/apt/trusted.gpg.d/warpdotdev.gpg");
    }

    println!("-- 1b. pocketid-sudo の issuer を公開ホストへ同期（Tailscale 退役に追随）");
    // passkey sudo は /etc/pocketid-sudo.conf の issuer で discovery を引く。
    // 退役した ts.net を指したままだと、sudo は root 判定の直後に即失敗し
    // 承認 URL が出ない（2026-12-02 実測: 旧ホスト名は 0.5 秒で名前解決失敗）。
    if apply {
        let id_host = first_id_host(&format!("{root}/site.env"));
        let conf_exists = Command::new("sudo")
            .args(["test", "-f", "/etc/pocketid-sudo.conf"])
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if conf_exists && !id_host.is_empty() {
            let backup = format!("/etc/pocketid-sudo.conf.bak-{}", date_stamp());
            let _ = Command::new("sudo")
                .args(["cp", "-a", "/etc/pocketid-sudo.conf", &backup])
                .status();
            let expression = format!("s#^issuer *=.*#issuer = https://{id_host}#");
            let _ = Command::new("sudo")
                .args(["sed", "-i", &expression, "/etc/pocketid-sudo.conf"])
                .status();
            println!("  issuer -> https://{id_host}");
        } else {
            println!("  SKIP: conf 不在、または site.env に ID_HOST が無い");
        }
    } else {
        println!("  DRY: sudo cp -a /etc/pocketid-sudo.conf ...bak ; sudo sed -i 's#^issuer *=.*#issuer = https://<ID_HOST>#' /etc/pocketid-sudo.conf");
    }

    println!("-- 1c. pocketid-sudo 本体をリポジトリ版に同期（失敗理由を syslog に残す版）");
    sudo_run(
        apply,
        is_root,
        "install",
        &[
            "-o",
            "root",
            "-g",
            "root",
            "-m",
            "0700",
            &format!("{root}/scripts/pocketid-sudo"),
            "/usr/local/sbin/pocketid-sudo",
        ],
    );

    println!("-- 2. apt update / autoremove");
    sudo_run(apply, is_root, "apt-get", &["update"]);
    sudo_run(apply, is_root, "apt-get", &["-y", "autoremove", "--purge"]);

    println!("-- 3. journal整理");
    sudo_run(apply, is_root, "journalctl", &["--vacuum-size=1G"]);

    println!("-- 3b. 起動時更新の失敗状態をクリア（原因の apt repo 障害は解消済み。再発時は再び failed になる）");
    sudo_run(
        apply,
        is_root,
        "systemctl",
        &["reset-failed", "system-all-update-boot.service"],
    );

    println!("-- 4. SMART確認（HDD/NVMe）");
    if apply {
        let stamp = date_stamp();
        let sda = format!("{root}/docs/smart-sda-{stamp}.txt");
        let nvme = format!("{root}/docs/smart-nvme-{stamp}.txt");
        smart_to_file(is_root, "/dev/sda", &sda);
        smart_to_file(is_root, "/dev/nvme0", &nvme);
        if is_root {
            let _ = Command::new("chown")
                .args([format!("{user}:{user}"), sda.clone(), nvme.clone()])
                .stderr(Stdio::null())
                .status();
        }
        println!("  saved to {sda} / {nvme}");
    } else {
        println!("  DRY: sudo smartctl -a /dev/sda && sudo smartctl -a /dev/nvme0");
    }

    println!("-- 5. jarvisデプロイ（web.fetch承認必須化込み）");
    let deploy = format!("{jr}/infra/scripts/deploy-mcp-gw-safe.sh");
    let mut deploy_args = vec![deploy.as_str(), "--allow-web-fetch"];
    if apply {
        deploy_args.push("--apply");
    }
    run(apply, "bash", &deploy_args);

    println!("-- 6. Home Assistant 認証強化");
    if apply {
        let stamp = date_stamp();
        let conf = format!("{home}/homeassistant/configuration.yaml");
        let backup = format!("{conf}.bak-{stamp}");
        sudo_run(apply, is_root, "cp", &["-a", &conf, &backup]);
        let patch = format!("{root}/docs/agents-skills-review-proposals/ha-ipban.patch");
        println!("+ {}patch -p1 -d {home}", if is_root { "" } else { "sudo " });
        let mut command = if is_root {
            Command::new("patch")
        } else {
            let mut command = Command::new("sudo");
            command.arg("patch");
            command
        };
        command.args(["-p1", "-d", &home]);
        match File::open(&patch) {
            Ok(file) => {
                let _ = command.stdin(file).status();
            }
            Err(error) => eprintln!("run-pending-root-actions: {error}"),
        }
        let mut docker = if is_root {
            Command::new("docker")
        } else {
            let mut command = Command::new("sudo");
            command.arg("docker");
            command
        };
        let output = docker.args(["ps", "--format", "{{.Names}}"]).output();
        let text = output
            .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
            .unwrap_or_default();
        let name = text
            .lines()
            .find(|line| {
                let lower = line.to_lowercase();
                lower.contains("home") || lower.contains("hass")
            })
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            println!("  WARN: HAコンテナ未検出");
        } else {
            sudo_run(apply, is_root, "docker", &["restart", &name]);
        }
    } else {
        println!("  DRY: backup configuration.yaml -> patch ha-ipban.patch -> docker restart <HA>");
    }

    println!("-- 7. 確認");
    if apply {
        let health = Command::new(format!("{root}/scripts/health-report.sh")).output();
        if let Ok(output) = health {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                if line.contains("WARN") || line.contains("SUMMARY") {
                    println!("{line}");
                }
            }
        }
        let _ = Command::new("bash")
            .arg(format!("{jr}/infra/scripts/check-deploy-drift.sh"))
            .status();
        let updated = Command::new("sudo")
            .args(["apt-get", "-qq", "update"])
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if updated {
            println!("  apt update: OK");
        }
    } else {
        println!("  DRY: health-report / check-deploy-drift / apt update");
    }
    println!("== DONE ==");
}

fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim() == "0")
        .unwrap_or(false)
}

fn describe(program: &str, args: &[&str]) -> String {
    let mut text = program.to_string();
    for arg in args {
        text.push(' ');
        text.push_str(arg);
    }
    text
}

fn run(apply: bool, program: &str, args: &[&str]) {
    if !apply {
        println!("  DRY: {}", describe(program, args));
        return;
    }
    println!("+ {}", describe(program, args));
    let _ = Command::new(program).args(args).status();
}

fn sudo_run(apply: bool, is_root: bool, program: &str, args: &[&str]) {
    if !apply {
        println!(
            "  DRY: {}{}",
            if is_root { "" } else { "sudo " },
            describe(program, args)
        );
        return;
    }
    println!(
        "+ {}{}",
        if is_root { "" } else { "sudo " },
        describe(program, args)
    );
    let mut command = if is_root {
        Command::new(program)
    } else {
        let mut command = Command::new("sudo");
        command.arg(program);
        command
    };
    let _ = command.args(args).status();
}

fn pipe(program: &str, args: &[&str], input: &[u8]) -> Vec<u8> {
    let mut child = match Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return Vec::new(),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    match child.wait_with_output() {
        Ok(output) => output.stdout,
        Err(_) => Vec::new(),
    }
}

fn feed(program: &str, args: &[&str], input: &[u8]) {
    let mut child = match Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return,
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let _ = child.wait();
}

fn smart_to_file(is_root: bool, device: &str, path: &str) {
    println!(
        "+ {}{}",
        if is_root { "" } else { "sudo " },
        describe("/usr/sbin/smartctl", &["-a", device])
    );
    let mut command = if is_root {
        Command::new("/usr/sbin/smartctl")
    } else {
        let mut command = Command::new("sudo");
        command.arg("/usr/sbin/smartctl");
        command
    };
    command.arg("-a").arg(device);
    match File::create(path) {
        Ok(file) => {
            let _ = command.stdout(file).status();
        }
        Err(error) => eprintln!("run-pending-root-actions: {error}"),
    }
}

fn date_stamp() -> String {
    Command::new("date")
        .arg("+%Y%m%d-%H%M%S")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_else(|_| "00000000-000000".to_string())
}

fn first_id_host(path: &str) -> String {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("ID_HOST=").map(|value| value.to_string()))
        })
        .unwrap_or_default()
}
