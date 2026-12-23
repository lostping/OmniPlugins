//! `check_window` – find open windows and dialogs by title, dialog text, class or process.
//!
//! Replaces the legacy `WindowCheck` plugin: a fallback for old programs that write no logs
//! and are only recognised by an open window or a fatal-error dialog. Unlike the legacy
//! check it also finds untitled windows, reads the dialog text and looks into the user
//! sessions even when the monitoring agent runs as a service in session 0.
//! On other systems the program only reports UNKNOWN.

mod model;
#[cfg(windows)]
mod sessions;
#[cfg(windows)]
mod windows;

use clap::Parser;
use omni_core::cli::{self, CommonArgs};
use omni_core::{CheckOutput, MatchMode, Matcher, PerfData, State, Unit};

use model::{WindowFilter, WindowInfo};

/// Maximum number of windows listed in the long output.
const LIST_LIMIT: usize = 100;

#[derive(Debug, Parser)]
#[allow(clippy::struct_excessive_bools)] // command line switches
#[command(
    version,
    about = "Find open windows and dialogs by title, dialog text, class or process",
    after_help = "-w/-c are ranges on the number of matching windows and must be given:\n  \
                  -c 1:  the window must be open (program running)\n  \
                  -c 0   the window must not be open (e.g. error dialog)\n\
                  Searches all logged-on user sessions. When running as a service (session 0) the \
                  check starts a helper in each session; this needs LocalSystem.\n\
                  Examples:\n  \
                  check_window --process legacy.exe --title 'Legacy App' -c 1:\n  \
                  check_window --class '#32770' --text 'fatal error' -c 0\n  \
                  check_window --title '^Error .*' --match regex -w 0 -c 2 --session console"
)]
struct Args {
    /// Window title
    #[arg(long)]
    title: Option<String>,

    /// Text inside the window (dialog message, labels, buttons)
    #[arg(long)]
    text: Option<String>,

    /// Window class, e.g. #32770 for standard dialogs
    #[arg(long)]
    class: Option<String>,

    /// Executable of the owning process (`.exe` optional)
    #[arg(long)]
    process: Option<String>,

    /// Skip windows whose title matches; repeat for several
    #[arg(short = 'x', long = "exclude", value_name = "TITLE")]
    exclude: Vec<String>,

    /// How the patterns are matched
    #[arg(long = "match", value_name = "MODE", default_value = "substring")]
    match_mode: MatchMode,

    /// Match case-sensitively (default: case-insensitive)
    #[arg(long)]
    case_sensitive: bool,

    /// Include invisible windows
    #[arg(long)]
    include_hidden: bool,

    /// Sessions to search: all (logged-on users), console, or a session ID
    #[arg(long, value_name = "SESSION", default_value = "all")]
    session: String,

    /// State if no user is logged on (the program cannot have windows then)
    #[arg(long, value_name = "STATE", default_value = "unknown")]
    no_session: State,

    /// List the matching windows in the long output (with -v: all windows)
    #[arg(short = 'l', long)]
    list: bool,

    /// Internal: collect the windows of this session and print them as JSON lines
    #[arg(long, hide = true)]
    helper_collect: bool,

    /// Internal (tests): read the own session through a helper process
    #[arg(long, hide = true)]
    via_helper: bool,

    #[command(flatten)]
    common: CommonArgs,
}

fn main() {
    let args: Args = cli::parse();
    #[cfg(windows)]
    if args.helper_collect {
        helper_collect(&args);
        return;
    }
    cli::run(&args.common, || check(&args));
}

/// Helper mode: print this session's windows as JSON lines and exit.
#[cfg(windows)]
fn helper_collect(args: &Args) {
    use std::io::Write;
    let session = sessions::own_session();
    let windows = windows::enumerate(
        session,
        "",
        args.text.is_some() || args.list,
        args.include_hidden,
    );
    let mut out = std::io::stdout().lock();
    for w in windows {
        if let Ok(line) = serde_json::to_string(&w) {
            let _ = writeln!(out, "{line}");
        }
    }
}

/// File name of this program without extension, used to skip its own console window.
fn program_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "check_window".to_owned())
}

