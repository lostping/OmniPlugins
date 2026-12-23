//! Common command line options and the plugin run loop.
//!
//! Every check embeds [`CommonArgs`] with `#[command(flatten)]` and calls [`run`]:
//!
//! ```no_run
//! use clap::Parser;
//! use omni_core::{CheckOutput, State, cli::{self, CommonArgs}};
//!
//! #[derive(Parser)]
//! struct Args {
//!     #[command(flatten)]
//!     common: CommonArgs,
//! }
//!
//! fn main() {
//!     let args: Args = cli::parse();
//!     cli::run(&args.common, || Ok(CheckOutput::new(State::Ok, "fine")));
//! }
//! ```

use std::io::{self, Write};
use std::sync::Mutex;
use std::time::Duration;

use clap::{Args, Parser};

use crate::output::{CheckOutput, install_panic_hook};
use crate::schedule::Schedule;
use crate::status::State;
use crate::threshold::{Range, RangeError, Thresholds};
use crate::units::parse_duration;

/// Only one thread (result or timeout watchdog) may print and exit.
static OUTPUT_LOCK: Mutex<()> = Mutex::new(());

/// Options shared by all checks.
#[derive(Debug, Clone, Args)]
pub struct CommonArgs {
    /// Warning threshold as Nagios range (e.g. 10, 10:, ~:10, 10:20, @10:20)
    #[arg(
        short = 'w',
        long = "warning",
        value_name = "RANGE",
        allow_hyphen_values = true
    )]
    pub warning: Option<String>,

    /// Critical threshold as Nagios range
    #[arg(
        short = 'c',
        long = "critical",
        value_name = "RANGE",
        allow_hyphen_values = true
    )]
    pub critical: Option<String>,

    /// Maximum run time (e.g. 30s, 2m); exceeding it reports UNKNOWN
    #[arg(
        short = 't',
        long = "timeout",
        value_name = "DURATION",
        default_value = "30s"
    )]
    pub timeout: String,

    /// Skip the check on these weekdays (e.g. Sat,Sun or Fri-Mon); reports OK
    #[arg(long = "skip-weekday", value_name = "DAYS")]
    pub skip_weekday: Option<String>,

    /// Only check inside these local time windows (e.g. 08:00-18:00,22:00-02:00); reports OK outside
    #[arg(long = "only-between", value_name = "WINDOWS")]
    pub only_between: Option<String>,

    /// Print diagnostics to stderr (repeat for more detail)
    #[arg(short = 'v', long = "verbose", action = clap::ArgAction::Count)]
    pub verbose: u8,
}

impl CommonArgs {
    /// Thresholds from `-w`/`-c` with plain numbers.
    pub fn thresholds(&self) -> Result<Thresholds, RangeError> {
        Thresholds::parse(self.warning.as_deref(), self.critical.as_deref())
    }

    /// Thresholds from `-w`/`-c`, each bound converted by `value` (e.g. `units::parse_size`).
    pub fn thresholds_with<F>(&self, value: F) -> Result<Thresholds, RangeError>
    where
        F: Fn(&str) -> Result<f64, String>,
    {
        let parse = |s: &Option<String>| {
            s.as_deref()
                .map(|s| Range::parse_with(s, &value))
                .transpose()
        };
        Ok(Thresholds::new(
            parse(&self.warning)?,
            parse(&self.critical)?,
        ))
    }

    /// Writes a diagnostic line to stderr if `-v` was given at least `level` times.
    pub fn debug(&self, level: u8, msg: impl std::fmt::Display) {
        if self.verbose >= level {
            let _ = writeln!(io::stderr().lock(), "[debug] {msg}");
        }
    }
}

/// Parses the command line. Usage errors exit with UNKNOWN (3) instead of clap's 2,
/// which monitoring would read as CRITICAL. `--help`/`--version` exit with 0.
pub fn parse<A: Parser>() -> A {
    install_panic_hook();
    match A::try_parse() {
        Ok(args) => args,
        Err(e) => {
            use clap::error::ErrorKind;
            if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
                let _ = e.print();
                std::process::exit(0);
            }
            // clap renders "error: <message>\n\nUsage: ..."; keep only the message.
            let detail = e.to_string();
            let first = detail
                .lines()
                .next()
                .unwrap_or_default()
                .trim_start_matches("error: ");
            let mut out = CheckOutput::unknown(format!("invalid arguments: {first}"));
            out.line("use --help for usage");
            finish(&out)
        }
    }
}

