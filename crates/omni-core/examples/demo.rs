//! Small demo plugin to try the common options by hand:
//! `cargo run -p omni-core --example demo -- --value 15 -w 10 -c 20`
//! `--sleep 5 -t 1s` (timeout), `--panic`, `--fail`, unknown options.

use clap::Parser;
use omni_core::cli::{self, CommonArgs};
use omni_core::{CheckOutput, PerfData, Unit};

#[derive(Debug, Parser)]
#[command(version, about = "omni-core demo plugin")]
struct Args {
    #[command(flatten)]
    common: CommonArgs,
    /// Value to evaluate
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    value: f64,
    /// Sleep this many seconds before answering
    #[arg(long, default_value_t = 0)]
    sleep: u64,
    /// Panic inside the check
    #[arg(long)]
    panic: bool,
    /// Return an error from the check
    #[arg(long)]
    fail: bool,
}

fn main() {
    let args: Args = cli::parse();
    cli::run(&args.common, || {
        std::thread::sleep(std::time::Duration::from_secs(args.sleep));
        assert!(!args.panic, "demo panic");
        if args.fail {
            anyhow::bail!("demo failure");
        }
        let t = args.common.thresholds()?;
        let state = t.evaluate(args.value);
        let mut out = CheckOutput::new(state, format!("value is {}", args.value));
        let mut p = PerfData::new("value", args.value, Unit::None);
        if let Some(w) = t.warning {
            p = p.warn(w);
        }
        if let Some(c) = t.critical {
            p = p.crit(c);
        }
        out.perf(p);
        Ok(out)
    })
}
