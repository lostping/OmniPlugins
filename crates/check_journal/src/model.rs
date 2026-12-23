//! Options, `journalctl` arguments and entry parsing (independent of `journalctl` for
//! testability).

// Only the tests use some of these items on other systems; the program itself is Linux-only.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::fmt;
use std::str::FromStr;

use serde_json::Value;

/// syslog priority names, index = priority number.
pub const PRIORITY_NAMES: [&str; 8] = [
    "emerg", "alert", "crit", "err", "warning", "notice", "info", "debug",
];

/// Journal fields requested from `journalctl` (`__REALTIME_TIMESTAMP` always comes along).
const OUTPUT_FIELDS: &str = "MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_COMM,_PID,_SYSTEMD_UNIT";

/// One priority: a name (also the long forms `error`, `critical`, `warn` …) or 0–7.
fn parse_level(s: &str) -> Result<u8, String> {
    let t = s.trim().to_ascii_lowercase();
    if let Ok(n) = t.parse::<u8>() {
        return if n <= 7 {
            Ok(n)
        } else {
            Err(format!("priority {n} is larger than 7"))
        };
    }
    Ok(match t.as_str() {
        "emerg" | "emergency" | "panic" => 0,
        "alert" => 1,
        "crit" | "critical" => 2,
        "err" | "error" => 3,
        "warning" | "warn" => 4,
        "notice" => 5,
        "info" | "information" => 6,
        "debug" => 7,
        _ => {
            return Err(format!(
                "unknown priority '{}' (emerg, alert, crit, err, warning, notice, info, debug or 0-7)",
                s.trim()
            ));
        }
    })
}

/// `--priority`: one level and everything more important, or a range `FROM..TO`
/// (both ends included), as with `journalctl --priority`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    UpTo(u8),
    Range(u8, u8),
}

impl FromStr for Priority {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.split_once("..") {
            Some((a, b)) => {
                let (a, b) = (parse_level(a)?, parse_level(b)?);
                Ok(Self::Range(a.min(b), a.max(b)))
            }
            None => Ok(Self::UpTo(parse_level(s)?)),
        }
    }
}

impl Priority {
    /// Value for `journalctl --priority=`.
    pub fn arg(self) -> String {
        match self {
            Self::UpTo(n) => n.to_string(),
            Self::Range(a, b) => format!("{a}..{b}"),
        }
    }
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = |n: u8| PRIORITY_NAMES[usize::from(n)];
        match *self {
            Self::UpTo(0) => f.write_str("emerg"),
            Self::UpTo(n) => write!(f, "{} or higher", name(n)),
            Self::Range(a, b) => write!(f, "{}..{}", name(a), name(b)),
        }
    }
}

/// `--field FIELD=VALUE`: a journal match passed to `journalctl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldMatch(String);

impl FromStr for FieldMatch {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((field, _)) = s.split_once('=') else {
            return Err(format!("'{s}' is not FIELD=VALUE"));
        };
        // journal field names: upper case letters, digits and '_', not starting with a digit
        let valid = !field.is_empty()
            && !field.starts_with(|c: char| c.is_ascii_digit())
            && field
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        if !valid {
            return Err(format!(
                "invalid journal field '{field}' (upper case letters, digits and _, e.g. _COMM)"
            ));
        }
        Ok(Self(s.to_owned()))
    }
}

impl fmt::Display for FieldMatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where to start reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// Time window start, seconds since 1970; read newest first.
    Since(u64),
    /// Entries after this cursor (incremental mode); read oldest first, because `journalctl`
    /// combines `--after-cursor` neither with `--since` nor usefully with `--reverse`.
    AfterCursor(String),
}

/// What to ask `journalctl` for.
#[derive(Debug)]
pub struct Query<'a> {
    pub units: &'a [String],
    pub identifiers: &'a [String],
    pub priority: Option<Priority>,
    pub fields: &'a [FieldMatch],
    pub start: Start,
}

/// Arguments for `journalctl`: JSON. Option values are attached with `=`, field matches start
/// with a letter or `_`, so no value can be taken for an option.
pub fn journalctl_args(q: &Query<'_>) -> Vec<String> {
    let mut args = vec![
        "--no-pager".to_owned(),
        "--output=json".to_owned(),
        format!("--output-fields={OUTPUT_FIELDS}"),
    ];
    match &q.start {
        Start::Since(epoch) => {
            args.push("--reverse".to_owned());
            args.push(format!("--since=@{epoch}"));
        }
        Start::AfterCursor(c) => args.push(format!("--after-cursor={c}")),
    }
    args.extend(q.units.iter().map(|u| format!("--unit={}", unit_arg(u))));
    args.extend(q.identifiers.iter().map(|i| format!("--identifier={i}")));
    if let Some(p) = q.priority {
        args.push(format!("--priority={}", p.arg()));
    }
    args.extend(q.fields.iter().map(ToString::to_string));
    args
}

