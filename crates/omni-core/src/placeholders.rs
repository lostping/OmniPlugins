//! Date placeholders in paths and patterns, e.g. `D:\logs\{yyyy}\{MM}\app_{yyyy-MM-dd}.log`.
//!
//! Inside `{…}` the legacy (.NET style) date tokens are supported, case-sensitive:
//!
//! | Token          | Meaning                         | Example   |
//! |----------------|---------------------------------|-----------|
//! | `yyyy` / `yy`  | year, 4 / 2 digits              | 2026 / 26 |
//! | `MM` / `M`     | month, 2 digits / no padding    | 03 / 3    |
//! | `MMM` / `MMMM` | month name (English)            | Mar / March |
//! | `dd` / `d`     | day of month                    | 07 / 7    |
//! | `ddd` / `dddd` | weekday name (English)          | Mon / Monday |
//! | `HH` / `H`     | hour 00-23                      | 09 / 9    |
//! | `hh` / `h`     | hour 01-12                      | 09 / 9    |
//! | `mm` / `m`     | minute                          | 05 / 5    |
//! | `ss` / `s`     | second                          | 08 / 8    |
//! | `KW`           | ISO 8601 calendar week, 2 digits| 07        |
//!
//! Tokens can be combined with `.`, `-` and `_` (`{yyyy-MM-dd}`, `{dd.MM.yy}`).
//! `[S]` is replaced by a space. Unknown placeholders are an error. `{…}` containing a comma is
//! a glob alternative (`*.{log,txt}`) and is kept as it is.

use std::error::Error;
use std::fmt::{self, Display, Write as _};

use jiff::Span;
use jiff::civil::DateTime;

/// Error while expanding placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceholderError(String);

impl Display for PlaceholderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for PlaceholderError {}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// Expands placeholders for `now` shifted by `offset_days` (may be negative).
pub fn expand_with_offset(
    template: &str,
    now: DateTime,
    offset_days: i64,
) -> Result<String, PlaceholderError> {
    let date = shift_days(now, offset_days)
        .ok_or_else(|| PlaceholderError(format!("day offset {offset_days} is out of range")))?;
    expand(template, date)
}

/// `at` moved by `days`; `None` if the result is out of range.
pub(crate) fn shift_days(at: DateTime, days: i64) -> Option<DateTime> {
    at.checked_add(Span::new().try_days(days).ok()?).ok()
}

/// Expands placeholders for the given date/time.
pub fn expand(template: &str, at: DateTime) -> Result<String, PlaceholderError> {
    let mut out = String::with_capacity(template.len() + 8);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| PlaceholderError(format!("unclosed '{{' in '{template}'")))?;
        let spec = &after[..close];
        if spec.contains(',') {
            // glob alternatives like {xml,json} are not date placeholders
            out.push('{');
            out.push_str(spec);
            out.push('}');
            rest = &after[close + 1..];
            continue;
        }
        expand_spec(spec, at, &mut out).map_err(|e| {
            PlaceholderError(format!("placeholder '{{{spec}}}' in '{template}': {e}"))
        })?;
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    Ok(out.replace("[S]", " "))
}

fn expand_spec(spec: &str, at: DateTime, out: &mut String) -> Result<(), String> {
    if spec.is_empty() {
        return Err("empty placeholder".to_owned());
    }
    if spec == "KW" {
        let _ = write!(out, "{:02}", at.iso_week_date().week());
        return Ok(());
    }
    let chars: Vec<char> = spec.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, '.' | '-' | '_') {
            out.push(c);
            i += 1;
            continue;
        }
        let run = chars[i..].iter().take_while(|&&x| x == c).count();
        let token: String = chars[i..i + run].iter().collect();
        write_token(&token, at, out)?;
        i += run;
    }
    Ok(())
}