fn build_filter(args: &Args) -> anyhow::Result<WindowFilter> {
    let m = |p: &Option<String>| {
        p.as_deref()
            .map(|p| Matcher::new(p, args.match_mode, args.case_sensitive))
            .transpose()
    };
    Ok(WindowFilter {
        title: m(&args.title)?,
        text: m(&args.text)?,
        class: m(&args.class)?,
        process: m(&args.process)?,
        exclude: args
            .exclude
            .iter()
            .map(|p| Matcher::new(p, args.match_mode, args.case_sensitive))
            .collect::<Result<_, _>>()?,
        include_hidden: args.include_hidden,
        own_marker: program_name(),
    })
}

/// Result of collecting windows from all wanted sessions.
#[derive(Debug, Default)]
struct Collected {
    windows: Vec<WindowInfo>,
    /// Session descriptions, e.g. `1 (op)`.
    searched: Vec<String>,
    /// Sessions that could not be read.
    errors: Vec<String>,
    /// No user is logged on at all.
    nobody: bool,
}

#[cfg(windows)]
fn collect(args: &Args, filter: &WindowFilter) -> anyhow::Result<Collected> {
    use std::time::Duration;

    let own = sessions::own_session();
    let mut wanted = sessions::logged_on()?;
    match args.session.as_str() {
        "all" => {}
        "console" => {
            let console = sessions::console_session();
            wanted.retain(|s| s.id == console);
        }
        id => {
            let id: u32 = id.parse().map_err(|_| {
                anyhow::anyhow!("invalid --session '{id}' (use all, console or a number)")
            })?;
            wanted.retain(|s| s.id == id);
            if wanted.is_empty() {
                anyhow::bail!("session {id} has no logged-on user");
            }
        }
    }
    let mut c = Collected {
        nobody: wanted.is_empty(),
        ..Collected::default()
    };
    let mut helper_args = vec!["--helper-collect".to_owned()];
    if filter.needs_text() || args.list {
        helper_args.push("--text".to_owned());
        helper_args.push(String::new());
    }
    if args.include_hidden {
        helper_args.push("--include-hidden".to_owned());
    }
    for s in wanted {
        c.searched.push(format!("{} ({})", s.id, s.user));
        let result = if s.id == own && !args.via_helper {
            Ok(windows::enumerate(
                own,
                &s.user,
                filter.needs_text() || args.list,
                args.include_hidden,
            ))
        } else if s.id == own {
            sessions::collect_same_session(&helper_args, Duration::from_secs(15))
        } else {
            sessions::collect_in_session(&s, &helper_args, Duration::from_secs(15))
        };
        match result {
            Ok(mut list) => {
                for w in &mut list {
                    w.session = s.id;
                    w.user.clone_from(&s.user);
                }
                c.windows.extend(list);
            }
            Err(e) => c.errors.push(format!("{e:#}")),
        }
    }
    Ok(c)
}

#[cfg(not(windows))]
fn collect(_: &Args, _: &WindowFilter) -> anyhow::Result<Collected> {
    anyhow::bail!("check_window is only supported on Windows")
}

fn check(args: &Args) -> anyhow::Result<CheckOutput> {
    let t = args.common.thresholds()?;
    if t.warning.is_none() && t.critical.is_none() {
        anyhow::bail!(
            "set -w and/or -c: '-c 1:' = window must be open, '-c 0' = window must not be open"
        );
    }
    let filter = build_filter(args)?;
    let collected = collect(args, &filter)?;
    Ok(evaluate(args, &filter, &collected))
}

