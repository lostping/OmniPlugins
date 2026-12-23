//! `check_journal` – count matching entries in the systemd journal.
//!
//! The Linux counterpart of `check_eventlog`. Reads the journal with `journalctl -o json`,
//! so the binary stays static and works with every systemd version since 236.
//! On other systems the program only reports UNKNOWN.

#[cfg(target_os = "linux")]
mod journal;
mod model;

use std::time::Duration;

use clap::Parser;
use omni_core::cli::{self, CommonArgs};
use omni_core::incremental::{Incremental, IncrementalArgs, RunState, Tally, now_epoch};
use omni_core::units::{format_duration, parse_duration};
use omni_core::{CheckOutput, MatchMode, Matcher, PerfData, Range, Thresholds, Unit};

use model::{Entry, FieldMatch, Found, Priority, Query, Start, is_bad_cursor};

/// Maximum number of entries listed with `--list`.
const LIST_LIMIT: usize = 20;

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Count matching entries in the systemd journal",
    after_help = "Without -w/-c every matching entry is CRITICAL (same as -c 0).\n\
                  Several --unit (or --identifier) values: any of them matches. Different \
                  options must all match. Several --text values: any of them matches.\n\
                  With --incremental only entries new since the last run count (--since then \
                  limits how far back the first run reads).\n\
                  The user running the check needs read access to the system journal \
                  (group systemd-journal).\n\
                  Examples:\n  \
                  check_journal --unit nginx --priority err\n  \
                  check_journal --identifier kernel --text 'Out of memory' --since 1h\n  \
                  check_journal --unit sshd --text 'Failed password' --since 10m -w 5 -c 20\n  \
                  check_journal --unit backup.service --text 'backup finished' --since 1d -c 1:\n  \
                  check_journal --unit nginx --priority err --incremental --hold 1h"
)]
struct Args {
    /// systemd unit (`.service` may be omitted, globs allowed); repeat for several
    #[arg(short = 'u', long = "unit", value_name = "UNIT")]
    units: Vec<String>,

    /// syslog identifier (`SYSLOG_IDENTIFIER`, e.g. kernel, sshd, CRON); repeat for several
    #[arg(short = 'i', long = "identifier", value_name = "ID")]
    identifiers: Vec<String>,

    /// Priority and all more important ones (err = emerg..err), or a range like warning..err
    #[arg(short = 'p', long, value_name = "PRIORITY")]
    priority: Option<Priority>,

    /// Journal match FIELD=VALUE, e.g. _COMM=sshd or _UID=0; repeat for several
    #[arg(short = 'f', long = "field", value_name = "FIELD=VALUE")]
    fields: Vec<FieldMatch>,

    /// Text in the message; repeat for several (any of them matches)
    #[arg(short = 'T', long = "text", value_name = "TEXT")]
    texts: Vec<String>,

    /// Treat --text as regular expressions
    #[arg(long)]
    regex: bool,

    /// Match --text case-sensitively (default: case-insensitive)
    #[arg(long)]
    match_case: bool,

    /// Time window back from now (e.g. 15m, 2h, 3d); with --incremental the maximum look-back
    #[arg(long, value_name = "DURATION", default_value = "15m")]
    since: String,

    /// List the newest matching entries in the long output (max. 20)
    #[arg(short = 'l', long)]
    list: bool,

    #[command(flatten)]
    incremental: IncrementalArgs,

    #[command(flatten)]
    common: CommonArgs,
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || check(&args));
}

