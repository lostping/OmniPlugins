//! `check_service` – state of Windows services and systemd services on Linux.
//!
//! Replaces the legacy `ServiceCheck` plugin (without the WMI remote mode).
//! On other systems the program only reports UNKNOWN.

mod model;
#[cfg(windows)]
mod scm;
#[cfg(target_os = "linux")]
mod systemd;

use clap::{ArgGroup, Parser};
use omni_core::cli::{self, CommonArgs};
use omni_core::{CheckOutput, MatchMode, Matcher, PerfData, State, Unit};

use model::{Expect, Service, SvcState};

/// Maximum number of services listed in the long output.
const LIST_LIMIT: usize = 200;
/// Maximum number of problem services named in the status line.
const SUMMARY_LIMIT: usize = 5;

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Check the state of services (Windows services, systemd on Linux)",
    group(ArgGroup::new("what").required(true).args(["names", "auto"])),
    after_help = "--name matches the service name or the display name (systemd: the unit name, \
                  also without .service, or the description). With several matches every \
                  service must be in the expected state. Pending or paused services are WARNING, \
                  failed systemd units CRITICAL.\n\
                  Examples (Windows):\n  \
                  check_service --name Spooler\n  \
                  check_service --name 'MSSQL*' --match glob\n  \
                  check_service --auto --exclude gupdate --exclude sppsvc\n  \
                  check_service --name wuauserv --expect stopped\n\
                  Examples (Linux):\n  \
                  check_service --name sshd --name nginx\n  \
                  check_service --auto --exclude qemu-guest-agent"
)]
struct Args {
    /// Service name or display name; repeat for several
    #[arg(short = 'N', long = "name", value_name = "NAME")]
    names: Vec<String>,

    /// Check all automatic services (Windows: start type automatic without trigger start;
    /// systemd: unit file state enabled)
    #[arg(short = 'a', long, conflicts_with = "names")]
    auto: bool,

    /// Skip these services (name or display name); repeat for several
    #[arg(short = 'x', long = "exclude", value_name = "NAME")]
    exclude: Vec<String>,

    /// How --name/--exclude are matched
    #[arg(long = "match", value_name = "MODE", default_value = "exact")]
    match_mode: MatchMode,

    /// Expected state
    #[arg(short = 'e', long, value_enum, default_value_t = Expect::Running)]
    expect: Expect,

    /// List all checked services in the long output, not only problems
    #[arg(short = 'l', long)]
    list: bool,

    #[command(flatten)]
    common: CommonArgs,
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || {
        if args.common.warning.is_some() || args.common.critical.is_some() {
            anyhow::bail!("check_service has no thresholds; -w/-c are not used (see --expect)");
        }
        let (include, exclude) = matchers(&args)?;
        let services = read(&args, &include)?;
        Ok(evaluate(&args, &include, &exclude, &services))
    });
}

#[cfg(windows)]
fn read(args: &Args, include: &[Matcher]) -> anyhow::Result<Vec<Service>> {
    // the start type costs an extra call per service; only fetch it where it is used
    let auto = args.auto;
    scm::read_services(|name, display| {
        auto || include
            .iter()
            .any(|m| m.is_match(name) || m.is_match(display))
    })
}

#[cfg(target_os = "linux")]
fn read(args: &Args, include: &[Matcher]) -> anyhow::Result<Vec<Service>> {
    // exact names are loaded directly too: aliases (sshd → ssh) and instances not loaded yet
    let extra: Vec<String> = if args.match_mode == MatchMode::Exact {
        args.names.iter().map(|n| unit_name(n)).collect()
    } else {
        Vec::new()
    };
    let files = if args.auto {
        systemd::Files::Enabled
    } else if args.match_mode == MatchMode::Exact {
        systemd::Files::None
    } else {
        systemd::Files::All
    };
    systemd::read_services(files, args.auto, &extra, |name, display| {
        include
            .iter()
            .any(|m| model::matches_names(m, name, display))
    })
}