#[allow(clippy::cast_precision_loss)]
fn evaluate(args: &Args, filter: &WindowFilter, c: &Collected) -> CheckOutput {
    if c.nobody {
        return CheckOutput::new(args.no_session, "no user is logged on, no windows to check");
    }
    let t = args.common.thresholds().unwrap_or_default();
    let found: Vec<&WindowInfo> = c.windows.iter().filter(|w| filter.is_match(w)).collect();
    let n = found.len();

    let criteria: Vec<String> = [
        ("title", &args.title),
        ("text", &args.text),
        ("class", &args.class),
        ("process", &args.process),
    ]
    .iter()
    .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k} '{v}'")))
    .collect();
    let criteria = if criteria.is_empty() {
        "any window".to_owned()
    } else {
        criteria.join(" and ")
    };
    let noun = if n == 1 {
        "window matches"
    } else {
        "windows match"
    };
    let mut summary = format!("{n} {noun} {criteria} (session {})", c.searched.join(", "));
    if let Some(w) = found.first() {
        let label = if w.title.is_empty() {
            format!("[{}]", w.class)
        } else {
            format!("'{}'", model::cut(&w.title, 60))
        };
        summary = format!(
            "{summary}: {label} of {}",
            if w.process.is_empty() {
                "?"
            } else {
                &w.process
            }
        );
    }

    let mut state = t.evaluate(n as f64);
    if !c.errors.is_empty() {
        state = state.worst(State::Unknown);
        summary = format!("{summary}; {} session(s) not readable", c.errors.len());
    }
    let mut out = CheckOutput::new(state, summary);
    out.perf(
        PerfData::new("windows", n as f64, Unit::None)
            .thresholds(&t)
            .min(0.0),
    );
    for e in &c.errors {
        out.line(format!("error: {e}"));
    }
    if args.list {
        let all = args.common.verbose > 0;
        let shown: Vec<&WindowInfo> = if all {
            c.windows.iter().collect()
        } else {
            found.clone()
        };
        for w in shown.iter().take(LIST_LIMIT) {
            let mark = if filter.is_match(w) { "*" } else { " " };
            let mut line = format!(
                "{mark} session {} pid {} {} [{}] '{}'",
                w.session,
                w.pid,
                if w.process.is_empty() {
                    "?"
                } else {
                    &w.process
                },
                w.class,
                model::cut(&w.title, 80)
            );
            if !w.text.is_empty() {
                line = format!("{line}: {}", model::cut(&w.text, 150));
            }
            out.line(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn win(title: &str, class: &str, process: &str, text: &str) -> WindowInfo {
        WindowInfo {
            session: 1,
            user: "op".into(),
            pid: 7,
            process: process.into(),
            class: class.into(),
            title: title.into(),
            visible: true,
            text: text.into(),
        }
    }

    fn collected() -> Collected {
        Collected {
            windows: vec![
                win("Legacy App", "LegacyMain", "legacy.exe", ""),
                win("", "#32770", "legacy.exe", "Fatal error 42"),
                win("Editor", "Notepad", "notepad.exe", ""),
            ],
            searched: vec!["1 (op)".into()],
            ..Collected::default()
        }
    }

    fn run(list: &[&str], c: &Collected) -> CheckOutput {
        let mut v = vec!["check_window"];
        v.extend_from_slice(list);
        let args = Args::try_parse_from(v).unwrap();
        let f = build_filter(&args).unwrap();
        evaluate(&args, &f, c)
    }

    #[test]
    fn program_must_be_open() {
        let out = run(
            &["--process", "legacy", "--title", "legacy app", "-c", "1:"],
            &collected(),
        );
        assert_eq!(out.state, State::Ok);
        assert_eq!(
            out.summary,
            "1 window matches title 'legacy app' and process 'legacy' (session 1 (op)): 'Legacy App' of legacy.exe"
        );
        let out = run(&["--process", "other", "-c", "1:"], &collected());
        assert_eq!(out.state, State::Critical);
    }

    #[test]
    fn error_dialog_must_not_be_open() {
        let out = run(
            &[
                "--class",
                "#32770",
                "--text",
                "fatal error",
                "-c",
                "0",
                "-l",
            ],
            &collected(),
        );
        assert_eq!(out.state, State::Critical);
        assert!(
            out.summary.ends_with(": [#32770] of legacy.exe"),
            "{}",
            out.summary
        );
        assert_eq!(
            out.long_output(),
            ["* session 1 pid 7 legacy.exe [#32770] '': Fatal error 42"]
        );
    }

    #[test]
    fn nobody_logged_on() {
        let c = Collected {
            nobody: true,
            ..Collected::default()
        };
        assert_eq!(run(&["-c", "1:"], &c).state, State::Unknown);
        assert_eq!(
            run(&["-c", "1:", "--no-session", "critical"], &c).state,
            State::Critical
        );
    }

    #[test]
    fn unreadable_session_is_unknown_at_least() {
        let mut c = collected();
        c.errors
            .push("cannot get the user token of session 2".into());
        let out = run(&["--title", "editor", "-c", "1:"], &c);
        assert_eq!(out.state, State::Unknown);
        assert!(
            out.summary.ends_with("; 1 session(s) not readable"),
            "{}",
            out.summary
        );
    }

    #[test]
    fn thresholds_are_required() {
        let args = Args::try_parse_from(["check_window", "--title", "x"]).unwrap();
        let err = check(&args).unwrap_err().to_string();
        assert!(err.starts_with("set -w and/or -c"), "{err}");
    }
}
