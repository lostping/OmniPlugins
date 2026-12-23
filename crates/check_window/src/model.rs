//! Window records, filtering and evaluation (independent of the Windows API for testability).

use omni_core::Matcher;
use serde::{Deserialize, Serialize};

/// One top-level window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowInfo {
    /// Terminal services session the window belongs to.
    pub session: u32,
    /// User of that session (may be empty).
    #[serde(default)]
    pub user: String,
    pub pid: u32,
    /// Executable file name of the owning process (`app.exe`), empty if not readable.
    #[serde(default)]
    pub process: String,
    pub class: String,
    pub title: String,
    pub visible: bool,
    /// Texts of the child controls (dialog content), joined by ` | `-free separators.
    #[serde(default)]
    pub text: String,
}

/// Filters from the command line; all given ones must match.
#[derive(Debug, Default)]
pub struct WindowFilter {
    pub title: Option<Matcher>,
    pub text: Option<Matcher>,
    pub class: Option<Matcher>,
    pub process: Option<Matcher>,
    /// Windows whose title matches any of these are skipped.
    pub exclude: Vec<Matcher>,
    pub include_hidden: bool,
    /// Windows whose title contains this (the check's own name, e.g. a console window
    /// showing the command line) are skipped.
    pub own_marker: String,
}

impl WindowFilter {
    pub fn is_match(&self, w: &WindowInfo) -> bool {
        let process = w.process.strip_suffix(".exe").unwrap_or(&w.process);
        (w.visible || self.include_hidden)
            && (self.own_marker.is_empty()
                || !w
                    .title
                    .to_lowercase()
                    .contains(&self.own_marker.to_lowercase()))
            && self.title.as_ref().is_none_or(|m| m.is_match(&w.title))
            && self.text.as_ref().is_none_or(|m| m.is_match(&w.text))
            && self.class.as_ref().is_none_or(|m| m.is_match(&w.class))
            && self
                .process
                .as_ref()
                .is_none_or(|m| m.is_match(&w.process) || m.is_match(process))
            && !self.exclude.iter().any(|m| m.is_match(&w.title))
    }

    /// The child texts are only needed when filtering or listing them.
    #[cfg_attr(not(windows), allow(dead_code))] // used by the Windows collector
    pub fn needs_text(&self) -> bool {
        self.text.is_some()
    }
}

/// Shortens a text to `max` characters on one line.
pub fn cut(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &flat[..i]),
        None => flat,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use omni_core::MatchMode;

    fn win(title: &str, class: &str, process: &str, text: &str, visible: bool) -> WindowInfo {
        WindowInfo {
            session: 1,
            user: "op".into(),
            pid: 42,
            process: process.into(),
            class: class.into(),
            title: title.into(),
            visible,
            text: text.into(),
        }
    }

    #[allow(clippy::unnecessary_wraps)] // matches the Option fields of WindowFilter
    fn m(p: &str) -> Option<Matcher> {
        Some(Matcher::new(p, MatchMode::Substring, false).unwrap())
    }

    #[test]
    fn filters_combine() {
        let dlg = win(
            "LegacyApp",
            "#32770",
            "legacy.exe",
            "Fatal error 42 at 0x0040",
            true,
        );
        let f = WindowFilter {
            text: m("fatal error"),
            process: m("legacy"),
            ..Default::default()
        };
        assert!(f.is_match(&dlg));
        let f = WindowFilter {
            class: m("#32770"),
            title: m("other"),
            ..Default::default()
        };
        assert!(!f.is_match(&dlg));
    }

    #[test]
    fn untitled_windows_are_found() {
        // the legacy check skipped windows without a title
        let dlg = win("", "#32770", "legacy.exe", "Fatal error", true);
        let f = WindowFilter {
            class: m("#32770"),
            ..Default::default()
        };
        assert!(f.is_match(&dlg));
    }

    #[test]
    fn hidden_and_excluded() {
        let hidden = win("Tray helper", "X", "a.exe", "", false);
        assert!(!WindowFilter::default().is_match(&hidden));
        assert!(
            WindowFilter {
                include_hidden: true,
                ..Default::default()
            }
            .is_match(&hidden)
        );
        let f = WindowFilter {
            exclude: vec![Matcher::new("tray", MatchMode::Substring, false).unwrap()],
            include_hidden: true,
            ..Default::default()
        };
        assert!(!f.is_match(&hidden));
    }

    #[test]
    fn own_console_window_is_skipped() {
        let console = win(
            r"C:\icinga\check_window.exe --title Fatal",
            "ConsoleWindowClass",
            "conhost.exe",
            "",
            true,
        );
        let f = WindowFilter {
            title: m("fatal"),
            own_marker: "check_window".into(),
            ..Default::default()
        };
        assert!(!f.is_match(&console));
    }

    #[test]
    fn json_round_trip() {
        let w = win("a", "b", "c.exe", "d", true);
        let s = serde_json::to_string(&w).unwrap();
        assert_eq!(serde_json::from_str::<WindowInfo>(&s).unwrap(), w);
    }

    #[test]
    fn cutting() {
        assert_eq!(cut("a\r\n b", 10), "a b");
        assert_eq!(cut("abcdef", 2), "ab…");
    }
}
