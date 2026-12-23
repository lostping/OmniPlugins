//! Selecting files for file based checks (`check_file`, `check_filecontent`).
//!
//! [`SelectArgs`] holds the shared command line options (path, name pattern, recursion,
//! age/size filters, date placeholders); [`SelectArgs::select`] walks the directory and
//! returns the matching entries plus the paths that could not be read.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, bail};
use walkdir::WalkDir;

use crate::matcher::{MatchMode, Matcher};
use crate::output::CheckOutput;
use crate::placeholders::{expand_with_offset, shift_days};
use crate::status::State;
use crate::units::{parse_duration, parse_size};

/// Maximum number of error lines added to the long output.
const ERROR_LIMIT: usize = 100;

/// Which timestamp of an entry is used for its age.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum TimeKind {
    Modified,
    Created,
    Accessed,
}

/// Command line options for selecting files.
#[derive(Debug, Clone, clap::Args)]
#[allow(clippy::struct_excessive_bools)] // command line switches
pub struct SelectArgs {
    /// Directory to search (placeholders allowed)
    #[arg(short = 'p', long)]
    pub path: String,

    /// File name pattern, glob syntax (placeholders allowed)
    #[arg(short = 'n', long, default_value = "*")]
    pub name: String,

    /// Search subdirectories too
    #[arg(short = 'r', long)]
    pub recursive: bool,

    /// Limit the depth when searching recursively (1 = only the directory itself)
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub max_depth: Option<u32>,

    /// Only entries older than this (e.g. 30m, 2h, 1d)
    #[arg(long, value_name = "DURATION")]
    pub older_than: Option<String>,

    /// Only entries newer than this
    #[arg(long, value_name = "DURATION")]
    pub newer_than: Option<String>,

    /// Only entries larger than this (e.g. 10MB, 1GiB)
    #[arg(long, value_name = "SIZE")]
    pub larger_than: Option<String>,

    /// Only entries smaller than this
    #[arg(long, value_name = "SIZE")]
    pub smaller_than: Option<String>,

    /// Only entries whose timestamp falls on today (shifted by --day-offset)
    #[arg(long)]
    pub on_day: bool,

    /// Timestamp used for age filters and --on-day
    #[arg(long, value_enum, default_value_t = TimeKind::Modified)]
    pub time: TimeKind,

    /// Shift date placeholders and --on-day by this many days (e.g. -1 = yesterday)
    #[arg(
        long,
        value_name = "DAYS",
        default_value_t = 0,
        allow_hyphen_values = true
    )]
    pub day_offset: i64,

    /// Report OK instead of CRITICAL if the directory does not exist
    #[arg(long)]
    pub missing_ok: bool,

    /// Minimum state if entries could not be read
    #[arg(long, value_name = "STATE", default_value = "warning")]
    pub on_error: State,

    /// Match names case-sensitively (default: case-insensitive)
    #[arg(long)]
    pub case_sensitive: bool,
}

/// One matching file or directory.
#[derive(Debug, Clone)]
pub struct Entry {
    pub path: PathBuf,
    /// Bytes; for directories the recursive total. 0 unless sizes were requested.
    pub size: u64,
    /// Age of the selected timestamp (0 for timestamps in the future).
    pub age: Duration,
    /// The selected timestamp.
    pub time: SystemTime,
}

/// What the caller needs besides the common options.
#[derive(Debug, Clone, Copy, Default)]
pub struct SelectOptions {
    /// Match directories instead of files.
    pub dirs: bool,
    /// Search recursively even without `--recursive`.
    pub force_recursive: bool,
    /// Compute sizes (recursive totals for directories).
    pub need_size: bool,
}

/// Result of a selection.
#[derive(Debug)]
pub enum Selected {
    /// The directory does not exist; the output is CRITICAL or OK (`--missing-ok`).
    Missing(CheckOutput),
    Found(Selection),
}

#[derive(Debug)]
pub struct Selection {
    /// Directory after placeholder expansion.
    pub root: PathBuf,
    /// Name pattern after placeholder expansion.
    pub name: String,
    pub entries: Vec<Entry>,
    /// Paths that could not be read (permissions, locked, vanished).
    pub errors: Vec<String>,
    on_error: State,
}

