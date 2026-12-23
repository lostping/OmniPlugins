//! `check_perfcounter` – read Windows performance counters.
//!
//! Replaces the legacy `PerfCounterCheck` plugin (without the WMI remote mode). Counter paths
//! are English by default (`PdhAddEnglishCounter`), so one configuration works on servers in
//! any language. On other systems the program only reports UNKNOWN.

mod model;
#[cfg(windows)]
mod pdh;

use std::collections::BTreeMap;

use clap::Parser;
use omni_core::cli::{self, CommonArgs};
use omni_core::units::parse_duration;
use omni_core::{CheckOutput, PerfData, State, Unit};

use model::{Aggregate, Reduce};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Read Windows performance counters",
    after_help = "Counter paths are English unless --localized is given. Find counters with \
                  'typeperf -q' (localized) or 'typeperf -qx \"\\Object\"'.\n\
                  Wildcard instances are evaluated one by one unless --aggregate is given.\n\
                  Examples:\n  \
                  check_perfcounter --counter '\\Processor(_Total)\\% Processor Time' --samples 5 -w 80 -c 95\n  \
                  check_perfcounter --counter '\\LogicalDisk(*)\\% Free Space' -w 20: -c 10:\n  \
                  check_perfcounter --counter '\\Process(w3wp*)\\Working Set' --aggregate sum -w 2000000000\n  \
                  check_perfcounter --counter '\\Prozessor(_Total)\\Prozessorzeit (%)' --localized"
)]
struct Args {
    /// Counter path; repeat for several (same thresholds for all)
    #[arg(short = 'C', long = "counter", value_name = "PATH", required = true)]
    counters: Vec<String>,

    /// Paths use the localized names of this Windows installation
    #[arg(long)]
    localized: bool,

    /// Number of samples
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=600))]
    samples: u32,

    /// Time between samples
    #[arg(long, value_name = "DURATION", default_value = "1s")]
    interval: String,

    /// How samples are combined
    #[arg(long, value_enum, default_value_t = Reduce::Avg)]
    reduce: Reduce,

    /// How wildcard instances are combined
    #[arg(long, value_enum, default_value_t = Aggregate::None)]
    aggregate: Aggregate,

    /// State if a counter or instance does not exist
    #[arg(long, value_name = "STATE", default_value = "unknown")]
    missing: State,

    /// List every instance value in the long output
    #[arg(short = 'l', long)]
    list: bool,

    #[command(flatten)]
    common: CommonArgs,
}

/// Counter result after reading and reducing.
#[cfg_attr(not(windows), allow(dead_code))] // built only by the Windows reader and the tests
#[derive(Debug, Clone, PartialEq)]
enum Measured {
    /// Instance → reduced value.
    Values(BTreeMap<String, f64>),
    Missing(String),
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || {
        let interval = parse_duration(&args.interval, "s")?;
        let measured = measure(&args, interval)?;
        evaluate(&args, &measured)
    });
}

#[cfg(windows)]
fn measure(args: &Args, interval: std::time::Duration) -> anyhow::Result<Vec<Measured>> {
    let readings = pdh::read(&args.counters, args.localized, args.samples, interval)?;
    Ok(readings
        .into_iter()
        .map(|r| match r {
            pdh::Reading::Missing(why) => Measured::Missing(why),
            pdh::Reading::Values(map) => Measured::Values(
                map.into_iter()
                    .filter_map(|(k, v)| model::reduce(&v, args.reduce).map(|x| (k, x)))
                    .collect(),
            ),
        })
        .collect())
}

#[cfg(not(windows))]
fn measure(_: &Args, _: std::time::Duration) -> anyhow::Result<Vec<Measured>> {
    anyhow::bail!("check_perfcounter is only supported on Windows")
}

