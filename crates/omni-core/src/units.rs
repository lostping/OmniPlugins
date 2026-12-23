//! Parsing and formatting of sizes and durations.
//!
//! Sizes (case-insensitive suffix, decimals allowed, e.g. `1.5GiB`):
//! - `B` or no suffix: bytes
//! - SI (factor 1000): `KB`, `MB`, `GB`, `TB`, `PB`
//! - IEC (factor 1024): `KiB`, `MiB`, `GiB`, `TiB`, `PiB`
//!
//! Single-letter suffixes (`10G`) are rejected because they are ambiguous.
//!
//! Durations: `ms`, `s`, `m`/`min`, `h`, `d`, `w`, combinable (`1h30m`), decimals allowed
//! (`1.5h`). A plain number uses the default unit given by the caller.

use std::error::Error;
use std::fmt::{self, Display};
use std::time::Duration;

/// Error while parsing a size or duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitError(String);

impl Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for UnitError {}

/// Local time as `YYYY-MM-DD HH:MM:SS` for seconds since 1970; `?` if out of range.
pub fn format_local_time(secs: i64) -> String {
    jiff::Timestamp::from_second(secs).map_or_else(
        |_| "?".to_owned(),
        |t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%F %T")
                .to_string()
        },
    )
}

/// Splits `12.5GiB` into (`12.5`, `GiB`).
fn split_number(s: &str) -> (&str, &str) {
    let end = s
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
        .map_or(s.len(), |(i, _)| i);
    (&s[..end], s[end..].trim_start())
}

fn parse_number(num: &str, input: &str) -> Result<f64, UnitError> {
    let n: f64 = num
        .parse()
        .map_err(|_| UnitError(format!("invalid number in '{input}'")))?;
    if !n.is_finite() {
        return Err(UnitError(format!("invalid number in '{input}'")));
    }
    Ok(n)
}

