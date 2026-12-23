//! `check_eventlog` – count matching events in a Windows event log.
//!
//! Replaces the legacy `EventLog` and `EventLogWMI` plugins. Uses the native Event Log API
//! (`EvtQuery`) instead of WMI, so the newer channels (`Microsoft-Windows-*/Operational`)
//! work too. On other systems the program only reports UNKNOWN.

#[cfg(windows)]
mod evt;
mod model;

use std::time::Duration;

use clap::{Parser, ValueEnum};
use omni_core::cli::{self, CommonArgs};
use omni_core::incremental::{Incremental, IncrementalArgs, RunState, Tally, now_epoch};
use omni_core::units::{format_duration, parse_duration};
use omni_core::{CheckOutput, MatchMode, Matcher, PerfData, Range, Thresholds, Unit};

use model::{Event, IdRanges, Level};

/// Maximum number of events listed with `--list`.
const LIST_LIMIT: usize = 20;

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Count matching events in a Windows event log",
    after_help = "Without -w/-c every matching event is CRITICAL (same as -c 0).\n\
                  Several --text values: an event matches if its message contains any of them.\n\
                  Examples:\n  \
                  check_eventlog --log System --level critical,error\n  \
                  check_eventlog --log Application --source 'MSSQL*' --id 17883,17884 --since 1h\n  \
                  check_eventlog --log Security --level audit-failure --id 4625 -w 5 -c 20\n  \
                  check_eventlog --log Application --source Backup --text 'completed successfully' --since 1d -c 1:\n  \
                  check_eventlog --log System --level critical,error --incremental --hold 1h"
)]
struct Args {
    /// Event log (channel), e.g. System, Application, Microsoft-Windows-TaskScheduler/Operational
    #[arg(short = 'L', long)]
    log: String,

    /// Event source (provider); repeat for several
    #[arg(short = 's', long = "source", value_name = "SOURCE")]
    sources: Vec<String>,

    /// How --source is matched
    #[arg(long = "source-match", value_name = "MODE", default_value = "exact")]
    source_match: MatchMode,

    /// Levels to count (comma separated)
    #[arg(long = "level", value_enum, value_delimiter = ',')]
    levels: Vec<Level>,

    /// Event IDs and ranges, e.g. 1000,1001,2000-2010
    #[arg(short = 'i', long = "id", value_name = "IDS")]
    ids: Vec<IdRanges>,

    /// Text in the event message; repeat for several (any of them matches)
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

    /// List the newest matching events in the long output (max. 20)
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
    let ms = u64::try_from(since.as_millis()).unwrap_or(u64::MAX);
    let inc = Incremental::new(&args.incremental, "check_eventlog", &state_key(args))?;
    let mut state: RunState<u64> = inc.as_ref().map(Incremental::load).unwrap_or_default();
    // newest record before reading: bookmark if nothing matches, and a cleared log restarts
    // its record IDs, so a bookmark above it means "start over"
    let tail = match &inc {
        Some(i) => {
            args.common
                .debug(1, format_args!("state file {}", i.path().display()));
            newest_record(&args.log)?
        }
        None => None,
    };
    if let Some(b) = state.bookmark
        && tail.is_none_or(|t| b > t)
    {
        args.common.debug(
            1,
            format_args!("log was cleared (bookmark {b}), starting over"),
        );
        state.bookmark = None;
    }
    let xpath = model::build_xpath(&args.levels, &args.ids, ms, state.bookmark);
    args.common
        .debug(1, format_args!("log '{}', query {xpath}", args.log));
    let events = read(args, &xpath)?;

    let Some(inc) = inc else {
        return evaluate(args, &events, since, None);
    };
    let first = state.bookmark.is_none();
    state.bookmark = [state.bookmark, tail, events.first().map(|e| e.record)]
        .into_iter()
        .flatten()
        .max();
    let tally = state.tally(
        now_epoch(),
        inc.hold(),
        events.len() as u64,
        events.first().map(ToString::to_string),
    );
    let result = IncResult {
        inc: &inc,
        tally: &tally,
        first,
    };
    let out = evaluate(args, &events, since, Some(&result))?;
    inc.save(&state)?;
    Ok(out)
}

/// Log and filter options plus thresholds: services that differ in them get separate state
/// files (`--since` is not part of it, `--hold` is added by `Incremental`).
fn state_key(a: &Args) -> String {
    let levels: Vec<String> = a.levels.iter().map(|l| format!("{l:?}")).collect();
    let ids: Vec<String> = a.ids.iter().map(ToString::to_string).collect();
    [
        a.log.clone(),
        a.sources.join("\u{1f}"),
        format!("{:?}", a.source_match),
        levels.join(","),
        ids.join(","),
        a.texts.join("\u{1f}"),
        a.regex.to_string(),
        a.match_case.to_string(),
        a.common.warning.clone().unwrap_or_default(),
        a.common.critical.clone().unwrap_or_default(),
    ]
    .join("\u{1e}")
}

