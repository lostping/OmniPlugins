//! `check_filecontent` – search files for text and count the matching lines.
//!
//! Replaces the legacy `FileContentCheck` plugin.

mod search;

use std::collections::BTreeMap;
use std::path::Path;

use clap::Parser;
use omni_core::cli::{self, CommonArgs};
use omni_core::files::{SelectArgs, SelectOptions, Selected};
use omni_core::incremental::{Incremental, IncrementalArgs, RunState, now_epoch};
use omni_core::{CheckOutput, MatchMode, Matcher, PerfData, Range, Thresholds, Unit};

use search::{Encoding, FilePos, Search, search_file};

/// Bookmark of the incremental mode: position per file path.
type Marks = BTreeMap<String, FilePos>;

/// Maximum number of matching lines shown in the long output.
const SHOW_LIMIT: usize = 100;
/// Matching lines are cut to this many characters in the output.
const LINE_CHARS: usize = 200;

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Search files for text and count the matching lines",
    after_help = "Without -w/-c every matching line is CRITICAL (same as -c 0).\n\
                  Placeholders in --path and --name: {yyyy} {MM} {dd} {KW} ... (see check_file --help).\n\
                  Examples:\n  \
                  check_filecontent -p 'D:\\app\\logs' -n '*.log' --newer-than 1d -T 'Fatal error'\n  \
                  check_filecontent -p /var/log/app -n 'job_{yyyy-MM-dd}.log' --text 'completed successfully' -c 1:\n  \
                  check_filecontent -p /data/in -n '*.csv' --regex --text '^ERR;\\d+' -w 0 -c 10\n  \
                  check_filecontent -p /var/log/app -n '*.log' -T 'Fatal error' --incremental --hold 1h"
)]
struct Args {
    #[command(flatten)]
    select: SelectArgs,

    /// Text to search for; repeat for several (a line matches if it contains any of them)
    #[arg(short = 'T', long = "text", value_name = "TEXT", required = true)]
    texts: Vec<String>,

    /// Treat the texts as regular expressions
    #[arg(long)]
    regex: bool,

    /// Match the texts case-sensitively (default: case-insensitive)
    #[arg(long)]
    match_case: bool,

    /// Text encoding of the files
    #[arg(long, value_enum, default_value_t = Encoding::Auto)]
    encoding: Encoding,

    #[command(flatten)]
    incremental: IncrementalArgs,

    #[command(flatten)]
    common: CommonArgs,
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || check(&args));
}