impl Selection {
    /// Adds read errors to `out`: raises the state to `--on-error`, appends the count to the
    /// summary, adds `errors` perfdata and lists the errors in the long output.
    /// `extra` are additional errors found by the caller (e.g. while reading contents).
    #[allow(clippy::cast_precision_loss)]
    pub fn report_errors(&self, out: &mut CheckOutput, extra: &[String]) {
        let n = self.errors.len() + extra.len();
        if n == 0 {
            return;
        }
        let noun = if n == 1 { "entry" } else { "entries" };
        out.state = out.state.worst(self.on_error);
        out.summary = format!("{}, {n} unreadable {noun}", out.summary);
        out.perf(crate::PerfData::new("errors", n as f64, crate::Unit::None).min(0.0));
        for err in self.errors.iter().chain(extra).take(ERROR_LIMIT) {
            out.line(format!("error: {err}"));
        }
    }
}

impl SelectArgs {
    /// Expands placeholders, walks the directory and applies all filters.
    pub fn select(&self, opts: SelectOptions) -> anyhow::Result<Selected> {
        let older = parse_opt(self.older_than.as_deref(), "--older-than", |v| {
            parse_duration(v, "s")
        })?;
        let newer = parse_opt(self.newer_than.as_deref(), "--newer-than", |v| {
            parse_duration(v, "s")
        })?;
        let larger = parse_opt(self.larger_than.as_deref(), "--larger-than", parse_size)?;
        let smaller = parse_opt(self.smaller_than.as_deref(), "--smaller-than", parse_size)?;

        let now_local = jiff::ZonedDateTime::now().datetime();
        let root = PathBuf::from(expand_with_offset(&self.path, now_local, self.day_offset)?);
        let name = expand_with_offset(&self.name, now_local, self.day_offset)?;
        let matcher = Matcher::new(&name, MatchMode::Glob, self.case_sensitive)?;

        if !root_exists(&root)? {
            let state = if self.missing_ok {
                State::Ok
            } else {
                State::Critical
            };
            let msg = format!("directory not found: {}", root.display());
            return Ok(Selected::Missing(CheckOutput::new(state, msg)));
        }

        let max_depth = match (self.recursive || opts.force_recursive, self.max_depth) {
            (_, Some(d)) => d as usize,
            (true, None) => usize::MAX,
            (false, None) => 1,
        };
        let need_size = opts.need_size || larger.is_some() || smaller.is_some();
        let day = shift_days(now_local, self.day_offset)
            .with_context(|| format!("day offset {} is out of range", self.day_offset))?
            .date();
        let (entries, errors) = walk(&Walk {
            root: &root,
            name: &matcher,
            dirs: opts.dirs,
            max_depth,
            time: self.time,
            need_size,
            now: SystemTime::now(),
        })?;

        #[allow(clippy::cast_precision_loss)] // sizes beyond 2^53 bytes are not a concern
        let entries = entries
            .into_iter()
            .filter(|e| {
                older.is_none_or(|d| e.age > d)
                    && newer.is_none_or(|d| e.age < d)
                    && larger.is_none_or(|s| e.size as f64 > s)
                    && smaller.is_none_or(|s| (e.size as f64) < s)
                    && (!self.on_day
                        || jiff::ZonedDateTime::try_from(e.time).is_ok_and(|t| t.date() == day))
            })
            .collect();
        Ok(Selected::Found(Selection {
            root,
            name,
            entries,
            errors,
            on_error: self.on_error,
        }))
    }
}

fn parse_opt<T, E>(
    value: Option<&str>,
    option: &str,
    parse: impl Fn(&str) -> Result<T, E>,
) -> anyhow::Result<Option<T>>
where
    E: std::error::Error + Send + Sync + 'static,
{
    value
        .map(parse)
        .transpose()
        .with_context(|| format!("invalid {option}"))
}

struct Walk<'a> {
    root: &'a Path,
    name: &'a Matcher,
    dirs: bool,
    max_depth: usize,
    time: TimeKind,
    need_size: bool,
    now: SystemTime,
}