#[cfg(windows)]
fn newest_record(log: &str) -> anyhow::Result<Option<u64>> {
    evt::newest_record(log)
}

#[cfg(not(windows))]
#[allow(clippy::unnecessary_wraps)] // same signature as on Windows
fn newest_record(_: &str) -> anyhow::Result<Option<u64>> {
    Ok(None)
}

#[cfg(windows)]
fn read(args: &Args, xpath: &str) -> anyhow::Result<Vec<Event>> {
    let sources = args
        .sources
        .iter()
        .map(|s| Matcher::new(s, args.source_match, false))
        .collect::<Result<Vec<_>, _>>()?;
    let mode = if args.regex {
        MatchMode::Regex
    } else {
        MatchMode::Substring
    };
    let texts = args
        .texts
        .iter()
        .map(|t| Matcher::new(t, mode, args.match_case))
        .collect::<Result<Vec<_>, _>>()?;
    let keep = |e: &Event| {
        (sources.is_empty() || sources.iter().any(|m| m.is_match(&e.provider)))
            && Level::any_matches(&args.levels, e.level, e.keywords)
    };
    let text = |msg: &str| texts.iter().any(|m| m.is_match(msg));
    evt::read_events(&evt::Request {
        log: &args.log,
        xpath,
        keep: &keep,
        text: if texts.is_empty() { None } else { Some(&text) },
        format_first: if args.list { LIST_LIMIT } else { 1 },
    })
}

#[cfg(not(windows))]
fn read(args: &Args, _: &str) -> anyhow::Result<Vec<Event>> {
    // validate patterns anyway, so the behaviour of bad options is the same everywhere
    for s in &args.sources {
        Matcher::new(s, args.source_match, false)?;
    }
    anyhow::bail!("check_eventlog is only supported on Windows")
}