#[allow(clippy::cast_precision_loss)]
fn check(args: &Args) -> anyhow::Result<CheckOutput> {
    let mut thresholds = args.common.thresholds()?;
    if thresholds == Thresholds::default() {
        // legacy behaviour: any match is critical
        thresholds.critical = Some(Range::parse("0")?);
    }
    let mode = if args.regex {
        MatchMode::Regex
    } else {
        MatchMode::Substring
    };
    let matchers = args
        .texts
        .iter()
        .map(|t| Matcher::new(t, mode, args.match_case))
        .collect::<Result<Vec<_>, _>>()?;

    let inc = Incremental::new(&args.incremental, "check_filecontent", &state_key(args))?;
    if let Some(i) = &inc {
        args.common
            .debug(1, format_args!("state file {}", i.path().display()));
    }
    let mut state: RunState<Marks> = inc.as_ref().map(Incremental::load).unwrap_or_default();
    let first = state.bookmark.is_none();
    let mut marks = state.bookmark.take().unwrap_or_default();

    let selection = match args.select.select(SelectOptions::default())? {
        Selected::Missing(out) => return Ok(out),
        Selected::Found(s) => s,
    };

    let Totals {
        lines,
        files_hit,
        shown,
        read_errors,
    } = search_all(
        args,
        &matchers,
        &selection.entries,
        inc.is_some().then_some(&mut marks),
    );

    let searched = selection.entries.len();
    let texts = args
        .texts
        .iter()
        .map(|t| format!("'{t}'"))
        .collect::<Vec<_>>()
        .join(" or ");
    let place = format!(
        "{texts} in {}{}{}",
        selection.root.display(),
        std::path::MAIN_SEPARATOR,
        selection.name,
    );
    let files = if searched == 1 { "file" } else { "files" };
    let (value, summary) = match &inc {
        None => {
            let noun = if lines == 1 { "line" } else { "lines" };
            let summary =
                format!("{lines} matching {noun} in {files_hit} of {searched} {files} ({place})");
            (lines as u64, summary)
        }
        Some(i) => {
            // files that are gone need no bookmark any more
            marks.retain(|p, _| Path::new(p).exists());
            state.bookmark = Some(std::mem::take(&mut marks));
            let tally = state.tally(now_epoch(), i.hold(), lines as u64, shown.last().cloned());
            let window = if first { "first run" } else { "since last run" };
            let mut summary = format!(
                "{} in {files_hit} of {searched} {files} ({place}, {window})",
                i.describe(&tally, "line", "lines")
            );
            if tally.new == 0
                && let Some(n) = &tally.newest
            {
                summary = format!("{summary}, newest: {n}");
            }
            (tally.total, summary)
        }
    };
    let mut out = CheckOutput::new(thresholds.evaluate(value as f64), summary);
    out.perf(
        PerfData::new("lines", value as f64, Unit::None)
            .thresholds(&thresholds)
            .min(0.0),
    );
    if inc.is_some() {
        out.perf(PerfData::new("new", lines as f64, Unit::None).min(0.0));
    }
    out.perf(PerfData::new("files_matched", f64::from(files_hit), Unit::None).min(0.0));
    out.perf(PerfData::new("files_searched", searched as f64, Unit::None).min(0.0));
    selection.report_errors(&mut out, &read_errors);

    for line in &shown {
        out.line(line);
    }
    if lines > shown.len() {
        out.line(format!(
            "... and {} more matching lines",
            lines - shown.len()
        ));
    }
    if let Some(i) = &inc {
        i.save(&state)?;
    }
    Ok(out)
}

/// Matches over all selected files.
#[derive(Debug, Default)]
struct Totals {
    lines: usize,
    files_hit: u32,
    /// `path:line: text`, at most `SHOW_LIMIT`
    shown: Vec<String>,
    read_errors: Vec<String>,
}

/// Searches every file; with `marks` (incremental mode) from its bookmark on, updating it.
/// A file that cannot be read keeps its old bookmark.
fn search_all(
    args: &Args,
    matchers: &[Matcher],
    entries: &[omni_core::files::Entry],
    mut marks: Option<&mut Marks>,
) -> Totals {
    let mut t = Totals::default();
    for entry in entries {
        args.common
            .debug(2, format_args!("searching {}", entry.path.display()));
        let key = entry.path.to_string_lossy().into_owned();
        let prev = marks.as_ref().and_then(|m| m.get(&key).cloned());
        let how = Search {
            matchers,
            encoding: args.encoding,
            keep: SHOW_LIMIT - t.shown.len(),
            resume: prev.as_ref(),
            complete_lines_only: marks.is_some(),
        };
        match search_file(&entry.path, how) {
            Ok(r) => {
                if let Some(m) = marks.as_mut() {
                    m.insert(key, r.end.clone());
                }
                if r.count > 0 {
                    t.files_hit += 1;
                    t.lines += r.count;
                }
                for hit in r.hits {
                    t.shown.push(format!(
                        "{}:{}: {}",
                        entry.path.display(),
                        hit.line,
                        cut(&hit.text)
                    ));
                }
            }
            Err(e) => t.read_errors.push(format!("{}: {e}", entry.path.display())),
        }
    }
    t
}

/// File selection, texts and thresholds: services that differ in them get separate state
/// files (`--hold` is added by `Incremental`).
fn state_key(a: &Args) -> String {
    [
        format!("{:?}", a.select),
        a.texts.join("\u{1f}"),
        a.regex.to_string(),
        a.match_case.to_string(),
        format!("{:?}", a.encoding),
        a.common.warning.clone().unwrap_or_default(),
        a.common.critical.clone().unwrap_or_default(),
    ]
    .join("\u{1e}")
}

/// Shortens a line to `LINE_CHARS` characters.
fn cut(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(LINE_CHARS) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_owned(),
    }
}
