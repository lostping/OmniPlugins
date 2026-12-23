//! `--incremental`: count only what is new since the last run, with a bookmark in a state
//! file, and optionally keep an alert up for `--hold`.
//!
//! A check that supports the mode flattens [`IncrementalArgs`] into its options, opens the
//! state with [`Incremental::new`] (key = its filter options, so two services with different
//! filters never share a state), reads from the bookmark in [`RunState::bookmark`], counts the
//! new matches, calls [`RunState::tally`] and finally [`Incremental::save`]. The state is only
//! saved after a successful run, so a failed or timed-out run loses nothing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::units::{format_duration, parse_duration};

/// Options of the incremental mode.
#[derive(Debug, Clone, Default, clap::Args)]
pub struct IncrementalArgs {
    /// Count only what is new since the last run (bookmark in a state file)
    #[arg(long)]
    pub incremental: bool,

    /// With --incremental: matches of earlier runs within this time count too, so an alert
    /// stays up (e.g. 1h)
    #[arg(long, value_name = "DURATION", requires = "incremental")]
    pub hold: Option<String>,

    /// With --incremental: state file (default: named after the filter options, in the
    /// state directory)
    #[arg(long, value_name = "FILE", requires = "incremental")]
    pub state_file: Option<PathBuf>,
}

/// Matches of an earlier run, kept for `--hold`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// Time of the run, seconds since 1970.
    pub at: i64,
    pub count: u64,
    /// Description of the newest match of that run.
    pub newest: Option<String>,
}

/// Content of a state file. `B` is the check's bookmark (journal cursor, record ID, offsets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound = "B: Serialize + DeserializeOwned")]
pub struct RunState<B> {
    /// `None` before the first run.
    pub bookmark: Option<B>,
    #[serde(default)]
    pub held: Vec<Held>,
}

impl<B> Default for RunState<B> {
    fn default() -> Self {
        Self {
            bookmark: None,
            held: Vec::new(),
        }
    }
}

/// Result of a run in incremental mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// Matches new in this run.
    pub new: u64,
    /// Value for the thresholds: `new` plus the held matches of earlier runs.
    pub total: u64,
    /// Newest match: of this run, else the newest held one.
    pub newest: Option<String>,
}

impl<B> RunState<B> {
    /// Adds this run's matches and drops held matches older than `hold` (all without hold).
    pub fn tally(
        &mut self,
        now: i64,
        hold: Option<Duration>,
        new: u64,
        newest: Option<String>,
    ) -> Tally {
        let Some(hold) = hold else {
            self.held.clear();
            return Tally {
                new,
                total: new,
                newest,
            };
        };
        let limit = now.saturating_sub(i64::try_from(hold.as_secs()).unwrap_or(i64::MAX));
        self.held.retain(|h| h.at > limit && h.at <= now);
        let held_newest = self.held.iter().rev().find_map(|h| h.newest.clone());
        if new > 0 {
            self.held.push(Held {
                at: now,
                count: new,
                newest: newest.clone(),
            });
        }
        Tally {
            new,
            total: self.held.iter().map(|h| h.count).sum(),
            newest: newest.or(held_newest),
        }
    }
}

/// An open incremental state.
#[derive(Debug, Clone)]
pub struct Incremental {
    path: PathBuf,
    hold: Option<Duration>,
}