fn check(args: &Args) -> anyhow::Result<CheckOutput> {
    let since = parse_duration(&args.since, "m")?;
    let texts = text_matchers(args)?;
    let inc = Incremental::new(&args.incremental, "check_journal", &state_key(args))?;
    if let Some(i) = &inc {
        args.common
            .debug(1, format_args!("state file {}", i.path().display()));
    }
    let mut state: RunState<String> = inc.as_ref().map(Incremental::load).unwrap_or_default();
    let now = now_epoch();
    let window_start = u64::try_from(now)
        .unwrap_or(0)
        .saturating_sub(since.as_secs());
    let accept = |e: &Entry| texts.is_empty() || texts.iter().any(|m| m.is_match(&e.message));
    let keep = if args.list { LIST_LIMIT } else { 1 };
    let run = |start: Start| {
        let jargs = model::journalctl_args(&Query {
            units: &args.units,
            identifiers: &args.identifiers,
            priority: args.priority,
            fields: &args.fields,
            start,
        });
        args.common
            .debug(1, format_args!("journalctl {}", jargs.join(" ")));
        read(&jargs, window_start, &accept, keep)
    };

    // without a bookmark: the journal's end before reading, the bookmark if nothing matches
    let fresh = |state: &mut RunState<String>| -> anyhow::Result<(Found, Option<String>)> {
        state.bookmark = None;
        let tail = if inc.is_some() { tail_cursor()? } else { None };
        Ok((run(Start::Since(window_start))?, tail))
    };
    let cursor = inc.as_ref().and(state.bookmark.clone());
    let (mut found, tail) = match cursor {
        Some(c) => match run(Start::AfterCursor(c)) {
            Err(e) if is_bad_cursor(&e) => {
                args.common
                    .debug(1, format_args!("bookmark rejected ({e:#}), starting over"));
                fresh(&mut state)?
            }
            other => (other?, None),
        },
        None => fresh(&mut state)?,
    };

    let Some(inc) = inc else {
        return evaluate(args, found.count, &found.newest, since, None);
    };
    let first = state.bookmark.is_none();
    if let Some(c) = found.last_cursor.take().or(tail) {
        state.bookmark = Some(c);
    }
    let tally = state.tally(
        now,
        inc.hold(),
        found.count as u64,
        found.newest.first().map(ToString::to_string),
    );
    let result = IncResult {
        inc: &inc,
        tally: &tally,
        first,
    };
    let out = evaluate(args, found.count, &found.newest, since, Some(&result))?;
    inc.save(&state)?;
    Ok(out)
}

#[cfg(target_os = "linux")]
fn read(
    jargs: &[String],
    window_start: u64,
    accept: &dyn Fn(&Entry) -> bool,
    keep: usize,
) -> anyhow::Result<Found> {
    journal::read(
        jargs,
        journal::ReadOpts {
            forward: !jargs.iter().any(|a| a == "--reverse"),
            min_time_us: window_start.saturating_mul(1_000_000),
            accept,
            keep,
        },
    )
}

#[cfg(target_os = "linux")]
fn tail_cursor() -> anyhow::Result<Option<String>> {
    journal::tail_cursor()
}

#[cfg(not(target_os = "linux"))]
#[allow(clippy::unnecessary_wraps)] // same signature as on Linux
fn tail_cursor() -> anyhow::Result<Option<String>> {
    Ok(None)
}

#[cfg(not(target_os = "linux"))]
fn read(_: &[String], _: u64, _: &dyn Fn(&Entry) -> bool, _: usize) -> anyhow::Result<Found> {
    anyhow::bail!("check_journal is only supported on Linux")
}

fn text_matchers(args: &Args) -> anyhow::Result<Vec<Matcher>> {
    let mode = if args.regex {
        MatchMode::Regex
    } else {
        MatchMode::Substring
    };
    Ok(args
        .texts
        .iter()
        .map(|t| Matcher::new(t, mode, args.match_case))
        .collect::<Result<Vec<_>, _>>()?)
}

/// Filter options and thresholds: services that differ in them get separate state files
/// (`--since` is not part of it, `--hold` is added by `Incremental`).
fn state_key(a: &Args) -> String {
    let fields: Vec<String> = a.fields.iter().map(ToString::to_string).collect();
    [
        a.units.join("\u{1f}"),
        a.identifiers.join("\u{1f}"),
        a.priority.map(Priority::arg).unwrap_or_default(),
        fields.join("\u{1f}"),
        a.texts.join("\u{1f}"),
        a.regex.to_string(),
        a.match_case.to_string(),
        a.common.warning.clone().unwrap_or_default(),
        a.common.critical.clone().unwrap_or_default(),
    ]
    .join("\u{1e}")
}

