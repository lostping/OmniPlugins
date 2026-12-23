//! `check_cluster` – evaluate the state of one service on several hosts via the Icinga2 API.
//!
//! Replaces the legacy `ClusterCheck`, which ran sub-checks remotely on every host. Here the
//! states come from the services Icinga already checks; `-w`/`-c` are ranges on the number
//! of services in hard state OK.

mod api;

use std::path::PathBuf;

use anyhow::Context;
use clap::{ArgGroup, Parser};
use omni_core::cli::{self, CommonArgs};
use omni_core::units::parse_duration;
use omni_core::{CheckOutput, PerfData, Range, State, Thresholds, Unit};

use api::{Connection, Selection, Service};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Evaluate the state of one service on several hosts via the Icinga2 API",
    group(ArgGroup::new("members").required(true).args(["hosts", "hostgroup"])),
    after_help = "-w/-c are ranges on the number of services in hard state OK; without them at \
                  least one must be OK (-c 1:).\n\
                  Use the FQDN of the Icinga node in --api-url, it must match the API certificate.\n\
                  Examples:\n  \
                  check_cluster --api-url https://master.example.com:5665 --ca /var/lib/icinga2/certs/ca.crt \\\n    \
                  --service apache2 --host web1,web2,web3 -w 3: -c 2:\n  \
                  ICINGA_API_PASSWORD=secret check_cluster --api-user monitor --service mssql --hostgroup sql-cluster"
)]
struct Args {
    /// Base URL of the Icinga2 API
    #[arg(long, env = "ICINGA_API_URL", default_value = "https://localhost:5665")]
    api_url: String,

    /// API user (`ApiUser` object with permission `objects/query/Service`)
    #[arg(long, env = "ICINGA_API_USER")]
    api_user: String,

    /// API password; better pass it via the environment variable or --api-password-file
    #[arg(long, env = "ICINGA_API_PASSWORD", hide_env_values = true)]
    api_password: Option<String>,

    /// File with the API password (first line); takes precedence over --api-password
    #[arg(long, value_name = "FILE")]
    api_password_file: Option<PathBuf>,

    /// CA certificate (PEM) to verify the API certificate, usually the Icinga CA
    #[arg(long, value_name = "FILE")]
    ca: Option<String>,

    /// Do not verify the API certificate (only for tests)
    #[arg(long)]
    insecure: bool,

    /// Permit an http:// URL; the password is then sent unencrypted (only for tests)
    #[arg(long)]
    allow_http: bool,

    /// Name of the service object (as in Icinga, e.g. "apache2")
    #[arg(short = 's', long)]
    service: String,

    /// Cluster members; comma separated or repeated
    #[arg(short = 'H', long = "host", value_name = "HOST", value_delimiter = ',')]
    hosts: Vec<String>,

    /// Use all hosts of this host group as cluster members
    #[arg(short = 'g', long)]
    hostgroup: Option<String>,

    #[command(flatten)]
    common: CommonArgs,
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || {
        let timeout = parse_duration(&args.common.timeout, "s")?;
        let password = password(&args)?;
        let conn = Connection {
            url: &args.api_url,
            user: &args.api_user,
            password: &password,
            ca: args.ca.as_deref(),
            insecure: args.insecure,
            allow_http: args.allow_http,
            timeout,
        };
        let sel = match &args.hostgroup {
            Some(g) => Selection::HostGroup {
                service: &args.service,
                group: g,
            },
            None => Selection::Hosts {
                service: &args.service,
                hosts: &args.hosts,
            },
        };
        let services = api::fetch(&conn, &sel)?;
        evaluate(&args, &services)
    });
}

/// The API password from `--api-password-file`, else from the option or the environment.
fn password(args: &Args) -> anyhow::Result<String> {
    if let Some(path) = &args.api_password_file {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read --api-password-file '{}'", path.display()))?;
        let first = text.lines().next().unwrap_or_default();
        if first.is_empty() {
            anyhow::bail!(
                "--api-password-file '{}' has an empty first line",
                path.display()
            );
        }
        return Ok(first.to_owned());
    }
    args.api_password
        .clone()
        .filter(|p| !p.is_empty())
        .context("no API password: set ICINGA_API_PASSWORD or use --api-password-file")
}

