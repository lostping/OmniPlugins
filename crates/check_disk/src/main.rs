//! `check_disk` – used or free space of local disks.
//!
//! Replaces the legacy `DiskCheck` plugin (without the WMI remote mode).

mod disks;

use clap::Parser;
use omni_core::cli::{self, CommonArgs};
use omni_core::units::{format_size, parse_size};
use omni_core::{CheckOutput, MatchMode, PerfData, State, Thresholds, Unit};

use disks::{Disk, DiskPattern};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Check used or free space of local disks",
    after_help = "Thresholds ending in % are percentages, otherwise sizes (50GB, 2TiB).\n\
                  Without --disk all local filesystems are checked (no pseudo, network or removable ones).\n\
                  Examples:\n  \
                  check_disk -w 80% -c 90%\n  \
                  check_disk --disk C: --disk D: -w 85% -c 95%\n  \
                  check_disk --disk /var --free -w 20GB: -c 5GB:"
)]
struct Args {
    /// Disk to check: mount point or drive letter (C:, /var); repeat for several
    #[arg(short = 'd', long = "disk", value_name = "DISK")]
    disks: Vec<String>,

    /// Skip these disks; repeat for several
    #[arg(short = 'x', long = "exclude", value_name = "DISK")]
    exclude: Vec<String>,

    /// How --disk/--exclude are matched against mount points
    #[arg(long = "match", value_name = "MODE", default_value = "exact")]
    match_mode: MatchMode,

    /// Only filesystems of these types (comma separated, e.g. ext4,xfs)
    #[arg(long, value_name = "TYPES", value_delimiter = ',')]
    fs_type: Vec<String>,

    /// Without --disk: include all filesystems (pseudo, network, removable)
    #[arg(long)]
    all_fs: bool,

    /// Thresholds refer to free instead of used space (e.g. -w 20%: -c 10%:)
    #[arg(long)]
    free: bool,

    #[command(flatten)]
    common: CommonArgs,
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || check(&args, &disks::read_disks()?));
}

/// Unit of the thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Percent,
    Bytes,
}

/// Parses -w/-c; all bounds must be percentages or all sizes.
fn thresholds(common: &CommonArgs) -> anyhow::Result<(Thresholds, Kind)> {
    let given = [common.warning.as_deref(), common.critical.as_deref()];
    let has_pct = given.iter().flatten().any(|s| s.contains('%'));
    if !has_pct {
        let t = common.thresholds_with(|v| parse_size(v).map_err(|e| e.to_string()))?;
        return Ok((t, Kind::Bytes));
    }
    let pct = |v: &str| -> Result<f64, String> {
        let n = v
            .strip_suffix('%')
            .ok_or_else(|| format!("'{v}' must also be a percentage (do not mix % and sizes)"))?
            .trim()
            .parse::<f64>()
            .map_err(|e| e.to_string())?;
        if (0.0..=100.0).contains(&n) {
            Ok(n)
        } else {
            Err("must be between 0% and 100%".into())
        }
    };
    Ok((common.thresholds_with(pct)?, Kind::Percent))
}

/// Result for one disk.
struct DiskResult {
    state: State,
    short: String,
    detail: String,
    perf: Vec<PerfData>,
}

#[allow(clippy::cast_precision_loss)]
fn evaluate(d: &Disk, t: &Thresholds, kind: Kind, free: bool) -> DiskResult {
    let total = d.total as f64;
    let (bytes, label) = if free {
        (d.available as f64, "free")
    } else {
        (d.used as f64, "used")
    };
    // like df: percent of the space usable by normal users (without root-reserved blocks)
    let pct = if d.total == 0 || d.usable() == 0 {
        f64::NAN
    } else {
        (bytes / d.usable() as f64 * 10_000.0).round() / 100.0
    };
    let value = match kind {
        Kind::Percent => pct,
        Kind::Bytes => bytes,
    };
    let state = if d.total == 0 {
        State::Unknown
    } else {
        t.evaluate(value)
    };

    let none = Thresholds::default();
    let (t_bytes, t_pct) = match kind {
        Kind::Bytes => (t, &none),
        Kind::Percent => (&none, t),
    };
    let perf = vec![
        PerfData::new(format!("{} {label}", d.mount), bytes, Unit::Bytes)
            .thresholds(t_bytes)
            .min(0.0)
            .max(total),
        PerfData::new(format!("{} {label}_pct", d.mount), pct, Unit::Percent)
            .thresholds(t_pct)
            .min(0.0)
            .max(100.0),
    ];
    let short = if d.total == 0 {
        format!("{} has size 0", d.mount)
    } else {
        format!("{} {pct}% {label}", d.mount)
    };
    let detail = format!(
        "{state}: {} ({}): {} used, {} free of {} ({}% {label})",
        d.mount,
        d.fs,
        format_size(d.used as f64),
        format_size(d.available as f64),
        format_size(total),
        if pct.is_nan() {
            "-".to_owned()
        } else {
            pct.to_string()
        },
    );
    DiskResult {
        state,
        short,
        detail,
        perf,
    }
}

