//! RFC 3339 timestamps with an explicit local offset.
//!
//! `std` has no local-time support and `unsafe` is forbidden, so the OS
//! timezone database is consulted once through `date`. A UTC fallback keeps
//! the binary usable on systems without GNU coreutils.

use std::process::Command;

/// Returns an RFC 3339 timestamp with an explicit offset, e.g.
/// `2026-12-06T03:08:00+09:00`. Falls back to UTC when `date` is unavailable.
pub fn now_rfc3339() -> String {
    if let Ok(output) = Command::new("date").arg("+%Y-%m-%dT%H:%M:%S%:z").output() {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
    }
    utc_fallback()
}

fn utc_fallback() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, mo, d, h, mi, s) = civil_from_unix(secs);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}+00:00")
}

/// Howard Hinnant's days-to-civil algorithm.
fn civil_from_unix(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d, rem / 3_600, (rem % 3_600) / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_fallback_is_rfc3339() {
        let value = utc_fallback();
        assert!(value.ends_with("+00:00"), "{value}");
        assert_eq!(value.len(), 25, "{value}");
    }

    #[test]
    fn epoch_is_1970() {
        let (y, m, d, ..) = civil_from_unix(0);
        assert_eq!((y, m, d), (1970, 1, 1));
    }

    #[test]
    fn known_timestamp() {
        // 2025-12-06T18:00:00Z
        let (y, m, d, h, mi, s) = civil_from_unix(1_765_044_000);
        assert_eq!((y, m, d, h, mi, s), (2025, 12, 6, 18, 0, 0));
    }
}

/// ISO 週番号を `YYYY-Www` の形で返す。`date +%G-W%V` に一致する。
pub fn week_stamp() -> String {
    if let Ok(out) = std::process::Command::new("date").arg("+%G-W%V").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    "0000-W00".to_string()
}

#[cfg(test)]
mod week_tests {
    use super::*;

    #[test]
    fn week_stamp_has_the_expected_shape() {
        let stamp = week_stamp();
        assert_eq!(stamp.len(), 8, "expected YYYY-Www, got {stamp}");
        assert!(stamp.contains("-W"));
    }
}