fn hard_state(s: &Service) -> State {
    if s.last_check_result.is_none() {
        return State::Unknown; // pending, never checked
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    State::from_exit_code(s.last_hard_state as i32)
}

#[allow(clippy::cast_precision_loss)]
fn evaluate(args: &Args, services: &[Service]) -> anyhow::Result<CheckOutput> {
    let mut t = args.common.thresholds()?;
    if t == Thresholds::default() {
        t.critical = Some(Range::parse("1:")?);
    }
    let members = match &args.hostgroup {
        Some(g) => format!("host group '{g}'"),
        None => args.hosts.join(", "),
    };
    if services.is_empty() {
        return Ok(CheckOutput::unknown(format!(
            "no service '{}' found on {members}",
            args.service
        )));
    }

    let mut sorted: Vec<&Service> = services.iter().collect();
    sorted.sort_by(|a, b| a.host_name.cmp(&b.host_name));
    let mut counts = [0usize; 4];
    for s in &sorted {
        let state = hard_state(s);
        counts[State::ALL.iter().position(|x| *x == state).unwrap_or(3)] += 1;
    }
    let missing: Vec<&String> = args
        .hosts
        .iter()
        .filter(|h| !services.iter().any(|s| s.host_name.eq_ignore_ascii_case(h)))
        .collect();
    let total = sorted.len() + missing.len();
    let ok = counts[0];

    let problems: Vec<String> = [
        (counts[2], "critical"),
        (counts[1], "warning"),
        (counts[3], "unknown"),
        (missing.len(), "not found"),
    ]
    .iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, what)| format!("{n} {what}"))
    .collect();
    let mut summary = format!("{ok} of {total} '{}' services OK", args.service);
    if !problems.is_empty() {
        summary = format!("{summary} ({})", problems.join(", "));
    }

    let mut out = CheckOutput::new(t.evaluate(ok as f64), summary);
    let max = total as f64;
    out.perf(
        PerfData::new("ok", ok as f64, Unit::None)
            .thresholds(&t)
            .min(0.0)
            .max(max),
    );
    for (i, label) in [(1, "warning"), (2, "critical"), (3, "unknown")] {
        out.perf(
            PerfData::new(label, counts[i] as f64, Unit::None)
                .min(0.0)
                .max(max),
        );
    }

    for s in &sorted {
        let mut flags = Vec::new();
        if s.last_check_result.is_none() {
            flags.push("pending");
        }
        if s.downtime_depth > 0.0 {
            flags.push("in downtime");
        }
        if s.acknowledgement > 0.0 {
            flags.push("acknowledged");
        }
        let output = s
            .last_check_result
            .as_ref()
            .and_then(|r| r.output.lines().next())
            .unwrap_or_default();
        let flags = if flags.is_empty() {
            String::new()
        } else {
            format!(" ({})", flags.join(", "))
        };
        out.line(format!(
            "[{}] {}!{}{flags}: {output}",
            hard_state(s),
            s.host_name,
            s.name
        ));
    }
    for h in missing {
        out.line(format!("[MISSING] {h}!{}: service not found", args.service));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use api::CheckResult;

    fn svc(host: &str, state: f64, output: &str) -> Service {
        Service {
            host_name: host.into(),
            name: "apache".into(),
            display_name: String::new(),
            last_hard_state: state,
            downtime_depth: 0.0,
            acknowledgement: 0.0,
            last_check_result: Some(CheckResult {
                output: output.into(),
            }),
        }
    }

    fn args(extra: &[&str]) -> Args {
        let mut v = vec![
            "check_cluster",
            "--api-user",
            "u",
            "--api-password",
            "p",
            "-s",
            "apache",
        ];
        v.extend_from_slice(extra);
        Args::try_parse_from(v).unwrap()
    }

    fn three() -> Vec<Service> {
        vec![
            svc("web2", 2.0, "down\nmore"),
            svc("web1", 0.0, "up"),
            svc("web3", 0.0, "up"),
        ]
    }

    #[test]
    fn default_needs_one_ok() {
        let out = evaluate(&args(&["-H", "web1,web2,web3"]), &three()).unwrap();
        assert_eq!(out.state, State::Ok);
        assert_eq!(out.summary, "2 of 3 'apache' services OK (1 critical)");
        assert_eq!(
            out.perfdata(),
            [
                "'ok'=2;;1:;0;3",
                "'warning'=0;;;0;3",
                "'critical'=1;;;0;3",
                "'unknown'=0;;;0;3"
            ]
        );
        assert_eq!(out.long_output()[0], "[OK] web1!apache: up");
        assert_eq!(out.long_output()[1], "[CRITICAL] web2!apache: down");

        let all_down = vec![svc("web1", 2.0, ""), svc("web2", 3.0, "")];
        let out = evaluate(&args(&["-H", "web1,web2"]), &all_down).unwrap();
        assert_eq!(out.state, State::Critical);
    }

    #[test]
    fn ranges_on_ok_count() {
        let out = evaluate(
            &args(&["-H", "web1,web2,web3", "-w", "3:", "-c", "2:"]),
            &three(),
        )
        .unwrap();
        assert_eq!(out.state, State::Warning);
        let out = evaluate(
            &args(&["-H", "web1,web2,web3", "-w", "3:", "-c", "3:"]),
            &three(),
        )
        .unwrap();
        assert_eq!(out.state, State::Critical);
    }

    #[test]
    fn missing_hosts_and_pending() {
        let mut s = three();
        s[2].last_check_result = None;
        s[1].downtime_depth = 1.0;
        s[1].acknowledgement = 1.0;
        let out = evaluate(&args(&["-H", "web1,web2,web3,web4"]), &s).unwrap();
        assert_eq!(
            out.summary,
            "1 of 4 'apache' services OK (1 critical, 1 unknown, 1 not found)"
        );
        assert!(
            out.long_output()
                .contains(&"[OK] web1!apache (in downtime, acknowledged): up".to_owned())
        );
        assert!(
            out.long_output()
                .contains(&"[UNKNOWN] web3!apache (pending): ".to_owned())
        );
        assert!(
            out.long_output()
                .contains(&"[MISSING] web4!apache: service not found".to_owned())
        );
    }

    #[test]
    fn nothing_found_is_unknown() {
        let out = evaluate(&args(&["-g", "web"]), &[]).unwrap();
        assert_eq!(out.state, State::Unknown);
        assert_eq!(out.summary, "no service 'apache' found on host group 'web'");
    }

    #[test]
    fn hosts_or_group_required() {
        let r = Args::try_parse_from(["c", "--api-user", "u", "--api-password", "p", "-s", "x"]);
        assert!(r.is_err());
        let r = Args::try_parse_from([
            "c",
            "--api-user",
            "u",
            "--api-password",
            "p",
            "-s",
            "x",
            "-H",
            "a",
            "-g",
            "b",
        ]);
        assert!(r.is_err(), "hosts and hostgroup are exclusive");
    }
}