fn check(args: &Args, all: &[Disk]) -> anyhow::Result<CheckOutput> {
    let (t, kind) = thresholds(&args.common)?;
    let include = args
        .disks
        .iter()
        .map(|p| DiskPattern::new(p, args.match_mode))
        .collect::<Result<Vec<_>, _>>()?;
    let exclude = args
        .exclude
        .iter()
        .map(|p| DiskPattern::new(p, args.match_mode))
        .collect::<Result<Vec<_>, _>>()?;

    let sel = disks::select(all, &include, &exclude, &args.fs_type, args.all_fs);
    for d in all {
        args.common.debug(
            2,
            format_args!("found {} ({}, {} bytes)", d.mount, d.fs, d.total),
        );
    }

    let mut results: Vec<DiskResult> = sel
        .disks
        .iter()
        .map(|d| evaluate(d, &t, kind, args.free))
        .collect();
    // worst first, so the summary starts with the problems
    results.sort_by_key(|r| std::cmp::Reverse(r.state.severity()));

    let mut state = State::worst_of(results.iter().map(|r| r.state));
    let mut parts: Vec<String> = Vec::new();
    if !sel.not_found.is_empty() {
        state = state.worst(State::Critical);
        parts.push(format!("disk not found: {}", sel.not_found.join(", ")));
    }
    if results.is_empty() && sel.not_found.is_empty() {
        return Ok(CheckOutput::unknown("no disks match the selection"));
    }
    parts.extend(results.iter().map(|r| r.short.clone()));

    let mut out = CheckOutput::new(state, parts.join(", "));
    for r in &results {
        for p in &r.perf {
            out.perf(p);
        }
        out.line(&r.detail);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const GB: u64 = 1_000_000_000;

    fn disk(mount: &str, total_gb: u64, avail_gb: u64) -> Disk {
        Disk {
            mount: mount.into(),
            fs: "ext4".into(),
            total: total_gb * GB,
            used: (total_gb - avail_gb) * GB,
            available: avail_gb * GB,
            removable: false,
        }
    }

    fn run(list: &[&str], all: &[Disk]) -> CheckOutput {
        let mut v = vec!["check_disk"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        check(&args, all).unwrap()
    }

    fn sample() -> Vec<Disk> {
        vec![
            disk("/", 100, 50),
            disk("/var", 100, 8),
            disk("/data", 1000, 30),
        ]
    }

    #[test]
    fn percent_used() {
        let out = run(&["-w", "80%", "-c", "95%"], &sample());
        assert_eq!(out.state, State::Critical);
        assert!(
            out.summary
                .starts_with("/data 97% used, /var 92% used, / 50% used"),
            "{}",
            out.summary
        );
        assert!(
            out.perfdata()
                .contains(&"'/var used'=92000000000B;;;0;100000000000".to_owned())
        );
        assert!(
            out.perfdata()
                .contains(&"'/var used_pct'=92%;80;95;0;100".to_owned())
        );
        assert_eq!(out.long_output().len(), 3);
    }

    #[test]
    fn percent_free() {
        let out = run(&["--free", "-w", "10%:", "-c", "5%:"], &sample());
        assert_eq!(out.state, State::Critical);
        assert!(
            out.summary.starts_with("/data 3% free, /var 8% free"),
            "{}",
            out.summary
        );
    }

    #[test]
    fn size_thresholds() {
        let out = run(
            &["--disk", "/var", "--free", "-w", "10GB:", "-c", "5GB:"],
            &sample(),
        );
        assert_eq!(out.state, State::Warning);
        assert!(out.perfdata().contains(
            &"'/var free'=8000000000B;10000000000:;5000000000:;0;100000000000".to_owned()
        ));
        assert!(
            out.perfdata()
                .contains(&"'/var free_pct'=8%;;;0;100".to_owned())
        );
    }

    #[test]
    fn boundaries_do_not_alert() {
        let out = run(&["--disk", "/", "-w", "50%", "-c", "60%"], &sample());
        assert_eq!(out.state, State::Ok);
    }

    #[test]
    fn missing_disk_is_critical() {
        let out = run(
            &["--disk", "/", "--disk", "/backup", "-w", "80%"],
            &sample(),
        );
        assert_eq!(out.state, State::Critical);
        assert!(
            out.summary
                .starts_with("disk not found: /backup, / 50% used"),
            "{}",
            out.summary
        );
    }

    #[test]
    fn nothing_selected_is_unknown() {
        let out = run(&["--fs-type", "zfs"], &sample());
        assert_eq!(out.state, State::Unknown);
    }

    #[test]
    fn zero_size_disk_is_unknown() {
        let out = run(&["--disk", "/empty"], &[disk("/empty", 0, 0)]);
        assert_eq!(out.state, State::Unknown);
        assert!(out.summary.contains("has size 0"));
    }

    #[test]
    fn mixed_or_invalid_thresholds() {
        for (w, c) in [("80%", "50GB"), ("120%", "90%"), ("80", "90%")] {
            let args = Args::try_parse_from(["check_disk", "-w", w, "-c", c]).unwrap();
            assert!(check(&args, &sample()).is_err(), "{w} {c}");
        }
    }
}
