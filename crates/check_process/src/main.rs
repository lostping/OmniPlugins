//! `check_process` – count running processes and check their memory and CPU usage.
//!
//! Replaces the legacy `ProcessCheck` plugin (without the WMI remote mode).

mod procs;

use clap::{Parser, ValueEnum};
use omni_core::cli::{self, CommonArgs};
use omni_core::units::{format_size, parse_duration, parse_size};
use omni_core::{CheckOutput, MatchMode, Matcher, PerfData, Range, State, Thresholds, Unit};

use procs::{Proc, ProcFilter};

/// Maximum number of processes printed with `--list`.
const LIST_LIMIT: usize = 100;
/// Command lines are cut to this many characters in the list.
const CMD_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Metric {
    /// Number of matching processes; -w/-c are plain numbers
    Count,
    /// Sum of the resident memory of all matching processes; -w/-c are sizes (2GB)
    Memory,
    /// Sum of the CPU usage in percent of the whole machine; -w/-c are percentages
    Cpu,
}

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Count running processes and check their memory and CPU usage",
    after_help = "Without -w/-c and with --metric count at least one process must run (same as -c 1:).\n\
                  --name matches the process name and the executable file name, '.exe' is optional.\n\
                  Examples:\n  \
                  check_process --name sqlservr --match exact\n  \
                  check_process --name java --cmdline app.jar -c 1:1\n  \
                  check_process --name w3wp --metric memory -w 2GB -c 3GB\n  \
                  check_process --name ffmpeg -w 0 -c 2"
)]
struct Args {
    /// Process name or executable file name
    #[arg(short = 'N', long)]
    name: Option<String>,

    /// Full path of the executable
    #[arg(long)]
    path: Option<String>,

    /// Command line (program and arguments)
    #[arg(long)]
    cmdline: Option<String>,

    /// User the process runs as
    #[arg(short = 'u', long)]
    user: Option<String>,

    /// Skip processes whose name, path or command line matches; repeat for several
    #[arg(short = 'x', long = "exclude", value_name = "PATTERN")]
    exclude: Vec<String>,

    /// How the patterns are matched
    #[arg(long = "match", value_name = "MODE", default_value = "substring")]
    match_mode: MatchMode,

    /// Match case-sensitively (default: case-insensitive)
    #[arg(long)]
    case_sensitive: bool,

    /// What -w/-c refer to
    #[arg(short = 'm', long, value_enum, default_value_t = Metric::Count)]
    metric: Metric,

    /// Measuring time for the CPU usage (min. 200ms)
    #[arg(long, value_name = "DURATION", default_value = "500ms")]
    cpu_sample: String,

    /// List the matching processes in the long output (max. 100)
    #[arg(short = 'l', long)]
    list: bool,

    #[command(flatten)]
    common: CommonArgs,
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || {
        let filter = build_filter(&args)?;
        let sample = parse_duration(&args.cpu_sample, "ms")
            .map_err(|e| anyhow::anyhow!("invalid --cpu-sample: {e}"))?;
        let all = procs::read_processes(sample, |p| filter.is_match(p))?;
        check(&args, &filter, &all, std::process::id(), &program_name())
    });
}

fn build_filter(args: &Args) -> anyhow::Result<ProcFilter> {
    let m = |p: &Option<String>| {
        p.as_deref()
            .map(|p| Matcher::new(p, args.match_mode, args.case_sensitive))
            .transpose()
    };
    Ok(ProcFilter {
        name: m(&args.name)?,
        path: m(&args.path)?,
        cmdline: m(&args.cmdline)?,
        user: m(&args.user)?,
        exclude: args
            .exclude
            .iter()
            .map(|p| Matcher::new(p, args.match_mode, args.case_sensitive))
            .collect::<Result<_, _>>()?,
    })
}

fn thresholds(args: &Args) -> anyhow::Result<Thresholds> {
    let t = match args.metric {
        Metric::Count => args.common.thresholds()?,
        Metric::Memory => args
            .common
            .thresholds_with(|v| parse_size(v).map_err(|e| e.to_string()))?,
        Metric::Cpu => args.common.thresholds_with(|v| {
            v.trim_end_matches('%')
                .trim()
                .parse::<f64>()
                .map_err(|e| e.to_string())
        })?,
    };
    if t == Thresholds::default() && args.metric == Metric::Count {
        return Ok(Thresholds::new(None, Some(Range::parse("1:")?)));
    }
    Ok(t)
}

/// Describes the active filters for the summary, e.g. `name 'java' and cmdline 'app.jar'`.
fn describe(args: &Args) -> String {
    let parts: Vec<String> = [
        ("name", &args.name),
        ("path", &args.path),
        ("cmdline", &args.cmdline),
        ("user", &args.user),
    ]
    .iter()
    .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k} '{v}'")))
    .collect();
    if parts.is_empty() {
        "all processes".to_owned()
    } else {
        parts.join(" and ")
    }
}

