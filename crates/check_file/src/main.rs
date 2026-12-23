//! `check_file` – count files, check their age or size, or the total size of a directory.
//!
//! Replaces the legacy `FileCheck`, `FileAge`, `FileAge_Eventlog` and `DiskSpace` plugins.

use std::collections::HashSet;
use std::path::Path;

use anyhow::Context;
use clap::{Parser, ValueEnum};
use omni_core::cli::{self, CommonArgs};
use omni_core::files::{Entry, SelectArgs, SelectOptions, Selected, Selection};
use omni_core::incremental::{Incremental, IncrementalArgs, RunState, fnv1a, now_epoch};
use omni_core::units::{format_duration, format_size, parse_duration_secs, parse_size};
use omni_core::{CheckOutput, PerfData, State, Unit};

/// Maximum number of entries printed with `--list`.
const LIST_LIMIT: usize = 100;

/// Bookmark of the incremental mode: hashes of the paths that matched in the last run.
type Seen = Vec<u64>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Mode {
    /// Number of matching entries; -w/-c are plain numbers
    Count,
    /// Age of the oldest (or with --newest the newest) entry; -w/-c are durations (30m, 2h)
    Age,
    /// Size of the largest entry; -w/-c are sizes (500MB, 2GiB)
    Size,
    /// Total size of all matching files, always recursive; -w/-c are sizes
    Dirsize,
}

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Count files, check their age or size, or the total size of a directory",
    after_help = "Placeholders in --path and --name: {yyyy} {yy} {MM} {M} {MMM} {dd} {d} {ddd} \
                  {HH} {mm} {ss} {KW} (ISO week), combinable like {yyyy-MM-dd}; [S] = space.\n\
                  Examples:\n  \
                  check_file --path /var/spool/in --older-than 30m -c 0\n  \
                  check_file --path 'D:\\logs' --name 'app_{yyyy-MM-dd}.log' --mode age --newest -w 30m -c 1h\n  \
                  check_file --path /data --mode dirsize -w 80GB -c 95GB\n  \
                  check_file --path /var/crash --name '*.dmp' --incremental --hold 1h -c 0"
)]
struct Args {
    #[command(flatten)]
    select: SelectArgs,

    /// What to evaluate
    #[arg(short = 'm', long, value_enum, default_value_t = Mode::Count)]
    mode: Mode,

    /// Match directories instead of files (their size is the recursive total)
    #[arg(long)]
    dirs: bool,

    /// Mode age: use the newest instead of the oldest entry
    #[arg(long)]
    newest: bool,

    /// State if nothing matches in mode age/size [default: critical with --newest, else ok]
    #[arg(long, value_name = "STATE")]
    if_empty: Option<State>,

    /// List matching entries in the long output (max. 100)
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

/// Converts a `units` error into the `String` expected by `Range::parse_with`.
fn sizes(v: &str) -> Result<f64, String> {
    parse_size(v).map_err(|e| e.to_string())
}

fn seconds(v: &str) -> Result<f64, String> {
    parse_duration_secs(v, "s").map_err(|e| e.to_string())
}

#[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
fn check(args: &Args) -> anyhow::Result<CheckOutput> {
    if args.newest && args.mode != Mode::Age {
        anyhow::bail!("--newest is only valid with --mode age");
    }
    if args.incremental.hold.is_some() && args.mode != Mode::Count {
        anyhow::bail!("--hold is only valid with --mode count");
    }
    let thresholds = match args.mode {
        Mode::Count => args.common.thresholds(),
        Mode::Age => args.common.thresholds_with(seconds),
        Mode::Size | Mode::Dirsize => args.common.thresholds_with(sizes),
    }?;

    let need_size = matches!(args.mode, Mode::Size | Mode::Dirsize);
    let selection = match args.select.select(SelectOptions {
        dirs: args.dirs,
        force_recursive: args.mode == Mode::Dirsize,
        need_size,
    })? {
        Selected::Missing(out) => return Ok(out),
        Selected::Found(s) => s,
    };
    args.common.debug(
        1,
        format_args!(
            "path '{}', name '{}'",
            selection.root.display(),
            selection.name
        ),
    );

    let inc = Incremental::new(&args.incremental, "check_file", &state_key(args))?;
    if let Some(i) = &inc {
        args.common
            .debug(1, format_args!("state file {}", i.path().display()));
    }
    let mut state: RunState<Seen> = inc.as_ref().map(Incremental::load).unwrap_or_default();
    let window = if state.bookmark.is_none() {
        "first run"
    } else {
        "since last run"
    };
    let entries: Vec<&Entry> = if inc.is_some() {
        only_new(&selection, &mut state)
    } else {
        selection.entries.iter().collect()
    };
    let count = entries.len();
    let tally = inc.as_ref().map(|i| {
        let newest = entries.iter().min_by_key(|e| e.age);
        let newest = newest.map(|e| e.path.display().to_string());
        state.tally(now_epoch(), i.hold(), count as u64, newest)
    });

    let (what, one) = match (args.dirs, inc.is_some()) {
        (true, false) => ("directories", "directory"),
        (false, false) => ("files", "file"),
        (true, true) => ("new directories", "new directory"),
        (false, true) => ("new files", "new file"),
    };
    let counted = if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {what}")
    };
    let location = format!("'{}' in {}", selection.name, selection.root.display());