fn evaluate(args: &Args, measured: &[Measured]) -> anyhow::Result<CheckOutput> {
    let t = args.common.thresholds()?;
    // (state, label, value) per evaluated item
    let mut items: Vec<(State, String, f64)> = Vec::new();
    let mut missing: Vec<String> = Vec::new();

    for (path, m) in args.counters.iter().zip(measured) {
        match m {
            Measured::Missing(why) => missing.push(format!("{path}: {why}")),
            Measured::Values(values) => {
                if let Some(v) = model::aggregate(values, args.aggregate) {
                    let label = format!("{path} ({:?})", args.aggregate).to_lowercase();
                    items.push((t.evaluate(v), label.replace(&path.to_lowercase(), path), v));
                } else {
                    for (instance, v) in values {
                        items.push((t.evaluate(*v), model::instance_label(path, instance), *v));
                    }
                }
            }
        }
    }

    let mut state = State::worst_of(items.iter().map(|(s, _, _)| *s));
    if !missing.is_empty() {
        state = state.worst(args.missing);
    }
    let mut problems: Vec<&(State, String, f64)> =
        items.iter().filter(|(s, _, _)| *s != State::Ok).collect();
    problems.sort_by_key(|(s, _, _)| std::cmp::Reverse(s.severity()));

    let mut parts: Vec<String> = Vec::new();
    if !missing.is_empty() {
        parts.push(format!("missing: {}", missing.join(", ")));
    }
    let shown: Vec<&(State, String, f64)> = if problems.is_empty() {
        items.iter().take(3).collect()
    } else {
        problems.iter().take(5).copied().collect()
    };
    parts.extend(
        shown
            .iter()
            .map(|(_, l, v)| format!("{l} = {}", model::round(*v))),
    );
    let hidden = if problems.is_empty() {
        items.len()
    } else {
        problems.len()
    }
    .saturating_sub(shown.len());
    if hidden > 0 {
        parts.push(format!("… and {hidden} more"));
    }

    let mut out = CheckOutput::new(state, parts.join(", "));
    for (_, label, v) in &items {
        out.perf(PerfData::new(label.as_str(), model::round(*v), Unit::None).thresholds(&t));
    }
    if args.list {
        for (s, l, v) in &items {
            out.line(format!("[{s}] {l} = {}", model::round(*v)));
        }
    }
    for m in &missing {
        out.line(format!("[MISSING] {m}"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn run(list: &[&str], measured: &[Measured]) -> CheckOutput {
        let mut v = vec!["check_perfcounter"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        evaluate(&args, measured).unwrap()
    }

    fn single(v: f64) -> Measured {
        Measured::Values(BTreeMap::from([(String::new(), v)]))
    }

    fn disks() -> Measured {
        Measured::Values(BTreeMap::from([
            ("C:".to_owned(), 35.5),
            ("D:".to_owned(), 8.25),
            ("_Total".to_owned(), 20.0),
        ]))
    }

    const CPU: &str = r"\Processor(_Total)\% Processor Time";
    const FREE: &str = r"\LogicalDisk(*)\% Free Space";

    #[test]
    fn single_counter() {
        let out = run(&["-C", CPU, "-w", "80", "-c", "95"], &[single(12.345_67)]);
        assert_eq!(out.state, State::Ok);
        assert_eq!(
            out.summary,
            r"\Processor(_Total)\% Processor Time = 12.3457"
        );
        assert_eq!(
            out.perfdata(),
            [r"'\Processor(_Total)\% Processor Time'=12.3457;80;95"]
        );
        assert_eq!(
            run(&["-C", CPU, "-w", "80", "-c", "95"], &[single(96.0)]).state,
            State::Critical
        );
    }

    #[test]
    fn wildcard_instances_one_by_one() {
        let out = run(&["-C", FREE, "-w", "20:", "-c", "10:"], &[disks()]);
        assert_eq!(out.state, State::Critical);
        assert_eq!(out.summary, r"\LogicalDisk(D:)\% Free Space = 8.25");
        assert_eq!(out.perfdata().len(), 3);
        assert!(
            out.perfdata()
                .contains(&r"'\LogicalDisk(C:)\% Free Space'=35.5;20:;10:".to_owned())
        );
    }

    #[test]
    fn wildcard_aggregated() {
        let out = run(&["-C", FREE, "--aggregate", "min", "-c", "10:"], &[disks()]);
        assert_eq!(out.state, State::Critical);
        assert_eq!(out.summary, r"\LogicalDisk(*)\% Free Space (min) = 8.25");
    }

    #[test]
    fn missing_counter() {
        let m = [single(1.0), Measured::Missing("counter not found".into())];
        let out = run(&["-C", CPU, "-C", r"\Nope\X"], &m);
        assert_eq!(out.state, State::Unknown);
        assert!(
            out.summary
                .starts_with(r"missing: \Nope\X: counter not found, "),
            "{}",
            out.summary
        );
        let out = run(&["-C", CPU, "-C", r"\Nope\X", "--missing", "ok"], &m);
        assert_eq!(out.state, State::Ok);
        let out = run(
            &[
                "-C",
                r"\MSSQL$X:General Statistics\User Connections",
                "--missing",
                "critical",
            ],
            &m[1..],
        );
        assert_eq!(out.state, State::Critical);
    }

    #[test]
    fn options() {
        assert!(
            Args::try_parse_from(["c"]).is_err(),
            "--counter is required"
        );
        assert!(Args::try_parse_from(["c", "-C", "x", "--samples", "0"]).is_err());
        assert!(Args::try_parse_from(["c", "-C", "x", "--reduce", "mode"]).is_err());
    }
}