/// Short description of the filters for the summary; `window` is the time part.
fn describe(args: &Args, window: &str) -> String {
    let mut parts = Vec::new();
    if !args.units.is_empty() {
        parts.push(format!("unit {}", args.units.join("/")));
    }
    if !args.identifiers.is_empty() {
        parts.push(format!("identifier {}", args.identifiers.join("/")));
    }
    if let Some(p) = args.priority {
        parts.push(format!("priority {p}"));
    }
    for f in &args.fields {
        parts.push(f.to_string());
    }
    if !args.texts.is_empty() {
        let t: Vec<String> = args.texts.iter().map(|t| format!("'{t}'")).collect();
        parts.push(format!("text {}", t.join(" or ")));
    }
    parts.push(window.to_owned());
    parts.join(", ")
}

/// Result of the incremental mode, for the output.
struct IncResult<'a> {
    inc: &'a Incremental,
    tally: &'a Tally,
    /// No bookmark yet: the time window was read.
    first: bool,
}

/// `count`/`newest`: the matches of this run. In incremental mode the thresholds apply to the
/// new plus the held matches.
#[allow(clippy::cast_precision_loss)]
fn evaluate(
    args: &Args,
    count: usize,
    newest: &[Entry],
    since: Duration,
    inc: Option<&IncResult<'_>>,
) -> anyhow::Result<CheckOutput> {
    let mut t = args.common.thresholds()?;
    if t == Thresholds::default() {
        t.critical = Some(Range::parse("0")?);
    }
    let last = format!("last {}", format_duration(since));
    let (value, head, window, newest_text) = match inc {
        None => {
            let noun = if count == 1 { "entry" } else { "entries" };
            let head = format!("{count} matching {noun}");
            let newest_text = newest.first().map(ToString::to_string);
            (count as u64, head, last, newest_text)
        }
        Some(i) => {
            let window = if i.first {
                format!("first run, {last}")
            } else {
                "since last run".to_owned()
            };
            let head = i.inc.describe(i.tally, "entry", "entries");
            (i.tally.total, head, window, i.tally.newest.clone())
        }
    };
    let mut summary = format!("{head} ({})", describe(args, &window));
    if let Some(n) = newest_text {
        summary = format!("{summary}, newest: {n}");
    }
    let mut out = CheckOutput::new(t.evaluate(value as f64), summary);
    out.perf(
        PerfData::new("entries", value as f64, Unit::None)
            .thresholds(&t)
            .min(0.0),
    );
    if inc.is_some() {
        out.perf(PerfData::new("new", count as f64, Unit::None).min(0.0));
    }
    if args.list {
        for e in newest.iter().take(LIST_LIMIT) {
            out.line(e.to_string());
        }
        if count > LIST_LIMIT {
            out.line(format!("... and {} more", count - LIST_LIMIT));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use omni_core::State;

    fn entry(msg: &str) -> Entry {
        Entry {
            time_us: 0,
            priority: Some(3),
            ident: "nginx".into(),
            pid: Some("812".into()),
            unit: Some("nginx.service".into()),
            message: msg.into(),
            cursor: None,
        }
    }

    fn parse(list: &[&str]) -> Args {
        let mut v = vec!["check_journal"];
        v.extend_from_slice(list);
        Args::try_parse_from(v).unwrap()
    }

    fn run(list: &[&str], count: usize, newest: &[Entry]) -> CheckOutput {
        let args = parse(list);
        let since = parse_duration(&args.since, "m").unwrap();
        evaluate(&args, count, newest, since, None).unwrap()
    }

    #[test]
    fn any_entry_is_critical_by_default() {
        let out = run(
            &["--unit", "nginx", "--priority", "err"],
            1,
            &[entry("connect() failed")],
        );
        assert_eq!(out.state, State::Critical);
        assert!(
            out.summary.starts_with(
                "1 matching entry (unit nginx, priority err or higher, last 15m), newest: "
            ),
            "{}",
            out.summary
        );
        assert!(
            out.summary.ends_with(" nginx[812] (err): connect() failed"),
            "{}",
            out.summary
        );
        assert_eq!(out.perfdata(), ["'entries'=1;;0;0"]);
        let out = run(&[], 0, &[]);
        assert_eq!(out.state, State::Ok);
        assert_eq!(out.summary, "0 matching entries (last 15m)");
    }

    #[test]
    fn alive_check() {
        let args = [
            "-u", "backup", "-T", "finished", "--since", "1d", "-c", "1:",
        ];
        let out = run(&args, 0, &[]);
        assert_eq!(out.state, State::Critical);
        assert_eq!(
            out.summary,
            "0 matching entries (unit backup, text 'finished', last 1d)"
        );
        assert_eq!(run(&args, 1, &[entry("finished")]).state, State::Ok);
    }

    #[test]
    fn list_is_limited() {
        let many: Vec<Entry> = (0..20).map(|i| entry(&format!("m{i}"))).collect();
        let out = run(&["-l", "-w", "10", "-c", "30"], 25, &many);
        assert_eq!(out.state, State::Warning);
        assert_eq!(out.long_output().len(), 21);
        assert_eq!(out.long_output()[20], "... and 5 more");
    }

    fn run_inc(list: &[&str], new: u64, held: u64, first: bool) -> CheckOutput {
        let mut v = vec!["--incremental"];
        v.extend_from_slice(list);
        let args = parse(&v);
        let inc = Incremental::new(&args.incremental, "check_journal", &state_key(&args))
            .unwrap()
            .unwrap();
        let newest: Vec<Entry> = (0..new).map(|_| entry("boom")).collect();
        let tally = Tally {
            new,
            total: new + held,
            newest: if new > 0 {
                Some("boom".into())
            } else {
                (held > 0).then(|| "held one".to_owned())
            },
        };
        let r = IncResult {
            inc: &inc,
            tally: &tally,
            first,
        };
        let count = usize::try_from(new).unwrap();
        evaluate(&args, count, &newest, Duration::from_mins(15), Some(&r)).unwrap()
    }

    #[test]
    fn incremental_output() {
        let out = run_inc(&["-u", "nginx"], 2, 0, false);
        assert_eq!(out.state, State::Critical);
        assert_eq!(
            out.summary,
            "2 new matching entries (unit nginx, since last run), newest: boom"
        );
        assert_eq!(out.perfdata(), ["'entries'=2;;0;0", "'new'=2;;;0"]);
        let out = run_inc(&["-u", "nginx"], 0, 0, true);
        assert_eq!(out.state, State::Ok);
        assert_eq!(
            out.summary,
            "0 new matching entries (unit nginx, first run, last 15m)"
        );
        let out = run_inc(&["-u", "nginx", "--hold", "1h"], 0, 3, false);
        assert_eq!(out.state, State::Critical, "held matches keep the alert");
        assert_eq!(
            out.summary,
            "3 matching entries in the last 1h (0 new) (unit nginx, since last run), newest: held one"
        );
        assert_eq!(out.perfdata(), ["'entries'=3;;0;0", "'new'=0;;;0"]);
    }

    #[test]
    fn state_keys() {
        let key = |list: &[&str]| state_key(&parse(list));
        assert_eq!(key(&["-u", "a", "--since", "1h", "-l"]), key(&["-u", "a"]));
        assert_ne!(key(&["-u", "a", "-c", "5"]), key(&["-u", "a"]));
        assert_ne!(key(&["-u", "a"]), key(&["-u", "b"]));
        assert_ne!(key(&["-u", "a", "-u", "b"]), key(&["-u", "ab"]));
        assert_ne!(key(&["-T", "x"]), key(&["-T", "x", "--regex"]));
        assert_ne!(key(&["-u", "a"]), key(&["-i", "a"]));
    }

    #[test]
    fn option_parsing() {
        let a = parse(&[
            "-u",
            "a",
            "-u",
            "b",
            "-p",
            "warning..err",
            "-f",
            "_UID=0",
            "-i",
            "kernel",
        ]);
        assert_eq!(a.units, ["a", "b"]);
        assert_eq!(a.priority, Some(Priority::Range(3, 4)));
        assert_eq!(
            describe(&a, "last 1m"),
            "unit a/b, identifier kernel, priority err..warning, _UID=0, last 1m"
        );
        assert!(Args::try_parse_from(["c", "-p", "fatal"]).is_err());
        assert!(Args::try_parse_from(["c", "-f", "comm=x"]).is_err());
        assert!(Args::try_parse_from(["c", "--hold", "1h"]).is_err());
        let bad_regex = parse(&["-T", "(", "--regex"]);
        assert!(text_matchers(&bad_regex).is_err());
    }
}