/// Runs a check with schedule, timeout and error handling, prints the result and exits.
///
/// - Invalid schedule/timeout options → UNKNOWN.
/// - Suppressed by `--skip-weekday`/`--only-between` → OK with the reason, `check` not called.
/// - `check` returning `Err` → UNKNOWN with the error (and its causes).
/// - `check` running longer than `--timeout` → UNKNOWN.
pub fn run<F>(common: &CommonArgs, check: F) -> !
where
    F: FnOnce() -> anyhow::Result<CheckOutput>,
{
    install_panic_hook();

    let timeout = match parse_duration(&common.timeout, "s") {
        Ok(t) if !t.is_zero() => t,
        Ok(_) => finish(&CheckOutput::unknown(
            "invalid --timeout: must be greater than 0",
        )),
        Err(e) => finish(&CheckOutput::unknown(format!("invalid --timeout: {e}"))),
    };

    let schedule = match Schedule::parse(
        common.skip_weekday.as_deref(),
        common.only_between.as_deref(),
    ) {
        Ok(s) => s,
        Err(e) => finish(&CheckOutput::unknown(e.to_string())),
    };
    if let Some(reason) = schedule.suppressed_now() {
        finish(&CheckOutput::new(State::Ok, reason));
    }

    start_watchdog(timeout);
    common.debug(1, format_args!("timeout {timeout:?}"));

    let out = match check() {
        Ok(out) => out,
        Err(e) => CheckOutput::unknown(format!("{e:#}")),
    };
    finish(&out)
}

fn start_watchdog(timeout: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(timeout);
        finish(&CheckOutput::unknown(format!(
            "check timed out after {}",
            crate::units::format_duration(timeout)
        )));
    });
}

/// Prints `out` and exits; concurrent callers block until the process is gone.
fn finish(out: &CheckOutput) -> ! {
    let _guard = OUTPUT_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let code = out
        .write_to(&mut io::stdout().lock())
        .unwrap_or(State::Unknown.exit_code());
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::float_cmp,
        reason = "the values come from exact literals, so exact comparison is intended"
    )]
    use super::*;

    #[derive(Debug, Parser)]
    struct TestArgs {
        #[command(flatten)]
        common: CommonArgs,
    }

    fn args(list: &[&str]) -> CommonArgs {
        let mut v = vec!["test"];
        v.extend_from_slice(list);
        TestArgs::try_parse_from(v).unwrap().common
    }

    #[test]
    fn defaults() {
        let c = args(&[]);
        assert_eq!(c.timeout, "30s");
        assert_eq!(c.verbose, 0);
        assert_eq!(c.thresholds().unwrap(), Thresholds::default());
    }

    #[test]
    fn thresholds_and_negative_values() {
        let c = args(&["-w", "-5:5", "--critical", "@10:20", "-vv"]);
        let t = c.thresholds().unwrap();
        assert_eq!(t.warning.unwrap().start, -5.0);
        assert!(t.critical.unwrap().inside);
        assert_eq!(c.verbose, 2);
    }

    #[test]
    fn thresholds_with_units() {
        let c = args(&["-w", "1GB:", "-c", "500MiB:"]);
        let t = c
            .thresholds_with(|v| crate::units::parse_size(v).map_err(|e| e.to_string()))
            .unwrap();
        assert_eq!(t.warning.unwrap().start, 1e9);
        assert_eq!(t.critical.unwrap().start, 500.0 * 1024.0 * 1024.0);
        assert!(args(&["-w", "abc"]).thresholds().is_err());
    }

    #[test]
    fn schedule_options() {
        let c = args(&[
            "--skip-weekday",
            "Sat,Sun",
            "--only-between",
            "08:00-18:00",
            "-t",
            "1m",
        ]);
        assert_eq!(c.skip_weekday.as_deref(), Some("Sat,Sun"));
        assert_eq!(c.only_between.as_deref(), Some("08:00-18:00"));
        assert_eq!(c.timeout, "1m");
    }
}