impl Incremental {
    /// `None` without `--incremental`. `check` is the program name, `key` describes the
    /// filter options and thresholds; `--hold` is added here. Two services differing in any of
    /// them get separate state files, so neither takes the other's new entries away.
    pub fn new(args: &IncrementalArgs, check: &str, key: &str) -> anyhow::Result<Option<Self>> {
        if !args.incremental {
            return Ok(None);
        }
        let hold = match &args.hold {
            Some(h) => {
                let d = parse_duration(h, "m").context("invalid --hold")?;
                (!d.is_zero()).then_some(d)
            }
            None => None,
        };
        let path = args.state_file.clone().unwrap_or_else(|| {
            let key = format!("{key}\u{1e}hold={}", args.hold.as_deref().unwrap_or(""));
            default_dir().join(state_name(check, &key))
        });
        Ok(Some(Self { path, hold }))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn hold(&self) -> Option<Duration> {
        self.hold
    }

    /// The saved state; a fresh one if there is none yet or it cannot be read (e.g. written by
    /// another version), so a broken file does not block the check forever.
    pub fn load<B: Serialize + DeserializeOwned>(&self) -> RunState<B> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    /// Writes the state atomically (temporary file + rename).
    pub fn save<B: Serialize + DeserializeOwned>(&self, state: &RunState<B>) -> anyhow::Result<()> {
        let hint = || {
            format!(
                "cannot write the state file {}; create the directory for the user running \
                 the check or use --state-file",
                self.path.display()
            )
        };
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            create_dir(dir).with_context(hint)?;
        }
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(format!(".{}.tmp", std::process::id()));
        let tmp = PathBuf::from(tmp);
        let data = serde_json::to_vec_pretty(state)?;
        write_new(&tmp, &data).with_context(hint)?;
        std::fs::rename(&tmp, &self.path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            anyhow::Error::new(e).context(hint())
        })
    }

    /// Words for the summary: `3 new matching entries` or, with hold,
    /// `5 matching entries in the last 1h (3 new)`.
    pub fn describe(&self, t: &Tally, singular: &str, plural: &str) -> String {
        let noun = |n: u64| if n == 1 { singular } else { plural };
        match self.hold {
            None => format!("{} new matching {}", t.new, noun(t.new)),
            Some(h) => format!(
                "{} matching {} in the last {} ({} new)",
                t.total,
                noun(t.total),
                format_duration(h),
                t.new
            ),
        }
    }
}

/// Creates `dir` and its parents; on Unix not accessible for others (state files may hold
/// log messages).
fn create_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o750);
    builder.create(dir)
}

/// Writes a file that must not exist yet, so a file or link somebody else put there is never
/// followed or reused. A leftover of a crashed run is removed first.
fn write_new(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = match options.open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            std::fs::remove_file(path)?;
            options.open(path)?
        }
        other => other?,
    };
    file.write_all(data)
}

/// Standard directory for state files.
///
/// On Windows it lies in the profile of the user running the check: only this user, `SYSTEM`
/// and administrators have access there. Below `C:\ProgramData` every local user could read
/// the files and create some for other users' checks.
pub fn default_dir() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|h| h.join("AppData").join("Local")))
            .unwrap_or_default();
        base.join("lostping").join("OmniPlugins").join("state")
    } else {
        PathBuf::from("/var/lib/lostping/omniplugins")
    }
}

/// File name `check-<hash of key>.json`; stable across runs and versions.
fn state_name(check: &str, key: &str) -> String {
    format!("{check}-{:016x}.json", fnv1a(key.as_bytes()))
}

