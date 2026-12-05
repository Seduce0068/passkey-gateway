//! Subprocess helper with a timeout and no pipe deadlocks.
//!
//! `Command::output()` has no timeout and can deadlock when a child fills the
//! OS pipe buffer. This helper drains stdout/stderr on their own threads and
//! polls `try_wait`, killing the child on expiry.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct Output {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

pub fn run(program: &str, args: &[&str], timeout: Duration) -> Result<Output, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn {program}: {e}"))?;

    let mut out = child.stdout.take().ok_or("stdout pipe missing")?;
    let mut err = child.stderr.take().ok_or("stderr pipe missing")?;

    let out_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out.read_to_end(&mut buf);
        buf
    });
    let err_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err.read_to_end(&mut buf);
        buf
    });

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("wait {program}: {e}")),
        }
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();

    Ok(Output {
        code: status.and_then(|s| s.code()),
        stdout: String::from_utf8_lossy(&stdout).to_string(),
        stderr: String::from_utf8_lossy(&stderr).to_string(),
        timed_out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_stdout() {
        let out = run("printf", &["hello"], Duration::from_secs(5)).unwrap();
        assert_eq!(out.stdout, "hello");
        assert_eq!(out.code, Some(0));
        assert!(!out.timed_out);
    }

    #[test]
    fn times_out() {
        let out = run("sleep", &["5"], Duration::from_millis(200)).unwrap();
        assert!(out.timed_out);
    }

    #[test]
    fn missing_program_is_an_error() {
        assert!(run("this-program-does-not-exist-xyz", &[], Duration::from_secs(1)).is_err());
    }
}
