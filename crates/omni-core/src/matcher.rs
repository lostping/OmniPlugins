//! Text matching: substring, exact, regex or glob; case-insensitive by default.

use std::error::Error;
use std::fmt::{self, Display};
use std::str::FromStr;

use globset::{GlobBuilder, GlobMatcher};
use regex::{Regex, RegexBuilder};

/// How a pattern is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatchMode {
    /// Pattern occurs anywhere in the text.
    #[default]
    Substring,
    /// Whole text equals the pattern.
    Exact,
    /// Regular expression (Rust `regex` syntax), matched anywhere unless anchored.
    Regex,
    /// Shell glob (`*`, `?`, `[abc]`, `{a,b}`) against the whole text.
    Glob,
}

impl MatchMode {
    pub const VARIANTS: [&'static str; 4] = ["substring", "exact", "regex", "glob"];
}

impl FromStr for MatchMode {
    type Err = MatcherError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "substring" | "contains" => Ok(MatchMode::Substring),
            "exact" => Ok(MatchMode::Exact),
            "regex" => Ok(MatchMode::Regex),
            "glob" => Ok(MatchMode::Glob),
            other => Err(MatcherError(format!(
                "invalid match mode '{other}' (use {})",
                MatchMode::VARIANTS.join(", ")
            ))),
        }
    }
}

impl Display for MatchMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let i = match self {
            MatchMode::Substring => 0,
            MatchMode::Exact => 1,
            MatchMode::Regex => 2,
            MatchMode::Glob => 3,
        };
        f.write_str(MatchMode::VARIANTS[i])
    }
}

/// Invalid pattern or mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatcherError(String);

impl Display for MatcherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for MatcherError {}

#[derive(Debug, Clone)]
enum Inner {
    Substring(String),
    Exact(String),
    Regex(Regex),
    Glob(GlobMatcher),
}

/// A compiled pattern.
#[derive(Debug, Clone)]
pub struct Matcher {
    pattern: String,
    mode: MatchMode,
    case_sensitive: bool,
    inner: Inner,
}

impl Matcher {
    /// Compiles `pattern`; invalid regex/glob syntax is reported here, not at match time.
    pub fn new(pattern: &str, mode: MatchMode, case_sensitive: bool) -> Result<Self, MatcherError> {
        let fold = |s: &str| {
            if case_sensitive {
                s.to_owned()
            } else {
                s.to_lowercase()
            }
        };
        let inner = match mode {
            MatchMode::Substring => Inner::Substring(fold(pattern)),
            MatchMode::Exact => Inner::Exact(fold(pattern)),
            MatchMode::Regex => Inner::Regex(
                RegexBuilder::new(pattern)
                    .case_insensitive(!case_sensitive)
                    .build()
                    .map_err(|e| MatcherError(format!("invalid regex '{pattern}': {e}")))?,
            ),
            MatchMode::Glob => Inner::Glob(
                GlobBuilder::new(pattern)
                    .case_insensitive(!case_sensitive)
                    .literal_separator(false)
                    .build()
                    .map_err(|e| MatcherError(format!("invalid glob '{pattern}': {e}")))?
                    .compile_matcher(),
            ),
        };
        Ok(Self {
            pattern: pattern.to_owned(),
            mode,
            case_sensitive,
            inner,
        })
    }

    pub fn is_match(&self, text: &str) -> bool {
        let fold = || {
            if self.case_sensitive {
                text.to_owned()
            } else {
                text.to_lowercase()
            }
        };
        match &self.inner {
            Inner::Substring(p) => fold().contains(p.as_str()),
            Inner::Exact(p) => fold() == *p,
            Inner::Regex(r) => r.is_match(text),
            Inner::Glob(g) => g.is_match(text),
        }
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    pub fn mode(&self) -> MatchMode {
        self.mode
    }
}

impl Display for Matcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} '{}'", self.mode, self.pattern)
    }
}

/// Include/exclude lists: a text matches if it matches any include (or there is none)
/// and no exclude.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub include: Vec<Matcher>,
    pub exclude: Vec<Matcher>,
}

impl Filter {
    pub fn new(
        include: &[String],
        exclude: &[String],
        mode: MatchMode,
        case_sensitive: bool,
    ) -> Result<Self, MatcherError> {
        let build = |list: &[String]| {
            list.iter()
                .map(|p| Matcher::new(p, mode, case_sensitive))
                .collect::<Result<Vec<_>, _>>()
        };
        Ok(Self {
            include: build(include)?,
            exclude: build(exclude)?,
        })
    }

    pub fn is_match(&self, text: &str) -> bool {
        (self.include.is_empty() || self.include.iter().any(|m| m.is_match(text)))
            && !self.exclude.iter().any(|m| m.is_match(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(p: &str, mode: MatchMode) -> Matcher {
        Matcher::new(p, mode, false).unwrap()
    }

    #[test]
    fn substring_case_insensitive() {
        let x = m("Fatal", MatchMode::Substring);
        assert!(x.is_match("A FATAL error"));
        assert!(x.is_match("fatal"));
        assert!(!x.is_match("fat al"));
        assert!(m("ÄRGER", MatchMode::Substring).is_match("großer ärger"));
    }

    #[test]
    fn case_sensitive() {
        let x = Matcher::new("Fatal", MatchMode::Substring, true).unwrap();
        assert!(x.is_match("Fatal error"));
        assert!(!x.is_match("fatal error"));
        let r = Matcher::new("^Err", MatchMode::Regex, true).unwrap();
        assert!(!r.is_match("error"));
    }

    #[test]
    fn exact() {
        let x = m("sqlservr.exe", MatchMode::Exact);
        assert!(x.is_match("SQLSERVR.EXE"));
        assert!(!x.is_match("sqlservr.exe.bak"));
    }

    #[test]
    fn regex() {
        let x = m(r"error \d{3}", MatchMode::Regex);
        assert!(x.is_match("Fatal ERROR 500 occurred"));
        assert!(!x.is_match("error 12"));
        let err = Matcher::new("(", MatchMode::Regex, false)
            .unwrap_err()
            .to_string();
        assert!(err.starts_with("invalid regex '('"), "{err}");
    }

    #[test]
    fn glob() {
        let x = m("app_*.log", MatchMode::Glob);
        assert!(x.is_match("APP_2026.LOG"));
        assert!(!x.is_match("app_2026.log.1"));
        assert!(m("*.{log,txt}", MatchMode::Glob).is_match("a.txt"));
        assert!(Matcher::new("[a", MatchMode::Glob, false).is_err());
    }

    #[test]
    fn modes_parse() {
        for v in MatchMode::VARIANTS {
            assert_eq!(v.parse::<MatchMode>().unwrap().to_string(), v);
        }
        assert_eq!("REGEX".parse::<MatchMode>().unwrap(), MatchMode::Regex);
        assert!("fuzzy".parse::<MatchMode>().is_err());
    }

    #[test]
    fn filter() {
        let f = Filter::new(
            &["java".to_owned(), "python".to_owned()],
            &["test".to_owned()],
            MatchMode::Substring,
            false,
        )
        .unwrap();
        assert!(f.is_match("java -jar app.jar"));
        assert!(f.is_match("Python3 run.py"));
        assert!(!f.is_match("java -jar test.jar"));
        assert!(!f.is_match("node"));
        assert!(Filter::default().is_match("anything"));
    }
}
