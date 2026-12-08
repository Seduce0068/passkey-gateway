#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

use std::env;
use std::process::Command;

fn main() {
    let home = env::var("HOME").unwrap_or_default();
    let sdk = env::var("ANDROID_SDK_ROOT").unwrap_or_else(|_| format!("{}/.local/share/android-sdk", home));
    let mut avd = "orb_api36".to_string();
    let serial = "emulator-5554".to_string();
    let unit = "dsh-android-emulator".to_string();
    let gui_url = "https://app.serpent.pp.ua/".to_string();
    let pkg = "com.android.chrome".to_string();

    let args: Vec<String> = env::args().skip(1).collect();
    let mut i = 0;
    let mut status_only = false;
    let mut stop_only = false;
    while i < args.len() {
        match args[i].as_str() {
            "--avd" => {
                if i + 1 >= args.len() { eprintln!("--avd needs a name"); std::process::exit(2); }
                avd = args[i+1].clone();
                i += 2;
            }
            "--status" => { status_only = true; i += 1; }
            "--stop" => { stop_only = true; i += 1; }
            other => { eprintln!("unknown argument: {}", other); std::process::exit(2); }
        }
    }

    if stop_only {
        let st = Command::new("systemctl").args(["--user", "stop", &format!("{}.service", unit)]).status();
        let rc = st.map(|s| s.code().unwrap_or(0)).unwrap_or(1);
        if rc == 0 {
            println!("stopped {}", unit);
        }
        std::process::exit(rc);
    }

    if status_only {
        let active = Command::new("systemctl").args(["--user", "is-active", &format!("{}.service", unit)]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        println!("unit: {}", active);
        println!("avds:");
        if let Ok(o) = Command::new(format!("{}/emulator/emulator", sdk)).arg("-list-avds").output() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                println!("  {}", line);
            }
        }
        println!("devices:");
        if let Ok(o) = Command::new("adb").arg("devices").output() {
            for line in String::from_utf8_lossy(&o.stdout).lines().skip(1) {
                println!("  {}", line);
            }
        }
        std::process::exit(0);
    }

    let emulator_bin = format!("{}/emulator/emulator", sdk);
    if !std::path::Path::new(&emulator_bin).exists() {
        eprintln!("emulator missing under {}", sdk);
        std::process::exit(1);
    }
    // /dev/kvm readable?
    if std::fs::File::open("/dev/kvm").is_err() {
        eprintln!("warning: /dev/kvm unreadable; the emulator will be slow");
    }

    // check if serial device present
    let device_present = adb_devices_contains(&serial);
    if !device_present {
        println!("starting AVD {} as {}.service", avd, unit);
        let _ = Command::new("systemctl").args(["--user", "reset-failed", &format!("{}.service", unit)]).status();
        let display = env::var("DISPLAY").unwrap_or_else(|_| ":1".to_string());
        let _ = Command::new("systemd-run")
            .args([
                "--user", &format!("--unit={}", unit), "--collect",
                &format!("--setenv=ANDROID_SDK_ROOT={}", sdk),
                &format!("--setenv=HOME={}", home),
                &format!("--setenv=DISPLAY={}", display),
                &emulator_bin,
                "-avd", &avd, "-gpu", "guest", "-no-audio", "-no-snapshot-load",
            ])
            .stdout(std::process::Stdio::null())
            .status();
    }

    print!("waiting for boot");
    let mut booted = false;
    for _ in 0..90 {
        let prop = adb_getprop(&serial, "sys.boot_completed");
        if prop == "1" {
            println!(" ok");
            booted = true;
            break;
        }
        print!(".");
        use std::io::Write;
        let _ = std::io::stdout().flush();
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    let prop = adb_getprop(&serial, "sys.boot_completed");
    if prop != "1" {
        eprintln!("\nboot did not complete; see journalctl --user -u {}", unit);
        std::process::exit(1);
    }
    if !booted {
        // already handled
    }

    let _ = Command::new("adb").args(["-s", &serial, "shell", "svc", "power", "stayon", "true"]).status();
    let _ = Command::new("adb").args(["-s", &serial, "shell", "input", "keyevent", "KEYCODE_WAKEUP"]).status();

    println!("opening {}", gui_url);
    let _ = Command::new("adb").args(["-s", &serial, "shell", &format!("am start -a android.intent.action.VIEW -d '{}' -p {}", gui_url, pkg)]).status();

    println!("ready: {} (AVD {}, unit {})", serial, avd, unit);
    println!("first visit needs a login; the AVD keeps that session afterwards");
}

fn adb_devices_contains(serial: &str) -> bool {
    if let Ok(o) = Command::new("adb").arg("devices").output() {
        let s = String::from_utf8_lossy(&o.stdout);
        for line in s.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[0] == serial && parts[1] == "device" {
                return true;
            }
        }
    }
    false
}

fn adb_getprop(serial: &str, prop: &str) -> String {
    Command::new("adb")
        .args(["-s", serial, "shell", "getprop", prop])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).replace('\r', "").trim().to_string())
        .unwrap_or_default()
}