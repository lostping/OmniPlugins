//! Query building and evaluation (independent of the Windows API for testability).

// Only the tests use some of these items on other systems; the program itself is Windows-only.
#![cfg_attr(not(windows), allow(dead_code))]

use std::fmt;

/// Event level as shown in the Event Viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Level {
    Critical,
    Error,
    Warning,
    /// Information (level 4) and "log always" (level 0), without the audit events of the
    /// Security log (which also have level 0)
    Information,
    Verbose,
    /// Security log: audit failure
    AuditFailure,
    /// Security log: audit success
    AuditSuccess,
}

impl Level {
    /// `XPath` condition inside `System[...]`.
    fn xpath(self) -> &'static str {
        match self {
            Level::Critical => "Level=1",
            Level::Error => "Level=2",
            Level::Warning => "Level=3",
            Level::Information => "Level=0 or Level=4",
            Level::Verbose => "Level=5",
            Level::AuditFailure => "band(Keywords,4503599627370496)",
            Level::AuditSuccess => "band(Keywords,9007199254740992)",
        }
    }

    /// Does an event match one of `levels` (empty = no level filter)? The query already
    /// selects by level; this also takes the audit events (level 0) out of `information`,
    /// which the query language cannot express (`band()` cannot be negated there).
    pub fn any_matches(levels: &[Level], level: u8, keywords: u64) -> bool {
        let audit = keywords & (KEYWORD_AUDIT_FAILURE | KEYWORD_AUDIT_SUCCESS) != 0;
        levels.is_empty()
            || levels.iter().any(|l| match l {
                Level::Critical => level == 1,
                Level::Error => level == 2,
                Level::Warning => level == 3,
                Level::Information => (level == 0 || level == 4) && !audit,
                Level::Verbose => level == 5,
                Level::AuditFailure => keywords & KEYWORD_AUDIT_FAILURE != 0,
                Level::AuditSuccess => keywords & KEYWORD_AUDIT_SUCCESS != 0,
            })
    }
}

/// Keyword bit of Security log events whose audit failed (`0x10000000000000`).
pub const KEYWORD_AUDIT_FAILURE: u64 = 4_503_599_627_370_496;
/// Keyword bit of Security log events whose audit succeeded (`0x20000000000000`).
pub const KEYWORD_AUDIT_SUCCESS: u64 = 9_007_199_254_740_992;

/// Name of an event's level for the output, like the Event Viewer shows it: audit events
/// have level 0 ("log always"), their result is in the keywords.
pub fn level_name(level: u8, keywords: u64) -> &'static str {
    if keywords & KEYWORD_AUDIT_FAILURE != 0 {
        return "audit failure";
    }
    if keywords & KEYWORD_AUDIT_SUCCESS != 0 {
        return "audit success";
    }
    match level {
        1 => "critical",
        2 => "error",
        3 => "warning",
        0 | 4 => "information",
        5 => "verbose",
        _ => "level?",
    }
}

/// Event ID list like `1000,1001,2000-2010`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdRanges(Vec<(u32, u32)>);

impl std::str::FromStr for IdRanges {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut out = Vec::new();
        for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let num = |t: &str| -> Result<u32, String> {
                let n: u32 = t
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid event ID '{}'", t.trim()))?;
                if n > 65535 {
                    return Err(format!("event ID {n} is larger than 65535"));
                }
                Ok(n)
            };
            let (a, b) = match part.split_once('-') {
                Some((a, b)) => (num(a)?, num(b)?),
                None => (num(part)?, num(part)?),
            };
            if a > b {
                return Err(format!("invalid ID range '{part}'"));
            }
            out.push((a, b));
        }
        if out.is_empty() {
            return Err("empty event ID list".to_owned());
        }
        Ok(Self(out))
    }
}

impl fmt::Display for IdRanges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self
            .0
            .iter()
            .map(|&(a, b)| {
                if a == b {
                    a.to_string()
                } else {
                    format!("{a}-{b}")
                }
            })
            .collect();
        f.write_str(&parts.join(","))
    }
}

impl IdRanges {
    fn xpath(&self) -> String {
        let parts: Vec<String> = self
            .0
            .iter()
            .map(|&(a, b)| {
                if a == b {
                    format!("EventID={a}")
                } else {
                    format!("(EventID>={a} and EventID<={b})")
                }
            })
            .collect();
        parts.join(" or ")
    }
}

/// `XPath` query for `EvtQuery`. Only numbers end up in the query, never names or texts.
/// `after_record`: only events with a higher `EventRecordID` (incremental mode).
pub fn build_xpath(
    levels: &[Level],
    ids: &[IdRanges],
    since_ms: u64,
    after_record: Option<u64>,
) -> String {
    let mut conditions = Vec::new();
    if !levels.is_empty() {
        let l: Vec<&str> = levels.iter().map(|l| l.xpath()).collect();
        conditions.push(format!("({})", l.join(" or ")));
    }
    if !ids.is_empty() {
        let i: Vec<String> = ids.iter().map(IdRanges::xpath).collect();
        conditions.push(format!("({})", i.join(" or ")));
    }
    if let Some(r) = after_record {
        conditions.push(format!("EventRecordID > {r}"));
    }
    conditions.push(format!("TimeCreated[timediff(@SystemTime) <= {since_ms}]"));
    format!("*[System[{}]]", conditions.join(" and "))
}

