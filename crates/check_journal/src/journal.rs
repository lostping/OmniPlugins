//! Reading the systemd journal with `journalctl -o json`.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, bail};

use crate::model::{Entry, Found, parse_line};

/// How to read the output.
#[derive(Clone, Copy)]
pub struct ReadOpts<'a> {
    /// Output is oldest first (`--after-cursor`), else newest first (`--reverse`).
    pub forward: bool,
    /// Entries older than this (µs since 1970) are skipped.
    pub min_time_us: u64,
    pub accept: &'a dyn Fn(&Entry) -> bool,
    pub keep: usize,
}

/// Runs `journalctl` with `args` and counts the entries accepted by `accept`.
/// The output is read line by line, so large results need no memory.
pub fn read(args: &[String], how: ReadOpts<'_>) -> anyhow::Result<Found> {
    check_access()?;
    let mut child = Command::new("journalctl")
        .args(args)
        .env("LC_ALL", "C")
        .env("SYSTEMD_COLORS", "0")
        .env("SYSTEMD_PAGER", "")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                anyhow::anyhow!("journalctl not found (systemd journal not available)")
            } else {
                anyhow::anyhow!("cannot run journalctl: {e}")
            }
        })?;

    // read stderr in parallel, so a full stderr pipe cannot block journalctl
    let mut stderr = child.stderr.take().context("no stderr pipe")?;
    let errors = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });

    let mut found = Found::default();
    let mut kept: VecDeque<Entry> = VecDeque::new();
    let stdout = child.stdout.take().context("no stdout pipe")?;
    for line in BufReader::new(stdout).split(b'\n') {
        let line = line.context("cannot read the output of journalctl")?;
        if line.first() != Some(&b'{') {
            continue;
        }
        let Some(e) = parse_line(&String::from_utf8_lossy(&line)) else {
            continue;
        };
        if e.cursor.is_some() && (how.forward || found.last_cursor.is_none()) {
            found.last_cursor.clone_from(&e.cursor);
        }
        if e.time_us < how.min_time_us || !(how.accept)(&e) {
            continue;
        }
        found.count += 1;
        if how.forward {
            // oldest first: keep the last ones
            kept.push_back(e);
            if kept.len() > how.keep {
                kept.pop_front();
            }
        } else if kept.len() < how.keep {
            kept.push_back(e);
        }
    }
    found.newest = if how.forward {
        kept.into_iter().rev().collect()
    } else {
        kept.into()
    };
    let status = child.wait().context("journalctl did not finish")?;
    let errors = errors.join().unwrap_or_default();
    if !status.success() {
        let msg = errors.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        if no_unit_matched(msg) {
            return Ok(Found::default());
        }
        bail!("journalctl failed ({status}): {}", msg.trim());
    }
    Ok(found)
}

/// A `--unit` glob that matches no unit in the journal makes `journalctl` fail
/// ("Failed to add filter for units: No data available"); that just means no entries.
fn no_unit_matched(stderr: &str) -> bool {
    stderr.contains("filter for units") && stderr.contains("No data available")
}

/// Cursor of the newest entry in the whole journal (unfiltered); `None` if it is empty.
/// Taken before reading, it is a safe bookmark when the filtered read finds nothing: every
/// entry after it is new.
pub fn tail_cursor() -> anyhow::Result<Option<String>> {
    let args = [
        "--no-pager".to_owned(),
        "--output=json".to_owned(),
        "--output-fields=MESSAGE".to_owned(),
        "--lines=1".to_owned(),
    ];
    let found = read(
        &args,
        ReadOpts {
            forward: true,
            min_time_us: 0,
            accept: &|_| false,
            keep: 0,
        },
    )?;
    Ok(found.last_cursor)
}

/// Without read access to the system journal `journalctl` silently shows only the user's own
/// entries (in JSON mode without any notice). That would always look fine, so check first.
fn check_access() -> anyhow::Result<()> {
    let Ok(id) = std::fs::read_to_string("/etc/machine-id") else {
        return Ok(()); // cannot tell
    };
    for dir in ["/var/log/journal", "/run/log/journal"] {
        let file = Path::new(dir).join(id.trim()).join("system.journal");
        match File::open(&file) {
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => bail!(
                "no permission to read the system journal ({}); add the user running the check \
                 to the group systemd-journal",
                file.display()
            ),
            Err(_) => {}
        }
    }
    Ok(())
}
