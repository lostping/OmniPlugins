//! `omni-core` – shared building blocks for the lostping `OmniPlugins`.
//!
//! Every check plugin prints one status line (`STATE - text | perfdata`),
//! optional long output, and exits with the Nagios/Icinga exit code
//! (0 = OK, 1 = WARNING, 2 = CRITICAL, 3 = UNKNOWN).

pub mod cli;
pub mod files;
pub mod incremental;
pub mod matcher;
pub mod output;
pub mod perfdata;
pub mod placeholders;
pub mod schedule;
pub mod status;
pub mod threshold;
pub mod units;

pub use matcher::{Filter, MatchMode, Matcher, MatcherError};
pub use output::{CheckOutput, install_panic_hook};
pub use perfdata::{PerfData, Unit};
pub use schedule::{Schedule, ScheduleError};
pub use status::State;
pub use threshold::{Range, RangeError, Thresholds};