/// 64-bit FNV-1a hash: stable across runs, versions and platforms, so it can be stored in
/// state files (e.g. instead of long paths).
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Current time in seconds since 1970.
pub fn now_epoch() -> i64 {
    jiff::Timestamp::now().as_second()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use clap::Parser;

    #[derive(Debug, Parser)]
    struct Cli {
        #[command(flatten)]
        inc: IncrementalArgs,
    }

    fn args(list: &[&str]) -> IncrementalArgs {
        let mut v = vec!["x"];
        v.extend_from_slice(list);
        Cli::try_parse_from(v).unwrap().inc
    }

    #[test]
    fn options() {
        assert!(Incremental::new(&args(&[]), "c", "k").unwrap().is_none());
        assert!(
            Cli::try_parse_from(["x", "--hold", "1h"]).is_err(),
            "needs --incremental"
        );
        let inc = Incremental::new(&args(&["--incremental", "--hold", "1h"]), "c", "k")
            .unwrap()
            .unwrap();
        assert_eq!(inc.hold(), Some(Duration::from_hours(1)));
        assert!(inc.path().starts_with(default_dir()));
        let other = Incremental::new(&args(&["--incremental"]), "c", "k")
            .unwrap()
            .unwrap();
        assert_ne!(inc.path(), other.path(), "--hold is part of the key");
        assert!(Incremental::new(&args(&["--incremental", "--hold", "x"]), "c", "k").is_err());
        let zero = Incremental::new(&args(&["--incremental", "--hold", "0"]), "c", "k").unwrap();
        assert_eq!(zero.unwrap().hold(), None);
    }

    #[test]
    fn names() {
        assert_eq!(
            state_name("check_journal", "a"),
            state_name("check_journal", "a")
        );
        assert_ne!(
            state_name("check_journal", "a"),
            state_name("check_journal", "b")
        );
        assert_eq!(state_name("c", ""), "c-cbf29ce484222325.json");
    }

    #[test]
    fn tally_without_hold() {
        let mut st: RunState<u64> = RunState::default();
        st.held.push(Held {
            at: 1,
            count: 5,
            newest: None,
        });
        let t = st.tally(100, None, 2, Some("x".into()));
        assert_eq!(
            t,
            Tally {
                new: 2,
                total: 2,
                newest: Some("x".into())
            }
        );
        assert_eq!(st.held, []);
    }

    #[test]
    fn tally_with_hold() {
        let hold = Some(Duration::from_mins(1));
        let mut st: RunState<u64> = RunState::default();
        assert_eq!(st.tally(1000, hold, 2, Some("a".into())).total, 2);
        let t = st.tally(1030, hold, 0, None);
        assert_eq!(
            t,
            Tally {
                new: 0,
                total: 2,
                newest: Some("a".into())
            },
            "still held"
        );
        let t = st.tally(1050, hold, 1, Some("b".into()));
        assert_eq!(t.total, 3);
        assert_eq!(t.newest.as_deref(), Some("b"));
        let t = st.tally(1070, hold, 0, None);
        assert_eq!(
            t,
            Tally {
                new: 0,
                total: 1,
                newest: Some("b".into())
            },
            "first run expired"
        );
        assert_eq!(st.tally(1200, hold, 0, None).total, 0);
        assert_eq!(st.held, []);
    }

    #[test]
    fn save_and_load() {
        let dir = std::env::temp_dir().join(format!("omni-inc-{}", std::process::id()));
        let file = dir.join("sub").join("state.json");
        let a = args(&["--incremental", "--state-file", file.to_str().unwrap()]);
        let inc = Incremental::new(&a, "c", "k").unwrap().unwrap();
        assert_eq!(inc.load::<String>(), RunState::default(), "no file yet");
        let st = RunState {
            bookmark: Some("cursor".to_owned()),
            held: vec![Held {
                at: 5,
                count: 1,
                newest: Some("n".into()),
            }],
        };
        inc.save(&st).unwrap();
        assert_eq!(inc.load::<String>(), st);
        std::fs::write(&file, "garbage").unwrap();
        assert_eq!(
            inc.load::<String>(),
            RunState::default(),
            "broken file = fresh start"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn temporary_file_is_always_new() {
        let dir = std::env::temp_dir().join(format!("omni-new-{}", std::process::id()));
        create_dir(&dir).unwrap();
        let path = dir.join("state.tmp");
        std::fs::write(&path, "leftover that is longer").unwrap();
        write_new(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(&dir) & 0o007, 0, "no access for others");

            // a planted link is replaced, its target stays untouched
            let target = dir.join("target");
            std::fs::write(&target, "precious").unwrap();
            std::fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink(&target, &path).unwrap();
            write_new(&path, b"new").unwrap();
            assert_eq!(std::fs::read(&target).unwrap(), b"precious");
            assert!(std::fs::symlink_metadata(&path).unwrap().is_file());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn describing() {
        let inc = |h: &[&str]| {
            let mut v = vec!["--incremental"];
            v.extend_from_slice(h);
            Incremental::new(&args(&v), "c", "k").unwrap().unwrap()
        };
        let t = Tally {
            new: 1,
            total: 3,
            newest: None,
        };
        assert_eq!(
            inc(&[]).describe(&t, "entry", "entries"),
            "1 new matching entry"
        );
        assert_eq!(
            inc(&["--hold", "1h"]).describe(&t, "entry", "entries"),
            "3 matching entries in the last 1h (1 new)"
        );
    }
}
