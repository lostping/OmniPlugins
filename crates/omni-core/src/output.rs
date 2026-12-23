//! Building and printing the plugin output.
//!
//! Format (Nagios plugin API):
//!
//! ```text
//! STATE - summary | perf1 perf2
//! long output line 1
//! long output line 2
//! ```
//!
//! The pipe character separates text from performance data, so it is replaced
//! in summary and long output. Nothing here ever waits for input.

use std::fmt::{self, Display};
use std::io::{self, Write};

use crate::status::State;

/// Character used instead of `|` in text, so the perfdata separator stays unique.
const PIPE_REPLACEMENT: char = '¦';

/// Complete result of a check run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CheckOutput {
    pub state: State,
    pub summary: String,
    perfdata: Vec<String>,
    long_output: Vec<String>,
}

impl CheckOutput {
    pub fn new(state: State, summary: impl Into<String>) -> Self {
        Self {
            state,
            summary: summary.into(),
            ..Self::default()
        }
    }

    /// Shortcut for an `UNKNOWN` result (configuration or environment error).
    pub fn unknown(summary: impl Into<String>) -> Self {
        Self::new(State::Unknown, summary)
    }

    /// Adds one perfdata item (anything that renders as `'label'=value[UOM];warn;crit;min;max`).
    pub fn perf(&mut self, item: impl Display) -> &mut Self {
        self.perfdata.push(item.to_string());
        self
    }

    /// Adds one line of long output (shown below the status line).
    /// Embedded newlines are split into separate lines.
    pub fn line(&mut self, text: impl Display) -> &mut Self {
        let text = text.to_string();
        self.long_output.extend(text.lines().map(str::to_owned));
        self
    }

    pub fn perfdata(&self) -> &[String] {
        &self.perfdata
    }

    pub fn long_output(&self) -> &[String] {
        &self.long_output
    }

    /// Writes the output and returns the process exit code.
    pub fn write_to(&self, w: &mut impl Write) -> io::Result<i32> {
        write!(w, "{self}")?;
        w.flush()?;
        Ok(self.state.exit_code())
    }

    /// Prints to stdout and terminates the process with the matching exit code.
    pub fn exit(&self) -> ! {
        let code = self
            .write_to(&mut io::stdout().lock())
            .unwrap_or(State::Unknown.exit_code());
        std::process::exit(code)
    }
}

/// Makes text safe for one output line: no newlines, no pipe, no control characters (a log
/// line could otherwise send escape sequences to the terminal of whoever reads the output).
fn sanitize_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for c in text.chars() {
        match c {
            '\r' | '\n' => pending_space = true,
            '|' => {
                flush_space(&mut out, &mut pending_space);
                out.push(PIPE_REPLACEMENT);
            }
            _ if c.is_control() && c != '\t' => {}
            _ => {
                flush_space(&mut out, &mut pending_space);
                out.push(c);
            }
        }
    }
    out.trim_end().to_owned()
}

fn flush_space(out: &mut String, pending: &mut bool) {
    if *pending {
        if !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
        *pending = false;
    }
}

impl Display for CheckOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let summary = sanitize_line(&self.summary);
        write!(f, "{}", self.state)?;
        if !summary.is_empty() {
            write!(f, " - {summary}")?;
        }
        if !self.perfdata.is_empty() {
            write!(f, " | {}", self.perfdata.join(" "))?;
        }
        writeln!(f)?;
        for line in &self.long_output {
            writeln!(f, "{}", sanitize_line(line))?;
        }
        Ok(())
    }
}

/// Replaces the default panic message with an `UNKNOWN` status line and exit code 3,
/// so a bug in a plugin never shows up as OK or as a cryptic crash code.
///
/// Call once at the start of `main`.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown cause".to_owned());
        let location = info
            .location()
            .map(|l| format!(" at {}:{}", l.file(), l.line()));
        let out = CheckOutput::unknown(format!(
            "internal plugin error: {msg}{}",
            location.unwrap_or_default()
        ));
        let mut stdout = io::stdout().lock();
        let _ = out.write_to(&mut stdout);
        std::process::exit(State::Unknown.exit_code());
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_line() {
        let o = CheckOutput::new(State::Ok, "all fine");
        assert_eq!(o.to_string(), "OK - all fine\n");
    }

    #[test]
    fn empty_summary_has_no_dash() {
        let o = CheckOutput::new(State::Warning, "  ");
        assert_eq!(o.to_string(), "WARNING\n");
    }

    #[test]
    fn perfdata_and_long_output() {
        let mut o = CheckOutput::new(State::Critical, "2 files too old");
        o.perf("'count'=2;1;1;0").perf("'age'=3600s");
        o.line("a.txt").line("b.txt\nc.txt");
        assert_eq!(
            o.to_string(),
            "CRITICAL - 2 files too old | 'count'=2;1;1;0 'age'=3600s\na.txt\nb.txt\nc.txt\n"
        );
        assert_eq!(o.long_output().len(), 3);
    }

    #[test]
    fn pipe_and_newline_are_sanitized() {
        let mut o = CheckOutput::new(State::Ok, "a|b\r\nc\n");
        o.line("x | y");
        assert_eq!(o.to_string(), "OK - a¦b c\nx ¦ y\n");
    }

    #[test]
    fn control_characters_are_removed() {
        let mut o = CheckOutput::new(State::Ok, "\u{1b}[31mred\u{1b}[0m\0 \u{9b}2J\u{7}Größe");
        o.line("a\tb\u{1b}]0;title\u{7}");
        assert_eq!(o.to_string(), "OK - [31mred[0m 2JGröße\na\tb]0;title\n");
    }

    #[test]
    fn write_to_returns_exit_code() {
        let mut buf = Vec::new();
        let code = CheckOutput::unknown("bad option")
            .write_to(&mut buf)
            .unwrap();
        assert_eq!(code, 3);
        assert_eq!(String::from_utf8(buf).unwrap(), "UNKNOWN - bad option\n");
    }
}