fn write_token(token: &str, at: DateTime, out: &mut String) -> Result<(), String> {
    let hour12 = match at.hour() % 12 {
        0 => 12,
        h => h,
    };
    let month = MONTHS[usize::from(at.month().unsigned_abs()) - 1];
    let weekday = WEEKDAYS[usize::from(at.weekday().to_monday_zero_offset().unsigned_abs())];
    let _ = match token {
        "yyyy" => write!(out, "{:04}", at.year()),
        "yy" => write!(out, "{:02}", at.year().rem_euclid(100)),
        "MMMM" => write!(out, "{month}"),
        "MMM" => write!(out, "{}", &month[..3]),
        "MM" => write!(out, "{:02}", at.month()),
        "M" => write!(out, "{}", at.month()),
        "dddd" => write!(out, "{weekday}"),
        "ddd" => write!(out, "{}", &weekday[..3]),
        "dd" => write!(out, "{:02}", at.day()),
        "d" => write!(out, "{}", at.day()),
        "HH" => write!(out, "{:02}", at.hour()),
        "H" => write!(out, "{}", at.hour()),
        "hh" => write!(out, "{hour12:02}"),
        "h" => write!(out, "{hour12}"),
        "mm" => write!(out, "{:02}", at.minute()),
        "m" => write!(out, "{}", at.minute()),
        "ss" => write!(out, "{:02}", at.second()),
        "s" => write!(out, "{}", at.second()),
        _ => {
            return Err(format!(
                "unknown token '{token}' (use yyyy, yy, MMMM, MMM, MM, M, dddd, ddd, dd, d, \
                 HH, H, hh, h, mm, m, ss, s or KW)"
            ));
        }
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(y: i16, mo: i8, d: i8, h: i8, mi: i8, s: i8) -> DateTime {
        jiff::civil::date(y, mo, d).at(h, mi, s, 0)
    }

    #[test]
    fn plain_text_untouched() {
        assert_eq!(
            expand(r"C:\logs\app.log", dt(2026, 1, 1, 0, 0, 0)).unwrap(),
            r"C:\logs\app.log"
        );
    }

    #[test]
    fn basic_tokens() {
        let at = dt(2026, 3, 7, 9, 5, 8);
        assert_eq!(
            expand(r"D:\logs\{yyyy}\{MM}\app_{yyyy-MM-dd}.log", at).unwrap(),
            r"D:\logs\2026\03\app_2026-03-07.log"
        );
        assert_eq!(expand("{dd.MM.yy}", at).unwrap(), "07.03.26");
        assert_eq!(expand("{d}-{M}-{H}-{m}-{s}", at).unwrap(), "7-3-9-5-8");
        assert_eq!(expand("{HH}{mm}{ss}", at).unwrap(), "090508");
        assert_eq!(expand("{yyyy_MM_dd}", at).unwrap(), "2026_03_07");
    }

    #[test]
    fn names_are_english() {
        let at = dt(2026, 3, 7, 0, 0, 0); // Saturday
        assert_eq!(
            expand("{MMM}|{MMMM}|{ddd}|{dddd}", at).unwrap(),
            "Mar|March|Sat|Saturday"
        );
    }

    #[test]
    fn twelve_hour_clock() {
        assert_eq!(expand("{hh}", dt(2026, 1, 1, 0, 0, 0)).unwrap(), "12");
        assert_eq!(expand("{h}", dt(2026, 1, 1, 13, 0, 0)).unwrap(), "1");
        assert_eq!(expand("{hh}", dt(2026, 1, 1, 12, 0, 0)).unwrap(), "12");
    }

    #[test]
    fn iso_week() {
        assert_eq!(expand("KW{KW}", dt(2026, 2, 12, 0, 0, 0)).unwrap(), "KW07");
        // 2026-01-01 is a Thursday → ISO week 1
        assert_eq!(expand("{KW}", dt(2026, 1, 1, 0, 0, 0)).unwrap(), "01");
        // 2027-01-01 is a Friday → still ISO week 53 of 2026
        assert_eq!(expand("{KW}", dt(2027, 1, 1, 0, 0, 0)).unwrap(), "53");
        // 2024-12-30 (Monday) belongs to ISO week 1 of 2025
        assert_eq!(expand("{KW}", dt(2024, 12, 30, 0, 0, 0)).unwrap(), "01");
    }

    #[test]
    fn space_marker() {
        assert_eq!(
            expand("my[S]file[S]{yyyy}.txt", dt(2026, 1, 1, 0, 0, 0)).unwrap(),
            "my file 2026.txt"
        );
    }

    #[test]
    fn offset_days() {
        let at = dt(2026, 3, 1, 12, 0, 0);
        assert_eq!(
            expand_with_offset("{yyyy-MM-dd}", at, -1).unwrap(),
            "2026-02-28"
        );
        assert_eq!(
            expand_with_offset("{yyyy-MM-dd}", at, 31).unwrap(),
            "2026-04-01"
        );
        assert_eq!(
            expand_with_offset("{yyyy-MM-dd}", at, 0).unwrap(),
            "2026-03-01"
        );
        assert!(expand_with_offset("{yyyy}", at, i64::MAX).is_err());
    }

    #[test]
    fn errors() {
        let at = dt(2026, 1, 1, 0, 0, 0);
        for bad in [
            "{}",
            "{yyy}",
            "{YYYY}",
            "{kw}",
            "{MMMMM}",
            "{foo}",
            "{yyyy",
            "{yyyy MM}",
            "{yyyy/MM}",
        ] {
            assert!(expand(bad, at).is_err(), "should reject {bad:?}");
        }
        let msg = expand("x{YYYY}", at).unwrap_err().to_string();
        assert!(
            msg.contains("'{YYYY}'") && msg.contains("unknown token 'YYYY'"),
            "{msg}"
        );
    }

    #[test]
    fn closing_brace_alone_is_literal() {
        assert_eq!(expand("a}b", dt(2026, 1, 1, 0, 0, 0)).unwrap(), "a}b");
    }

    #[test]
    fn glob_alternatives_are_kept() {
        let at = dt(2026, 3, 7, 0, 0, 0);
        assert_eq!(expand("*.{xml,json}", at).unwrap(), "*.{xml,json}");
        assert_eq!(
            expand("{yyyy}_*.{log,txt}", at).unwrap(),
            "2026_*.{log,txt}"
        );
    }
}