    let (mut out, value_perf) = match args.mode {
        Mode::Count => {
            let (value, text) = if let (Some(i), Some(t)) = (&inc, &tally) {
                let (one, many) = if args.dirs {
                    ("directory", "directories")
                } else {
                    ("file", "files")
                };
                let mut text = format!("{} ({location}, {window})", i.describe(t, one, many));
                if t.new == 0
                    && let Some(n) = &t.newest
                {
                    text = format!("{text}, newest: {n}");
                }
                (t.total as f64, text)
            } else {
                let verb = if count == 1 { "matches" } else { "match" };
                (count as f64, format!("{counted} {verb} {location}"))
            };
            let out = CheckOutput::new(thresholds.evaluate(value), text);
            (out, Some(PerfData::new("count", value, Unit::None)))
        }
        Mode::Dirsize => {
            let total: u64 = entries.iter().map(|e| e.size).sum();
            let state = thresholds.evaluate(total as f64);
            let text = format!(
                "total size {} of {counted} matching {location}",
                format_size(total as f64)
            );
            (
                CheckOutput::new(state, text),
                Some(PerfData::new("size", total as f64, Unit::Bytes)),
            )
        }
        Mode::Age | Mode::Size if entries.is_empty() => {
            let default = if args.newest {
                State::Critical
            } else {
                State::Ok
            };
            let state = args.if_empty.unwrap_or(default);
            (
                CheckOutput::new(state, format!("no {what} match {location}")),
                None,
            )
        }
        Mode::Age => {
            let pick = if args.newest {
                entries.iter().min_by_key(|e| e.age)
            } else {
                entries.iter().max_by_key(|e| e.age)
            };
            let e = pick.context("no entries")?;
            // millisecond precision is plenty and keeps perfdata short
            let secs = (e.age.as_secs_f64() * 1000.0).round() / 1000.0;
            let which = if args.newest { "newest" } else { "oldest" };
            let text = format!(
                "{which} of {counted} is {} old: {}",
                format_duration(e.age),
                e.path.display()
            );
            (
                CheckOutput::new(thresholds.evaluate(secs), text),
                Some(PerfData::new("age", secs, Unit::Seconds)),
            )
        }
        Mode::Size => {
            let e = entries
                .iter()
                .max_by_key(|e| e.size)
                .context("no entries")?;
            let text = format!(
                "largest of {counted} is {}: {}",
                format_size(e.size as f64),
                e.path.display()
            );
            let size = e.size as f64;
            (
                CheckOutput::new(thresholds.evaluate(size), text),
                Some(PerfData::new("size", size, Unit::Bytes)),
            )
        }
    };

    if let Some(p) = value_perf {
        out.perf(p.thresholds(&thresholds).min(0.0));
    }
    if args.mode != Mode::Count {
        out.perf(PerfData::new("count", count as f64, Unit::None).min(0.0));
        if inc.is_some() {
            out.summary = format!("{} ({window})", out.summary);
        }
    }
    if inc.is_some() {
        out.perf(PerfData::new("new", count as f64, Unit::None).min(0.0));
    }
    selection.report_errors(&mut out, &[]);

    if args.list {
        let mut sorted: Vec<_> = entries.iter().collect();
        // oldest first; the most interesting entries are at the top
        sorted.sort_by(|a, b| b.age.cmp(&a.age).then_with(|| a.path.cmp(&b.path)));
        for e in sorted.iter().take(LIST_LIMIT) {
            let size = if need_size {
                format!(", {}", format_size(e.size as f64))
            } else {
                String::new()
            };
            out.line(format!(
                "{} ({} old{size})",
                e.path.display(),
                format_duration(e.age)
            ));
        }
        if count > LIST_LIMIT {
            out.line(format!("... and {} more", count - LIST_LIMIT));
        }
    }
    if let Some(i) = &inc {
        i.save(&state)?;
    }
    Ok(out)
}

/// Incremental mode: keeps the entries whose path did not match in the last run and stores
/// the paths matching now as the new bookmark.
fn only_new<'a>(selection: &'a Selection, state: &mut RunState<Seen>) -> Vec<&'a Entry> {
    let seen: HashSet<u64> = state
        .bookmark
        .take()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let mut now: Vec<u64> = selection
        .entries
        .iter()
        .map(|e| path_hash(&e.path))
        .collect();
    let new = selection
        .entries
        .iter()
        .zip(&now)
        .filter(|(_, h)| !seen.contains(h))
        .map(|(e, _)| e)
        .collect();
    if !selection.errors.is_empty() {
        // entries in an unreadable directory are missing now; without this they would all
        // count as new once it can be read again
        now.extend(seen);
    }
    now.sort_unstable();
    now.dedup();
    state.bookmark = Some(now);
    new
}

fn path_hash(path: &Path) -> u64 {
    fnv1a(path.as_os_str().as_encoded_bytes())
}

/// Selection, mode and thresholds: services that differ in them get separate state files
/// (`--hold` is added by `Incremental`).
fn state_key(a: &Args) -> String {
    [
        format!("{:?}", a.select),
        format!("{:?}", a.mode),
        a.dirs.to_string(),
        a.newest.to_string(),
        a.common.warning.clone().unwrap_or_default(),
        a.common.critical.clone().unwrap_or_default(),
    ]
    .join("\u{1e}")
}