/// `--unit` value for `journalctl`. It adds `.service` to plain names itself, but not to
/// patterns: `php*-fpm` would match no unit. A pattern without a unit type gets `.service`
/// unless it ends with `*` (which already matches every type).
fn unit_arg(unit: &str) -> String {
    const TYPES: [&str; 11] = [
        "service",
        "socket",
        "device",
        "mount",
        "automount",
        "swap",
        "target",
        "path",
        "timer",
        "slice",
        "scope",
    ];
    let glob = unit.contains(['*', '?', '[']);
    let typed = unit
        .rsplit_once('.')
        .is_some_and(|(_, t)| TYPES.contains(&t));
    if glob && !typed && !unit.ends_with('*') {
        format!("{unit}.service")
    } else {
        unit.to_owned()
    }
}

/// Matching entries: their number and the newest few of them (newest first).
#[derive(Debug, Default)]
pub struct Found {
    pub count: usize,
    pub newest: Vec<Entry>,
    /// Cursor of the newest entry read, matching or not (bookmark for the next run).
    pub last_cursor: Option<String>,
}

/// `journalctl` rejected the cursor of the state file (it does not parse).
pub fn is_bad_cursor(e: &anyhow::Error) -> bool {
    e.to_string().contains("seek to cursor")
}

/// One journal entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Microseconds since 1970.
    pub time_us: u64,
    pub priority: Option<u8>,
    /// `SYSLOG_IDENTIFIER`, else `_COMM`
    pub ident: String,
    pub pid: Option<String>,
    pub unit: Option<String>,
    pub message: String,
    /// `__CURSOR`: position in the journal (bookmark of the incremental mode)
    pub cursor: Option<String>,
}

/// Value of a field in `journalctl -o json` output: a string, a byte array (not valid UTF-8),
/// an array of values (field present several times) or `null` (too large).
fn field(v: &Value, key: &str) -> Option<String> {
    fn text(v: &Value) -> Option<String> {
        match v {
            Value::String(s) => Some(s.clone()),
            Value::Array(a) if a.first().is_some_and(Value::is_number) => {
                let bytes: Option<Vec<u8>> = a
                    .iter()
                    .map(|b| b.as_u64().and_then(|n| u8::try_from(n).ok()))
                    .collect();
                bytes.map(|b| String::from_utf8_lossy(&b).into_owned())
            }
            _ => None,
        }
    }
    match v.get(key)? {
        Value::Array(a) if a.first().is_some_and(|x| !x.is_number()) => {
            let parts: Vec<String> = a.iter().filter_map(text).collect();
            (!parts.is_empty()).then(|| parts.join("; "))
        }
        other => text(other),
    }
}

/// One line of `journalctl -o json`; `None` for anything else.
pub fn parse_line(line: &str) -> Option<Entry> {
    let v: Value = serde_json::from_str(line).ok()?;
    if !v.is_object() {
        return None;
    }
    Some(Entry {
        time_us: field(&v, "__REALTIME_TIMESTAMP")?.parse().ok()?,
        priority: field(&v, "PRIORITY").and_then(|p| p.parse().ok()),
        ident: field(&v, "SYSLOG_IDENTIFIER")
            .or_else(|| field(&v, "_COMM"))
            .unwrap_or_else(|| "?".to_owned()),
        pid: field(&v, "_PID"),
        unit: field(&v, "_SYSTEMD_UNIT"),
        message: field(&v, "MESSAGE").unwrap_or_default(),
        cursor: field(&v, "__CURSOR"),
    })
}

impl Entry {
    /// Local time as `YYYY-MM-DD HH:MM:SS`.
    pub fn local_time(&self) -> String {
        let secs = i64::try_from(self.time_us / 1_000_000).unwrap_or(0);
        omni_core::units::format_local_time(secs)
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.local_time(), self.ident)?;
        if let Some(pid) = &self.pid {
            write!(f, "[{pid}]")?;
        }
        let prio = self
            .priority
            .and_then(|p| PRIORITY_NAMES.get(usize::from(p)))
            .unwrap_or(&"priority?");
        write!(f, " ({prio}): {}", cut(&self.message, 200))
    }
}