/// One event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub provider: String,
    pub id: u32,
    pub level: u8,
    /// Keyword bits (audit success/failure in the Security log)
    pub keywords: u64,
    /// `EventRecordID`: position in the log (bookmark of the incremental mode)
    pub record: u64,
    /// FILETIME (100 ns since 1601-01-01 UTC).
    pub time: u64,
    /// Formatted message, if it was needed.
    pub message: Option<String>,
}

impl Event {
    /// Local time as `YYYY-MM-DD HH:MM:SS`.
    pub fn local_time(&self) -> String {
        const UNIX_OFFSET_SECS: i64 = 11_644_473_600;
        let secs = i64::try_from(self.time / 10_000_000).unwrap_or(0) - UNIX_OFFSET_SECS;
        omni_core::units::format_local_time(secs)
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} ({})",
            self.local_time(),
            self.provider,
            self.id,
            level_name(self.level, self.keywords)
        )?;
        if let Some(m) = &self.message {
            write!(f, ": {}", cut(m, 200))?;
        }
        Ok(())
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

/// Values of `<Data>` elements in event XML, used when no message text is available.
pub fn data_from_xml(xml: &str) -> String {
    let mut values = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<Data") {
        rest = &rest[start..];
        let Some(gt) = rest.find('>') else { break };
        if rest[..gt].ends_with('/') {
            rest = &rest[gt + 1..];
            continue; // empty element <Data/>
        }
        let body = &rest[gt + 1..];
        let Some(end) = body.find("</Data>") else {
            break;
        };
        let value = unescape(&body[..end]);
        if !value.trim().is_empty() {
            values.push(value);
        }
        rest = &body[end..];
    }
    values.join("; ")
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn id_ranges() {
        let r: IdRanges = "1000, 1001,2000-2010".parse().unwrap();
        assert_eq!(r.0, vec![(1000, 1000), (1001, 1001), (2000, 2010)]);
        assert_eq!(
            r.xpath(),
            "EventID=1000 or EventID=1001 or (EventID>=2000 and EventID<=2010)"
        );
        for bad in ["", "abc", "10-5", "70000", "1;;2", "-5"] {
            assert!(bad.parse::<IdRanges>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn xpath() {
        assert_eq!(
            build_xpath(&[], &[], 900_000, None),
            "*[System[TimeCreated[timediff(@SystemTime) <= 900000]]]"
        );
        let q = build_xpath(
            &[Level::Error, Level::Information],
            &["4625".parse().unwrap()],
            60_000,
            None,
        );
        assert_eq!(
            q,
            "*[System[(Level=2 or Level=0 or Level=4) and (EventID=4625) and \
             TimeCreated[timediff(@SystemTime) <= 60000]]]"
        );
        assert_eq!(
            build_xpath(&[Level::Error], &[], 1000, Some(4711)),
            "*[System[(Level=2) and EventRecordID > 4711 and \
             TimeCreated[timediff(@SystemTime) <= 1000]]]"
        );
    }

    #[test]
    fn xml_data_fallback() {
        let xml = r#"<Event><EventData><Data Name="a">disk &amp; tape</Data><Data/><Data>  </Data><Data Name="b">E:</Data></EventData></Event>"#;
        assert_eq!(data_from_xml(xml), "disk & tape; E:");
        assert_eq!(data_from_xml("<Event/>"), "");
    }

    #[test]
    fn display_and_cut() {
        let e = Event {
            provider: "MSSQLSERVER".into(),
            id: 17883,
            level: 2,
            keywords: 0,
            record: 1,
            time: 0,
            message: Some("a\r\n  b".into()),
        };
        assert!(
            e.to_string().ends_with("MSSQLSERVER 17883 (error): a b"),
            "{e}"
        );
        let audit = Event {
            provider: "Microsoft-Windows-Security-Auditing".into(),
            id: 4625,
            level: 0,
            keywords: 0x8010_0000_0000_0000,
            record: 2,
            time: 0,
            message: None,
        };
        assert!(
            audit.to_string().ends_with("4625 (audit failure)"),
            "{audit}"
        );
        assert_eq!(level_name(0, 0x8020_0000_0000_0000), "audit success");
        assert_eq!(level_name(0, 0), "information");
    }

    #[test]
    fn information_excludes_audit_events() {
        let failure = 0x8010_0000_0000_0000;
        let success = 0x8020_0000_0000_0000;
        let classic = 0x0080_0000_0000_0000;
        assert!(Level::any_matches(&[], 0, failure));
        assert!(Level::any_matches(&[Level::Information], 0, classic));
        assert!(Level::any_matches(&[Level::Information], 4, 0));
        assert!(!Level::any_matches(&[Level::Information], 0, failure));
        assert!(!Level::any_matches(&[Level::Information], 0, success));
        assert!(Level::any_matches(
            &[Level::Information, Level::AuditFailure],
            0,
            failure
        ));
        assert!(Level::any_matches(&[Level::AuditSuccess], 0, success));
        assert!(!Level::any_matches(&[Level::AuditSuccess], 0, failure));
        assert!(Level::any_matches(&[Level::Error], 2, 0));
        assert!(!Level::any_matches(&[Level::Error], 3, 0));
        assert_eq!(cut("abcdef", 3), "abc…");
    }
}