/// Short description of the filters for the summary; `window` is the time part.
fn describe(args: &Args, window: &str) -> String {
    let mut parts = vec![args.log.clone()];
    if !args.sources.is_empty() {
        parts.push(format!("source {}", args.sources.join("/")));
    }
    if !args.levels.is_empty() {
        let l: Vec<String> = args
            .levels
            .iter()
            .map(|l| {
                l.to_possible_value()
                    .map_or_else(String::new, |v| v.get_name().to_owned())
            })
            .collect();
        parts.push(format!("level {}", l.join("/")));
    }
    if !args.ids.is_empty() {
        let ids: Vec<String> = args.ids.iter().map(ToString::to_string).collect();
        parts.push(format!("id {}", ids.join(",")));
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

/// `events`: the matches of this run. In incremental mode the thresholds apply to the new
/// plus the held matches.
#[allow(clippy::cast_precision_loss)]
fn evaluate(
    args: &Args,
    events: &[Event],
    since: Duration,
    inc: Option<&IncResult<'_>>,
) -> anyhow::Result<CheckOutput> {
    let mut t = args.common.thresholds()?;
    if t == Thresholds::default() {
        t.critical = Some(Range::parse("0")?);
    }
    let n = events.len();
    let last = format!("last {}", format_duration(since));
    let (value, head, window, newest) = match inc {
        None => {
            let noun = if n == 1 { "event" } else { "events" };
            let newest = events.first().map(ToString::to_string);
            (n as u64, format!("{n} matching {noun}"), last, newest)
        }
        Some(i) => {
            let window = if i.first {
                format!("first run, {last}")
            } else {
                "since last run".to_owned()
            };
            let head = i.inc.describe(i.tally, "event", "events");
            (i.tally.total, head, window, i.tally.newest.clone())
        }
    };
    let mut summary = format!("{head} ({})", describe(args, &window));
    if let Some(newest) = newest {
        summary = format!("{summary}, newest: {newest}");
    }
    let mut out = CheckOutput::new(t.evaluate(value as f64), summary);
    out.perf(
        PerfData::new("events", value as f64, Unit::None)
            .thresholds(&t)
            .min(0.0),
    );
    if inc.is_some() {
        out.perf(PerfData::new("new", n as f64, Unit::None).min(0.0));
    }
    if args.list {
        for e in events.iter().take(LIST_LIMIT) {
            out.line(e.to_string());
        }
        if n > LIST_LIMIT {
            out.line(format!("... and {} more", n - LIST_LIMIT));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use omni_core::State;

    fn ev(id: u32, msg: &str) -> Event {
        Event {
            provider: "MSSQLSERVER".into(),
            id,
            level: 2,
            keywords: 0,
            record: u64::from(id),
            time: 0,
            message: Some(msg.into()),
        }
    }

    fn run(list: &[&str], events: &[Event]) -> CheckOutput {
        let mut v = vec!["check_eventlog", "--log", "Application"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        let since = parse_duration(&args.since, "m").unwrap();
        evaluate(&args, events, since, None).unwrap()
    }

    fn run_inc(list: &[&str], events: &[Event], held: u64, first: bool) -> CheckOutput {
        let mut v = vec!["check_eventlog", "--log", "System", "--incremental"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        let inc = Incremental::new(&args.incremental, "check_eventlog", &state_key(&args))
            .unwrap()
            .unwrap();
        let new = events.len() as u64;
        let tally = Tally {
            new,
            total: new + held,
            newest: events
                .first()
                .map(ToString::to_string)
                .or_else(|| (held > 0).then(|| "held one".to_owned())),
        };
        let r = IncResult {
            inc: &inc,
            tally: &tally,
            first,
        };
        evaluate(&args, events, Duration::from_mins(15), Some(&r)).unwrap()
    }

    #[test]
    fn incremental_output() {
        let out = run_inc(&["--level", "error"], &[ev(7, "disk")], 0, false);
        assert_eq!(out.state, State::Critical);
        assert!(
            out.summary.starts_with(
                "1 new matching event (System, level error, since last run), newest: "
            ),
            "{}",
            out.summary
        );
        assert_eq!(out.perfdata(), ["'events'=1;;0;0", "'new'=1;;;0"]);
        let out = run_inc(&[], &[], 0, true);
        assert_eq!(out.state, State::Ok);
        assert_eq!(
            out.summary,
            "0 new matching events (System, first run, last 15m)"
        );
        let out = run_inc(&["--hold", "2h", "-c", "2"], &[], 3, false);
        assert_eq!(out.state, State::Critical);
        assert_eq!(
            out.summary,
            "3 matching events in the last 2h (0 new) (System, since last run), newest: held one"
        );
    }

    #[test]
    fn state_keys() {
        let key = |list: &[&str]| {
            let mut v = vec!["c", "--log", "System"];
            v.extend_from_slice(list);
            state_key(&Args::try_parse_from(v).unwrap())
        };
        assert_eq!(key(&["--since", "1h", "-l"]), key(&[]));
        assert_ne!(key(&["--level", "error"]), key(&[]));
        assert_ne!(key(&["--id", "1"]), key(&["--id", "2"]));
        assert_ne!(key(&["-c", "5"]), key(&[]));
        let other_log = state_key(&Args::try_parse_from(["c", "--log", "Application"]).unwrap());
        assert_ne!(key(&[]), other_log);
    }

    #[test]
    fn any_event_is_critical_by_default() {
        let out = run(
            &["--source", "MSSQLSERVER", "--level", "error,critical"],
            &[ev(17883, "deadlock")],
        );
        assert_eq!(out.state, State::Critical);
        assert!(
            out.summary.starts_with(
                "1 matching event (Application, source MSSQLSERVER, level error/critical, last 15m), newest: "
            ),
            "{}",
            out.summary
        );
        assert!(
            out.summary.ends_with("MSSQLSERVER 17883 (error): deadlock"),
            "{}",
            out.summary
        );
        assert_eq!(out.perfdata(), ["'events'=1;;0;0"]);
        assert_eq!(run(&[], &[]).state, State::Ok);
    }

    #[test]
    fn alive_check() {
        assert_eq!(
            run(&["-c", "1:", "--since", "1d"], &[]).state,
            State::Critical
        );
        let out = run(&["-c", "1:", "--since", "1d"], &[ev(1, "ok")]);
        assert_eq!(out.state, State::Ok);
        assert!(out.summary.contains("last 1d"), "{}", out.summary);
    }

    #[test]
    fn list_is_limited() {
        let many: Vec<Event> = (0..25).map(|i| ev(i, "x")).collect();
        let out = run(&["-l", "-w", "10", "-c", "30"], &many);
        assert_eq!(out.state, State::Warning);
        assert_eq!(out.long_output().len(), 21);
        assert_eq!(out.long_output()[20], "... and 5 more");
    }

    #[test]
    fn option_parsing() {
        let a = Args::try_parse_from([
            "c",
            "-L",
            "System",
            "--id",
            "1,2-3",
            "--id",
            "7",
            "--level",
            "audit-failure",
        ])
        .unwrap();
        assert_eq!(a.ids.len(), 2);
        assert_eq!(a.levels, vec![Level::AuditFailure]);
        assert!(Args::try_parse_from(["c", "-L", "System", "--id", "99999"]).is_err());
        assert!(Args::try_parse_from(["c", "-L", "System", "--level", "fatal"]).is_err());
        assert!(Args::try_parse_from(["c"]).is_err(), "--log is required");
    }
}
