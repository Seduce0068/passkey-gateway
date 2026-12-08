#!/usr/bin/env rust-script
#![forbid(unsafe_code)]

// 顔認証カメラの簡易診断（非root）: IR/RGBフレーム取得 + 顔検出 + 明るさ

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

struct TempDir(PathBuf);

impl TempDir {
    fn create() -> std::io::Result<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = env::temp_dir().join(format!("howdy-diagnose-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(TempDir(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn main() {
    let tmp = match TempDir::create() {
        Ok(tmp) => tmp,
        Err(error) => {
            eprintln!("howdy-diagnose: {error}");
            return;
        }
    };
    println!("== howdy camera diagnose ==");
    for dev in ["/dev/video0", "/dev/video2"] {
        if !Path::new(dev).exists() {
            continue;
        }
        let format = list_format(dev);
        println!("-- {dev} ({format})");
        let frame = tmp.0.join(format!("{}.png", basename(dev)));
        let captured = Command::new("timeout")
            .arg("20")
            .arg("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "v4l2",
                "-i",
                dev,
                "-frames:v",
                "1",
            ])
            .arg(&frame)
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if captured {
            match analyze(&frame) {
                Ok((mean, max, faces)) => {
                    println!("   平均輝度={mean:.1} 最大={max} 顔候補={faces}");
                }
                Err(error) => println!("   解析失敗: {error}"),
            }
        } else {
            println!("   フレーム取得失敗");
        }
    }
    println!("== 目安 ==");
    println!("  顔候補0 → カメラが顔を向いていない/照明不足。howdy testで位置調整。");
    println!("  平均輝度が著しく低い → 室内を明るくするかdark_threshold調整。");
}

fn basename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn list_format(dev: &str) -> String {
    let output = Command::new("v4l2-ctl")
        .args(["-d", dev, "--list-formats"])
        .stderr(Stdio::null())
        .output();
    let text = match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).to_string(),
        Err(_) => String::new(),
    };
    first_format(&text)
}

// grep -m1 -oE "'[A-Z0-9]+'" | tr -d "'" 相当。
fn first_format(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\'' {
            let mut end = index + 1;
            while end < bytes.len()
                && (bytes[end].is_ascii_uppercase() || bytes[end].is_ascii_digit())
            {
                end += 1;
            }
            if end > index + 1 && end < bytes.len() && bytes[end] == b'\'' {
                return text[index + 1..end].to_string();
            }
        }
        index += 1;
    }
    String::new()
}

fn analyze(frame: &Path) -> Result<(f64, u8, usize), String> {
    let output = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(frame)
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .stderr(Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("gray conversion failed".to_string());
    }
    if output.stdout.is_empty() {
        return Err("empty frame".to_string());
    }
    let sum: u64 = output.stdout.iter().map(|value| u64::from(*value)).sum();
    let mean = sum as f64 / output.stdout.len() as f64;
    let max = output.stdout.iter().copied().max().unwrap_or(0);
    let faces = face_count(frame)?;
    Ok((mean, max, faces))
}

fn face_count(frame: &Path) -> Result<usize, String> {
    // dlib の顔検出器は Rust std では代替できないため、元スクリプトと同じ Python へ委譲する。
    const SCRIPT: &str = r#"
import sys
try:
    from PIL import Image
    import numpy as np, dlib
    arr=np.array(Image.open(sys.argv[1]).convert('L'))
    print(len(dlib.get_frontal_face_detector()(arr, 1)))
except Exception as e:
    print("ERR", e)
"#;
    let output = Command::new("python3")
        .arg("-c")
        .arg(SCRIPT)
        .arg(frame)
        .stderr(Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if let Ok(count) = text.parse::<usize>() {
        Ok(count)
    } else if text.is_empty() {
        Err("face detection failed".to_string())
    } else {
        Err(text)
    }
}