/// Collapses whitespace and shortens to `max` characters.
pub fn cut(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &flat[..i]),
        None => flat,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn priorities() {
        assert_eq!("err".parse(), Ok(Priority::UpTo(3)));
        assert_eq!("Error".parse(), Ok(Priority::UpTo(3)));
        assert_eq!("4".parse(), Ok(Priority::UpTo(4)));
        assert_eq!("err..alert".parse(), Ok(Priority::Range(1, 3)));
        assert_eq!("warning..notice".parse(), Ok(Priority::Range(4, 5)));
        for bad in ["", "8", "fatal", "err..", "..3", "1..9"] {
            assert!(bad.parse::<Priority>().is_err(), "{bad:?}");
        }
        assert_eq!(Priority::UpTo(3).to_string(), "err or higher");
        assert_eq!(Priority::UpTo(0).to_string(), "emerg");
        assert_eq!(Priority::Range(1, 3).to_string(), "alert..err");
        assert_eq!(Priority::Range(1, 3).arg(), "1..3");
    }

    #[test]
    fn field_matches() {
        assert!("_COMM=sshd".parse::<FieldMatch>().is_ok());
        assert!(
            "MESSAGE_ID=fc2e22bc6ee647b6b90729ab34a250b1"
                .parse::<FieldMatch>()
                .is_ok()
        );
        assert!(
            "_PID=".parse::<FieldMatch>().is_ok(),
            "empty value is allowed"
        );
        for bad in ["sshd", "=x", "_comm=sshd", "1ABC=x", "A B=x", "--unit=x"] {
            assert!(bad.parse::<FieldMatch>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn unit_patterns_get_the_service_type() {
        for (given, arg) in [
            ("nginx", "nginx"),
            ("php*-fpm", "php*-fpm.service"),
            ("php?.?-fpm", "php?.?-fpm.service"),
            ("php*-fpm.service", "php*-fpm.service"),
            ("docker*.socket", "docker*.socket"),
            ("php*", "php*"),
            ("getty@tty[12]", "getty@tty[12].service"),
        ] {
            assert_eq!(unit_arg(given), arg, "{given}");
        }
    }

    #[test]
    fn args() {
        let units = vec!["nginx".to_owned(), "php-fpm.service".to_owned()];
        let fields = vec!["_COMM=nginx".parse().unwrap()];
        let a = journalctl_args(&Query {
            units: &units,
            identifiers: &["-odd".to_owned()],
            priority: Some(Priority::UpTo(3)),
            fields: &fields,
            start: Start::Since(1_700_000_000),
        });
        assert_eq!(
            a,
            [
                "--no-pager",
                "--output=json",
                "--output-fields=MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_COMM,_PID,_SYSTEMD_UNIT",
                "--reverse",
                "--since=@1700000000",
                "--unit=nginx",
                "--unit=php-fpm.service",
                "--identifier=-odd",
                "--priority=3",
                "_COMM=nginx",
            ]
        );
        let a = journalctl_args(&Query {
            units: &[],
            identifiers: &[],
            priority: None,
            fields: &[],
            start: Start::AfterCursor("s=1;i=2".into()),
        });
        assert_eq!(a[3..], ["--after-cursor=s=1;i=2"], "forward, no --since");
    }

    #[test]
    fn parsing() {
        let e = parse_line(
            r#"{"__REALTIME_TIMESTAMP":"1797938987192760","PRIORITY":"3","_COMM":"sshd-session","SYSLOG_IDENTIFIER":"sshd","_PID":"42","_SYSTEMD_UNIT":"sshd.service","MESSAGE":"error: kex\n  failed"}"#,
        )
        .unwrap();
        assert_eq!(e.time_us, 1_797_938_987_192_760);
        assert_eq!(e.priority, Some(3));
        assert_eq!(e.ident, "sshd");
        assert_eq!(e.unit.as_deref(), Some("sshd.service"));
        assert_eq!(e.cursor, None);
        let c = parse_line(r#"{"__REALTIME_TIMESTAMP":"1","__CURSOR":"s=a;i=1"}"#).unwrap();
        assert_eq!(c.cursor.as_deref(), Some("s=a;i=1"));
        assert!(
            e.to_string()
                .ends_with(" sshd[42] (err): error: kex failed"),
            "{e}"
        );

        // binary message, no identifier, no priority
        let e = parse_line(r#"{"__REALTIME_TIMESTAMP":"1","_COMM":"app","MESSAGE":[104,105,255]}"#)
            .unwrap();
        assert_eq!(e.message, "hi\u{fffd}");
        assert_eq!(e.ident, "app");
        assert!(
            e.to_string().ends_with(" app (priority?): hi\u{fffd}"),
            "{e}"
        );

        // field present twice, message too large (null)
        let e = parse_line(
            r#"{"__REALTIME_TIMESTAMP":"1","SYSLOG_IDENTIFIER":["a","b"],"MESSAGE":null}"#,
        )
        .unwrap();
        assert_eq!(e.ident, "a; b");
        assert_eq!(e.message, "");

        for bad in ["-- No entries --", "", "[1]", r#"{"MESSAGE":"no time"}"#] {
            assert!(parse_line(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn cutting() {
        assert_eq!(cut("abcdef", 3), "abc…");
        assert_eq!(cut(" a\r\n b ", 10), "a b");
    }
}