#[allow(clippy::cast_precision_loss)]
fn check(
    args: &Args,
    filter: &ProcFilter,
    all: &[Proc],
    own_pid: u32,
    program: &str,
) -> anyhow::Result<CheckOutput> {
    let t = thresholds(args)?;
    let skip = procs::self_and_wrappers(all, own_pid, program);
    let mut found: Vec<&Proc> = all
        .iter()
        .filter(|p| !skip.contains(&p.pid) && filter.is_match(p))
        .collect();
    found.sort_by_key(|p| p.pid);

    let count = found.len();
    let memory: u64 = found.iter().map(|p| p.memory).sum();
    // "+ 0.0" turns the -0.0 of an empty sum into 0
    let cpu = (found.iter().map(|p| p.cpu).sum::<f64>() * 100.0).round() / 100.0 + 0.0;
    let value = match args.metric {
        Metric::Count => count as f64,
        Metric::Memory => memory as f64,
        Metric::Cpu => cpu,
    };

    let noun = if count == 1 { "process" } else { "processes" };
    let verb = if count == 1 { "matches" } else { "match" };
    let summary = format!(
        "{count} {noun} {verb} {} ({}, {cpu}% CPU)",
        describe(args),
        format_size(memory as f64)
    );
    let mut out = CheckOutput::new(t.evaluate(value), summary);
    let none = Thresholds::default();
    let pick = |m: Metric| if m == args.metric { &t } else { &none };
    out.perf(
        PerfData::new("count", count as f64, Unit::None)
            .thresholds(pick(Metric::Count))
            .min(0.0),
    );
    out.perf(
        PerfData::new("memory", memory as f64, Unit::Bytes)
            .thresholds(pick(Metric::Memory))
            .min(0.0),
    );
    out.perf(
        PerfData::new("cpu", cpu, Unit::Percent)
            .thresholds(pick(Metric::Cpu))
            .min(0.0)
            .max(100.0),
    );

    if args.list {
        for p in found.iter().take(LIST_LIMIT) {
            let cmd = if p.cmdline.is_empty() {
                p.name.as_str()
            } else {
                p.cmdline.as_str()
            };
            out.line(format!(
                "pid {} [{}] {}: {} ({}, {:.2}% CPU)",
                p.pid,
                p.user.as_deref().unwrap_or("?"),
                p.name,
                cut(cmd),
                format_size(p.memory as f64),
                p.cpu
            ));
        }
        if count > LIST_LIMIT {
            out.line(format!("... and {} more", count - LIST_LIMIT));
        }
    }
    if out.state == State::Ok {
        args.common
            .debug(1, format_args!("{count} of {} processes match", all.len()));
    }
    Ok(out)
}

/// File name of this program without extension (`check_process`), used to recognise wrappers.
fn program_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "check_process".to_owned())
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(CMD_CHARS) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn p(pid: u32, parent: Option<u32>, name: &str, cmd: &str, mem_mb: u64, cpu: f64) -> Proc {
        Proc {
            pid,
            parent,
            name: name.into(),
            exe: None,
            cmdline: cmd.into(),
            user: Some("svc".into()),
            memory: mem_mb * 1_000_000,
            cpu,
        }
    }

    fn sample() -> Vec<Proc> {
        vec![
            p(1, None, "init", "init", 1, 0.0),
            p(10, Some(1), "java", "java -jar app.jar", 500, 10.0),
            p(11, Some(1), "java", "java -jar app.jar --worker", 300, 5.5),
            p(12, Some(1), "java", "java -jar other.jar", 100, 1.0),
            p(
                20,
                Some(1),
                "sh",
                "sh -c check_process --cmdline app.jar",
                1,
                0.0,
            ),
            p(
                21,
                Some(20),
                "check_process",
                "check_process --cmdline app.jar",
                1,
                0.0,
            ),
        ]
    }

    fn run(list: &[&str]) -> CheckOutput {
        let mut v = vec!["check_process"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        let filter = build_filter(&args).unwrap();
        check(&args, &filter, &sample(), 21, "check_process").unwrap()
    }

    #[test]
    fn default_requires_one_process() {
        let out = run(&["--name", "java"]);
        assert_eq!(out.state, State::Ok);
        assert!(
            out.summary
                .starts_with("3 processes match name 'java' (858.31 MiB, 16.5% CPU)"),
            "{}",
            out.summary
        );
        assert!(out.perfdata().contains(&"'count'=3;;1:;0".to_owned()));
        assert_eq!(run(&["--name", "tomcat"]).state, State::Critical);
    }

    #[test]
    fn own_shell_is_not_counted() {
        let out = run(&["--cmdline", "app.jar"]);
        assert!(
            out.summary
                .starts_with("2 processes match cmdline 'app.jar'"),
            "{}",
            out.summary
        );
    }

    #[test]
    fn count_ranges() {
        assert_eq!(run(&["--name", "java", "-c", "1:1"]).state, State::Critical);
        assert_eq!(
            run(&["--name", "java", "-w", "2", "-c", "5"]).state,
            State::Warning
        );
        assert_eq!(
            run(&["--name", "ffmpeg", "-w", "0", "-c", "2"]).state,
            State::Ok
        );
    }

    #[test]
    fn memory_metric() {
        let out = run(&[
            "--name", "java", "--metric", "memory", "-w", "800MB", "-c", "1GB",
        ]);
        assert_eq!(out.state, State::Warning);
        assert!(
            out.perfdata()
                .contains(&"'memory'=900000000B;800000000;1000000000;0".to_owned())
        );
        assert!(
            out.perfdata().contains(&"'count'=3;;;0".to_owned()),
            "no default -c for memory"
        );
    }

    #[test]
    fn cpu_metric() {
        let out = run(&["--name", "java", "--metric", "cpu", "-w", "10%", "-c", "20"]);
        assert_eq!(out.state, State::Warning);
        assert!(
            out.perfdata()
                .contains(&"'cpu'=16.5%;10;20;0;100".to_owned())
        );
    }

    #[test]
    fn list_and_exclude() {
        let out = run(&["--name", "java", "-x", "other", "-l"]);
        assert!(out.summary.starts_with("2 processes"), "{}", out.summary);
        assert_eq!(out.long_output().len(), 2);
        assert!(
            out.long_output()[0]
                .starts_with("pid 10 [svc] java: java -jar app.jar (476.84 MiB, 10.00% CPU)")
        );
    }

    #[test]
    fn no_filter_counts_everything_but_self() {
        let out = run(&[]);
        assert!(
            out.summary.starts_with("4 processes match all processes"),
            "{}",
            out.summary
        );
    }
}