/// Factor of a size suffix, or `None` if unknown.
fn size_factor(unit: &str) -> Option<f64> {
    let f = match unit.to_ascii_lowercase().as_str() {
        "" | "b" => 1.0,
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        "tb" => 1e12,
        "pb" => 1e15,
        "kib" => 1024.0,
        "mib" => 1024.0 * 1024.0,
        "gib" => 1024.0 * 1024.0 * 1024.0,
        "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "pib" => 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some(f)
}

/// Parses a size into bytes (may be fractional or negative, e.g. for threshold ranges).
pub fn parse_size(s: &str) -> Result<f64, UnitError> {
    let input = s.trim();
    let (num, unit) = split_number(input);
    if num.is_empty() {
        return Err(UnitError(format!(
            "invalid size '{input}': expected e.g. 500MB or 2GiB"
        )));
    }
    let n = parse_number(num, input)?;
    let factor = size_factor(unit).ok_or_else(|| {
        let hint = match unit.to_ascii_lowercase().as_str() {
            "k" | "m" | "g" | "t" | "p" => {
                let u = unit.to_ascii_uppercase();
                format!(" (ambiguous: use {u}B for 1000-based or {u}iB for 1024-based)")
            }
            _ => " (use B, KB, MB, GB, TB, PB, KiB, MiB, GiB, TiB or PiB)".to_owned(),
        };
        UnitError(format!("invalid size unit '{unit}' in '{input}'{hint}"))
    })?;
    Ok(n * factor)
}

/// Formats bytes for humans with IEC units, e.g. `1.50 GiB`.
pub fn format_size(bytes: f64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut value = bytes;
    let mut unit = 0;
    while value.abs() >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value:.0} B")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

/// Seconds per duration suffix, or `None` if unknown.
fn duration_factor(unit: &str) -> Option<f64> {
    let f = match unit.to_ascii_lowercase().as_str() {
        "ms" => 0.001,
        "s" | "sec" => 1.0,
        "m" | "min" => 60.0,
        "h" => 3600.0,
        "d" => 86_400.0,
        "w" => 604_800.0,
        _ => return None,
    };
    Some(f)
}

/// Parses a duration in seconds (fractional allowed, never negative).
///
/// `default_unit` is used for a plain number (e.g. `"m"` for minutes).
pub fn parse_duration_secs(s: &str, default_unit: &str) -> Result<f64, UnitError> {
    let input = s.trim();
    if input.is_empty() {
        return Err(UnitError("empty duration".to_owned()));
    }
    let mut rest = input;
    let mut total = 0.0;
    while !rest.is_empty() {
        let (num, tail) = split_number(rest);
        if num.is_empty() || num.starts_with(['-', '+']) {
            return Err(UnitError(format!(
                "invalid duration '{input}': expected e.g. 90s, 15m, 1h30m"
            )));
        }
        let n = parse_number(num, input)?;
        let unit_len = tail
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(tail.len());
        let (unit, next) = tail.split_at(unit_len);
        let unit = if unit.is_empty() {
            if rest.len() != input.len() || !next.trim().is_empty() {
                return Err(UnitError(format!(
                    "invalid duration '{input}': missing unit"
                )));
            }
            default_unit
        } else {
            unit
        };
        let factor = duration_factor(unit).ok_or_else(|| {
            UnitError(format!(
                "invalid duration unit '{unit}' in '{input}' (use ms, s, m, h, d, w)"
            ))
        })?;
        total += n * factor;
        rest = next.trim_start();
    }
    Ok(total)
}

/// Parses a duration (see [`parse_duration_secs`]).
pub fn parse_duration(s: &str, default_unit: &str) -> Result<Duration, UnitError> {
    let secs = parse_duration_secs(s, default_unit)?;
    Duration::try_from_secs_f64(secs).map_err(|_| UnitError(format!("duration '{s}' is too large")))
}

/// Formats a duration for humans, e.g. `1d 2h 3m 4s` (whole seconds, `0s` for zero).
pub fn format_duration(d: Duration) -> String {
    let mut secs = d.as_secs();
    if secs == 0 {
        return if d.is_zero() {
            "0s".to_owned()
        } else {
            format!("{}ms", d.as_millis())
        };
    }
    let mut parts = Vec::new();
    for (unit, size) in [("d", 86_400), ("h", 3600), ("m", 60), ("s", 1)] {
        if secs >= size {
            parts.push(format!("{}{unit}", secs / size));
            secs %= size;
        }
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::float_cmp,
        reason = "the values come from exact literals, so exact comparison is intended"
    )]
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(parse_size("0").unwrap(), 0.0);
        assert_eq!(parse_size("512").unwrap(), 512.0);
        assert_eq!(parse_size("512B").unwrap(), 512.0);
        assert_eq!(parse_size("10KB").unwrap(), 10_000.0);
        assert_eq!(parse_size("10 kb").unwrap(), 10_000.0);
        assert_eq!(parse_size("10KiB").unwrap(), 10_240.0);
        assert_eq!(
            parse_size("1.5GiB").unwrap(),
            1.5 * 1024.0 * 1024.0 * 1024.0
        );
        assert_eq!(parse_size("0.3TB").unwrap(), 0.3e12);
        assert_eq!(parse_size("2PB").unwrap(), 2e15);
        assert_eq!(parse_size("1PiB").unwrap(), 1_125_899_906_842_624.0);
        assert_eq!(parse_size("-5MB").unwrap(), -5e6);
        assert_eq!(parse_size(" 3 MiB ").unwrap(), 3.0 * 1024.0 * 1024.0);
    }

    #[test]
    fn invalid_sizes() {
        for bad in [
            "", "GB", "1.2.3GB", "5XB", "5 G B", "abc", "5pt", "inf", "NaN",
        ] {
            assert!(parse_size(bad).is_err(), "should reject {bad:?}");
        }
        let msg = parse_size("10G").unwrap_err().to_string();
        assert!(msg.contains("GB") && msg.contains("GiB"), "{msg}");
    }

    #[test]
    fn size_formatting() {
        assert_eq!(format_size(0.0), "0 B");
        assert_eq!(format_size(1023.0), "1023 B");
        assert_eq!(format_size(1024.0), "1.00 KiB");
        assert_eq!(format_size(1.5 * 1024.0 * 1024.0 * 1024.0), "1.50 GiB");
        assert_eq!(format_size(-2048.0), "-2.00 KiB");
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration_secs("90s", "s").unwrap(), 90.0);
        assert_eq!(parse_duration_secs("15", "m").unwrap(), 900.0);
        assert_eq!(parse_duration_secs("15m", "s").unwrap(), 900.0);
        assert_eq!(parse_duration_secs("15min", "s").unwrap(), 900.0);
        assert_eq!(parse_duration_secs("1h30m", "s").unwrap(), 5400.0);
        assert_eq!(parse_duration_secs("1h 30m 15s", "s").unwrap(), 5415.0);
        assert_eq!(parse_duration_secs("1.5h", "s").unwrap(), 5400.0);
        assert_eq!(parse_duration_secs("3d", "s").unwrap(), 259_200.0);
        assert_eq!(parse_duration_secs("2W", "s").unwrap(), 1_209_600.0);
        assert_eq!(parse_duration_secs("250ms", "s").unwrap(), 0.25);
        assert_eq!(parse_duration("30", "s").unwrap(), Duration::from_secs(30));
    }

    #[test]
    fn invalid_durations() {
        for bad in [
            "", "m", "-5m", "+5m", "5x", "1h30", "5 m x", "1..5h", "5m-3s", "1e3s",
        ] {
            assert!(
                parse_duration_secs(bad, "s").is_err(),
                "should reject {bad:?}"
            );
        }
        assert!(parse_duration_secs("5", "parsec").is_err());
    }

    #[test]
    fn duration_formatting() {
        assert_eq!(format_duration(Duration::ZERO), "0s");
        assert_eq!(format_duration(Duration::from_millis(250)), "250ms");
        assert_eq!(format_duration(Duration::from_secs(59)), "59s");
        assert_eq!(format_duration(Duration::from_hours(1)), "1h");
        assert_eq!(format_duration(Duration::from_secs(93_784)), "1d 2h 3m 4s");
    }

    #[test]
    fn sizes_in_ranges() {
        let r = crate::Range::parse_with("1GB:2GiB", |v| parse_size(v).map_err(|e| e.to_string()))
            .unwrap();
        assert_eq!(r.start, 1e9);
        assert_eq!(r.end, 2.0 * 1024.0 * 1024.0 * 1024.0);
    }
}