/// Unit name for an exact `--name` (`.service` added if there is no unit suffix).
#[cfg(any(target_os = "linux", test))]
fn unit_name(name: &str) -> String {
    if name.ends_with(".service") {
        name.to_owned()
    } else {
        format!("{name}.service")
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read(_: &Args, _: &[Matcher]) -> anyhow::Result<Vec<Service>> {
    anyhow::bail!("check_service is only supported on Windows and Linux")
}

fn matchers(args: &Args) -> anyhow::Result<(Vec<Matcher>, Vec<Matcher>)> {
    let build = |list: &[String]| {
        list.iter()
            .map(|p| Matcher::new(p, args.match_mode, false))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok((build(&args.names)?, build(&args.exclude)?))
}

#[allow(clippy::cast_precision_loss)]
fn evaluate(args: &Args, include: &[Matcher], exclude: &[Matcher], all: &[Service]) -> CheckOutput {
    let excluded = |s: &Service| exclude.iter().any(|m| model::matches(m, s));
    let mut checked: Vec<&Service> = if args.auto {
        all.iter()
            .filter(|s| model::is_auto(s) && !excluded(s))
            .collect()
    } else {
        all.iter()
            .filter(|s| include.iter().any(|m| model::matches(m, s)) && !excluded(s))
            .collect()
    };
    checked.sort_by_key(|s| s.name.to_lowercase());
    let not_found: Vec<&str> = include
        .iter()
        .filter(|m| !all.iter().any(|s| model::matches(m, s)))
        .map(Matcher::pattern)
        .collect();

    let judged: Vec<(State, &Service)> = checked
        .iter()
        .map(|s| (model::judge(s, args.expect), *s))
        .collect();
    let problems: Vec<&(State, &Service)> =
        judged.iter().filter(|(st, _)| *st != State::Ok).collect();
    let mut state = State::worst_of(judged.iter().map(|(st, _)| *st));
    if !not_found.is_empty() {
        state = state.worst(State::Critical);
    }
    let expect = match args.expect {
        Expect::Running => "running",
        Expect::Stopped => "stopped",
    };

    let mut parts = Vec::new();
    if !not_found.is_empty() {
        parts.push(format!("service not found: {}", not_found.join(", ")));
    }
    if !problems.is_empty() {
        let mut list: Vec<String> = problems
            .iter()
            .take(SUMMARY_LIMIT)
            .map(|(_, s)| format!("{} ({})", s.name, s.state))
            .collect();
        if problems.len() > SUMMARY_LIMIT {
            list.push(format!("… and {} more", problems.len() - SUMMARY_LIMIT));
        }
        parts.push(format!(
            "{} of {} not {expect}: {}",
            problems.len(),
            checked.len(),
            list.join(", ")
        ));
    }
    let what = if args.auto {
        "automatic services"
    } else {
        "services"
    };
    let summary = if parts.is_empty() {
        if checked.is_empty() {
            state = State::Unknown;
            format!("no {what} to check")
        } else {
            ok_summary(args.expect, expect, what, &checked)
        }
    } else {
        parts.join(", ")
    };

    let mut out = CheckOutput::new(state, summary);
    out.perf(PerfData::new("services", checked.len() as f64, Unit::None).min(0.0));
    out.perf(PerfData::new("problems", problems.len() as f64, Unit::None).min(0.0));
    let shown: Vec<&(State, &Service)> = if args.list {
        judged.iter().collect()
    } else {
        problems.clone()
    };
    for (st, s) in shown.iter().take(LIST_LIMIT) {
        out.line(format!(
            "[{st}] {} ({}): {}, start {}",
            s.name, s.display, s.state, s.start
        ));
    }
    out
}

/// Status line when every checked service is OK. Finished, skipped or waiting systemd
/// services are OK without being "running".
fn ok_summary(want: Expect, expect: &str, what: &str, checked: &[&Service]) -> String {
    let exact = |s: &Service| {
        matches!(
            (s.state, want),
            (SvcState::Running, Expect::Running) | (SvcState::Stopped, Expect::Stopped)
        )
    };
    let inactive = checked.iter().filter(|s| !exact(s)).count();
    if let [s] = checked {
        let st = if exact(s) {
            expect.to_owned()
        } else {
            s.state.to_string()
        };
        format!("{} ({}) is {st}", s.name, s.display)
    } else if inactive == 0 {
        format!("all {} {what} are {expect}", checked.len())
    } else if inactive == checked.len() {
        format!("all {} {what} are inactive as intended", checked.len())
    } else {
        format!(
            "all {} {what} ok: {} {expect}, {inactive} inactive as intended",
            checked.len(),
            checked.len() - inactive
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use model::StartType;

    const AUTO: StartType = StartType::Auto {
        delayed: false,
        trigger: false,
    };

    fn svc(name: &str, display: &str, state: SvcState, start: StartType) -> Service {
        Service {
            name: name.into(),
            display: display.into(),
            state,
            start,
        }
    }

    fn sample() -> Vec<Service> {
        vec![
            svc("Spooler", "Druckwarteschlange", SvcState::Running, AUTO),
            svc(
                "W32Time",
                "Windows-Zeitgeber",
                SvcState::Stopped,
                StartType::Manual { trigger: true },
            ),
            svc(
                "MSSQLSERVER",
                "SQL Server (MSSQLSERVER)",
                SvcState::Running,
                AUTO,
            ),
            svc(
                "MSSQL$TEST",
                "SQL Server (TEST)",
                SvcState::StartPending,
                AUTO,
            ),
            svc(
                "gupdate",
                "Google Update",
                SvcState::Stopped,
                StartType::Auto {
                    delayed: true,
                    trigger: false,
                },
            ),
            svc(
                "BITS",
                "Intelligenter Hintergrund",
                SvcState::Stopped,
                StartType::Auto {
                    delayed: true,
                    trigger: true,
                },
            ),
        ]
    }

    fn run(list: &[&str]) -> CheckOutput {
        let mut v = vec!["check_service"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        let (inc, exc) = matchers(&args).unwrap();
        evaluate(&args, &inc, &exc, &sample())
    }

    #[test]
    fn single_running() {
        let out = run(&["--name", "spooler"]);
        assert_eq!(out.state, State::Ok);
        assert_eq!(out.summary, "Spooler (Druckwarteschlange) is running");
        let out = run(&["--name", "Druckwarteschlange"]);
        assert_eq!(out.state, State::Ok, "display name matches too");
    }

    #[test]
    fn exact_is_default() {
        let out = run(&["--name", "MSSQL"]);
        assert_eq!(out.state, State::Critical);
        assert_eq!(out.summary, "service not found: MSSQL");
    }

    #[test]
    fn several_matches_all_must_run() {
        let out = run(&["--name", "MSSQL*", "--match", "glob"]);
        assert_eq!(out.state, State::Warning, "start pending is a warning");
        assert_eq!(
            out.summary,
            "1 of 2 not running: MSSQL$TEST (start pending)"
        );
        assert_eq!(
            out.long_output(),
            ["[WARNING] MSSQL$TEST (SQL Server (TEST)): start pending, start auto"]
        );
    }

    #[test]
    fn expect_stopped() {
        assert_eq!(
            run(&["--name", "W32Time", "--expect", "stopped"]).state,
            State::Ok
        );
        assert_eq!(
            run(&["--name", "Spooler", "--expect", "stopped"]).state,
            State::Critical
        );
    }

    #[test]
    fn auto_mode() {
        let out = run(&["--auto"]);
        assert_eq!(out.state, State::Critical);
        assert_eq!(
            out.summary,
            "2 of 4 not running: gupdate (stopped), MSSQL$TEST (start pending)"
        );
        assert!(
            out.perfdata().contains(&"'services'=4;;;0".to_owned()),
            "trigger-start BITS skipped"
        );
        let out = run(&["--auto", "-x", "gupdate", "-x", "MSSQL$TEST"]);
        assert_eq!(out.state, State::Ok);
        assert_eq!(out.summary, "all 2 automatic services are running");
    }

    #[test]
    fn missing_and_problem_combined() {
        let out = run(&[
            "--name", "Spooler", "--name", "W32Time", "--name", "nope", "-l",
        ]);
        assert_eq!(out.state, State::Critical);
        assert_eq!(
            out.summary,
            "service not found: nope, 1 of 2 not running: W32Time (stopped)"
        );
        assert_eq!(out.long_output().len(), 2, "-l lists all checked services");
    }

    fn unit(name: &str, display: &str, state: SvcState, file_state: &str) -> Service {
        svc(name, display, state, StartType::Unit(file_state.into()))
    }

    fn systemd_sample() -> Vec<Service> {
        vec![
            unit(
                "sshd.service",
                "OpenSSH server daemon",
                SvcState::Running,
                "enabled",
            ),
            unit(
                "nginx.service",
                "nginx web server",
                SvcState::Failed,
                "enabled",
            ),
            unit(
                "sssd.service",
                "System Security Services",
                SvcState::Skipped,
                "enabled",
            ),
            unit(
                "audit-rules.service",
                "Load audit rules",
                SvcState::Finished,
                "enabled",
            ),
            unit("cups.service", "CUPS", SvcState::Idle, "enabled"),
            unit(
                "qemu-guest-agent.service",
                "QEMU guest agent",
                SvcState::Stopped,
                "enabled",
            ),
            unit(
                "dnf-makecache.service",
                "dnf makecache",
                SvcState::Stopped,
                "static",
            ),
            unit(
                "getty@tty1.service",
                "Getty on tty1",
                SvcState::Running,
                "enabled",
            ),
        ]
    }

    fn run_systemd(list: &[&str]) -> CheckOutput {
        let mut v = vec!["check_service"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        let (inc, exc) = matchers(&args).unwrap();
        evaluate(&args, &inc, &exc, &systemd_sample())
    }

    #[test]
    fn systemd_names() {
        let out = run_systemd(&["--name", "sshd"]);
        assert_eq!(out.state, State::Ok);
        assert_eq!(
            out.summary,
            "sshd.service (OpenSSH server daemon) is running"
        );
        assert_eq!(run_systemd(&["--name", "sshd.service"]).state, State::Ok);
        let out = run_systemd(&["--name", "nginx", "--expect", "stopped"]);
        assert_eq!(out.state, State::Critical, "failed is never ok");
        assert_eq!(out.summary, "1 of 1 not stopped: nginx.service (failed)");
        assert_eq!(
            out.long_output(),
            ["[CRITICAL] nginx.service (nginx web server): failed, start enabled"]
        );
        assert_eq!(
            run_systemd(&["--name", "cups"]).summary,
            "cups.service (CUPS) is waiting for activation"
        );
        assert_eq!(unit_name("sshd"), "sshd.service");
        assert_eq!(unit_name("getty@tty2"), "getty@tty2.service");
        assert_eq!(unit_name("sshd.service"), "sshd.service");
    }

    #[test]
    fn systemd_all_inactive() {
        assert_eq!(
            run_systemd(&["--name", "sssd", "--name", "cups"]).summary,
            "all 2 services are inactive as intended"
        );
    }

    #[test]
    fn systemd_auto() {
        let out = run_systemd(&["--auto"]);
        assert_eq!(out.state, State::Critical);
        assert_eq!(
            out.summary,
            "2 of 7 not running: nginx.service (failed), qemu-guest-agent.service (stopped)"
        );
        let out = run_systemd(&["--auto", "-x", "nginx", "-x", "qemu-guest-agent", "-l"]);
        assert_eq!(out.state, State::Ok);
        assert_eq!(
            out.summary,
            "all 5 automatic services ok: 2 running, 3 inactive as intended"
        );
        assert!(
            out.long_output().contains(
                &"[OK] sssd.service (System Security Services): skipped (condition not met), start enabled"
                    .to_owned()
            ),
            "{:?}",
            out.long_output()
        );
    }

    #[test]
    fn name_or_auto_required() {
        assert!(Args::try_parse_from(["check_service"]).is_err());
        assert!(Args::try_parse_from(["check_service", "--auto", "--name", "x"]).is_err());
    }
}