fn walk(w: &Walk<'_>) -> anyhow::Result<(Vec<Entry>, Vec<String>)> {
    let mut entries = Vec::new();
    let mut errors = Vec::new();

    for item in WalkDir::new(w.root).min_depth(1).max_depth(w.max_depth) {
        let entry = match item {
            Ok(e) => e,
            Err(e) => {
                errors.push(walk_error(&e));
                continue;
            }
        };
        if entry.file_type().is_dir() != w.dirs {
            continue;
        }
        if !w.name.is_match(&entry.file_name().to_string_lossy()) {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                errors.push(walk_error(&e));
                continue;
            }
        };
        let time = match timestamp(entry.path(), &meta, w.time) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::Unsupported => {
                bail!(
                    "{:?} time is not supported on this system/filesystem",
                    w.time
                );
            }
            Err(e) => {
                errors.push(format!("{}: {e}", entry.path().display()));
                continue;
            }
        };
        let size = match (w.need_size, w.dirs) {
            (false, _) => 0,
            (true, false) => meta.len(),
            (true, true) => dir_size(entry.path(), &mut errors),
        };
        entries.push(Entry {
            path: entry.into_path(),
            size,
            age: w.now.duration_since(time).unwrap_or_default(),
            time,
        });
    }
    Ok((entries, errors))
}

fn timestamp(path: &Path, meta: &std::fs::Metadata, kind: TimeKind) -> io::Result<SystemTime> {
    match kind {
        TimeKind::Modified => meta.modified(),
        TimeKind::Created => created(path, meta),
        TimeKind::Accessed => meta.accessed(),
    }
}

/// Creation time. Rust's std reads it on Linux only with glibc (statx); a static musl build
/// therefore asks the kernel directly. Like the walk, symlinks are not followed.
#[cfg(target_os = "linux")]
fn created(path: &Path, meta: &std::fs::Metadata) -> io::Result<SystemTime> {
    use rustix::fs::{AtFlags, CWD, StatxFlags, statx};
    match meta.created() {
        Err(e) if e.kind() == io::ErrorKind::Unsupported => {}
        other => return other,
    }
    let stx = match statx(CWD, path, AtFlags::SYMLINK_NOFOLLOW, StatxFlags::BTIME) {
        Ok(stx) => stx,
        // kernel older than 4.11 or blocked by a seccomp filter
        Err(rustix::io::Errno::NOSYS | rustix::io::Errno::PERM) => {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Err(e) => return Err(e.into()),
    };
    if stx.stx_mask & StatxFlags::BTIME.bits() == 0 {
        // the filesystem does not store a creation time
        return Err(io::ErrorKind::Unsupported.into());
    }
    let since = |secs: u64| Duration::new(secs, stx.stx_btime.tv_nsec);
    Ok(match u64::try_from(stx.stx_btime.tv_sec) {
        Ok(secs) => SystemTime::UNIX_EPOCH + since(secs),
        Err(_) => SystemTime::UNIX_EPOCH - since(stx.stx_btime.tv_sec.unsigned_abs()),
    })
}

#[cfg(not(target_os = "linux"))]
fn created(_path: &Path, meta: &std::fs::Metadata) -> io::Result<SystemTime> {
    meta.created()
}

/// Total size of all files below `dir`; unreadable parts are added to `errors`.
fn dir_size(dir: &Path, errors: &mut Vec<String>) -> u64 {
    let mut total = 0;
    for item in WalkDir::new(dir).min_depth(1) {
        match item.and_then(|e| e.metadata().map(|m| (e, m))) {
            Ok((e, m)) if e.file_type().is_file() => total += m.len(),
            Ok(_) => {}
            Err(e) => errors.push(walk_error(&e)),
        }
    }
    total
}

fn walk_error(e: &walkdir::Error) -> String {
    match (e.path(), e.io_error()) {
        (Some(p), Some(io)) => format!("{}: {io}", p.display()),
        _ => e.to_string(),
    }
}

/// `Ok(false)` if `root` does not exist; an error if it is not a directory or inaccessible.
fn root_exists(root: &Path) -> anyhow::Result<bool> {
    match std::fs::metadata(root) {
        Ok(m) if m.is_dir() => Ok(true),
        Ok(_) => bail!("'{}' is not a directory", root.display()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e).with_context(|| format!("cannot access '{}'", root.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creation_time_of_a_new_file() {
        let dir = std::env::temp_dir().join(format!("omni-created-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("new.txt");
        let before = SystemTime::now() - Duration::from_secs(5);
        std::fs::write(&file, "x").unwrap();
        let meta = std::fs::symlink_metadata(&file).unwrap();
        let result = timestamp(&file, &meta, TimeKind::Created);
        std::fs::remove_dir_all(&dir).unwrap();
        match result {
            Ok(t) => assert!(t >= before && t <= SystemTime::now(), "{t:?}"),
            // a filesystem without creation times (e.g. an old tmpfs) is not an error here
            Err(e) => assert_eq!(e.kind(), io::ErrorKind::Unsupported),
        }
    }
}
