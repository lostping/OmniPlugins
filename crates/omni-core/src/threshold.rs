//! Threshold ranges as defined by the Nagios plugin development guidelines.
//!
//! | Range     | Alert if value is …                       |
//! |-----------|-------------------------------------------|
//! | `10`      | `< 0` or `> 10` (outside `0..=10`)        |
//! | `10:`     | `< 10` (outside `10..=∞`)                 |
//! | `~:10`    | `> 10` (outside `-∞..=10`)                |
//! | `10:20`   | `< 10` or `> 20` (outside `10..=20`)      |
//! | `@10:20`  | `>= 10` and `<= 20` (inside `10..=20`)    |
//!
//! Bounds are inclusive, so a value equal to a bound never alerts (except with `@`).
//! An empty start (`:10`) means 0, like a missing start.

use std::error::Error;
use std::fmt::{self, Display};
use std::str::FromStr;

use crate::perfdata::format_number;
use crate::status::State;

/// Error while parsing a range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeError {
    input: String,
    reason: String,
}

impl RangeError {
    fn new(input: &str, reason: impl Into<String>) -> Self {
        Self {
            input: input.to_owned(),
            reason: reason.into(),
        }
    }
}

impl Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid threshold range '{}': {}",
            self.input, self.reason
        )
    }
}

impl Error for RangeError {}

/// A Nagios threshold range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// Lower bound; `f64::NEG_INFINITY` for `~`.
    pub start: f64,
    /// Upper bound; `f64::INFINITY` if omitted (`10:`).
    pub end: f64,
    /// `@` prefix: alert if the value is *inside* the range.
    pub inside: bool,
}

impl Range {
    /// Parses a range with plain numbers.
    pub fn parse(s: &str) -> Result<Self, RangeError> {
        Self::parse_with(s, |v| v.parse::<f64>().map_err(|e| e.to_string()))
    }

    /// Parses a range; each bound is converted by `value` (e.g. to allow `10GB`).
    pub fn parse_with<F>(s: &str, mut value: F) -> Result<Self, RangeError>
    where
        F: FnMut(&str) -> Result<f64, String>,
    {
        let input = s.trim();
        if input.is_empty() {
            return Err(RangeError::new(s, "empty"));
        }
        let (inside, body) = match input.strip_prefix('@') {
            Some(rest) => (true, rest.trim()),
            None => (false, input),
        };

        let mut bound = |text: &str, what: &str| -> Result<f64, RangeError> {
            let n = value(text.trim())
                .map_err(|e| RangeError::new(s, format!("{what} '{}': {e}", text.trim())))?;
            if n.is_finite() {
                Ok(n)
            } else {
                Err(RangeError::new(
                    s,
                    format!("{what} must be a finite number"),
                ))
            }
        };

        let (start, end) = match body.split_once(':') {
            None => (0.0, bound(body, "end")?),
            Some((start, end)) => {
                if end.contains(':') {
                    return Err(RangeError::new(s, "more than one ':'"));
                }
                let start = match start.trim() {
                    "~" => f64::NEG_INFINITY,
                    "" => 0.0,
                    t => bound(t, "start")?,
                };
                let end = match end.trim() {
                    "" => f64::INFINITY,
                    t => bound(t, "end")?,
                };
                (start, end)
            }
        };

        if start > end {
            return Err(RangeError::new(s, "start is greater than end"));
        }
        Ok(Self { start, end, inside })
    }

    /// `true` if `value` should raise an alert for this range.
    /// A NaN value always alerts (it cannot be compared sensibly).
    pub fn alerts(&self, value: f64) -> bool {
        if value.is_nan() {
            return true;
        }
        let within = value >= self.start && value <= self.end;
        if self.inside { within } else { !within }
    }
}

impl FromStr for Range {
    type Err = RangeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Normalised form, also used in perfdata (`~:10`, `10:`, `@5:10`, `10`).
impl Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.inside {
            f.write_str("@")?;
        }
        let end = if self.end.is_finite() {
            format_number(self.end)
        } else {
            String::new()
        };
        if self.start == 0.0 && self.end.is_finite() {
            return f.write_str(&end);
        }
        let start = if self.start.is_finite() {
            format_number(self.start)
        } else {
            "~".to_owned()
        };
        write!(f, "{start}:{end}")
    }
}

/// Warning and critical range of a check.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Thresholds {
    pub warning: Option<Range>,
    pub critical: Option<Range>,
}

impl Thresholds {
    pub fn new(warning: Option<Range>, critical: Option<Range>) -> Self {
        Self { warning, critical }
    }

    /// Parses optional warning/critical strings (plain numbers).
    pub fn parse(warning: Option<&str>, critical: Option<&str>) -> Result<Self, RangeError> {
        Ok(Self {
            warning: warning.map(Range::parse).transpose()?,
            critical: critical.map(Range::parse).transpose()?,
        })
    }

    /// CRITICAL if the critical range alerts, else WARNING if the warning range alerts, else OK.
    pub fn evaluate(&self, value: f64) -> State {
        if self.critical.is_some_and(|r| r.alerts(value)) {
            State::Critical
        } else if self.warning.is_some_and(|r| r.alerts(value)) {
            State::Warning
        } else {
            State::Ok
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> Range {
        Range::parse(s).unwrap()
    }

    #[test]
    fn plain_end() {
        let x = r("10");
        assert!(x.alerts(-0.1));
        assert!(!x.alerts(0.0));
        assert!(!x.alerts(10.0));
        assert!(x.alerts(10.000_001));
    }

    #[test]
    fn open_end() {
        let x = r("10:");
        assert!(x.alerts(9.99));
        assert!(!x.alerts(10.0));
        assert!(!x.alerts(1e12));
    }

    #[test]
    fn negative_infinity_start() {
        let x = r("~:10");
        assert!(!x.alerts(-1e12));
        assert!(!x.alerts(10.0));
        assert!(x.alerts(11.0));
    }

    #[test]
    fn between() {
        let x = r("10:20");
        assert!(x.alerts(9.0));
        assert!(!x.alerts(10.0));
        assert!(!x.alerts(20.0));
        assert!(x.alerts(21.0));
    }

    #[test]
    fn inside() {
        let x = r("@10:20");
        assert!(!x.alerts(9.0));
        assert!(x.alerts(10.0));
        assert!(x.alerts(15.0));
        assert!(x.alerts(20.0));
        assert!(!x.alerts(21.0));
    }

    #[test]
    fn empty_start_is_zero_and_whitespace_ok() {
        assert_eq!(r(":10"), r("10"));
        assert_eq!(
            r(" @ 1.5 : 2.5 "),
            Range {
                start: 1.5,
                end: 2.5,
                inside: true
            }
        );
        assert_eq!(
            r("-5:-1"),
            Range {
                start: -5.0,
                end: -1.0,
                inside: false
            }
        );
    }

    #[test]
    fn unbounded_never_alerts() {
        let x = r("~:");
        assert!(!x.alerts(-1e300));
        assert!(!x.alerts(1e300));
    }

    #[test]
    fn nan_always_alerts() {
        assert!(r("10").alerts(f64::NAN));
        assert!(r("@10:20").alerts(f64::NAN));
    }

    #[test]
    fn invalid() {
        for bad in [
            "", " ", "@", "abc", "10:5", "1:2:3", "inf", "NaN", "~", "10:x", "~10",
        ] {
            assert!(Range::parse(bad).is_err(), "should reject {bad:?}");
        }
        let msg = Range::parse("10:5").unwrap_err().to_string();
        assert_eq!(
            msg,
            "invalid threshold range '10:5': start is greater than end"
        );
    }

    #[test]
    fn display_normalised() {
        for (input, out) in [
            ("10", "10"),
            ("0:10", "10"),
            (":10", "10"),
            ("10:", "10:"),
            ("~:10", "~:10"),
            ("~:", "~:"),
            ("0:", "0:"),
            ("10:20", "10:20"),
            ("@10:20", "@10:20"),
            ("@5", "@5"),
            ("1.50:2", "1.5:2"),
        ] {
            assert_eq!(r(input).to_string(), out, "input {input:?}");
            assert_eq!(r(out), r(input), "round trip {input:?}");
        }
    }

    #[test]
    fn parse_with_custom_values() {
        let x = Range::parse_with("1k:2k", |v| {
            v.strip_suffix('k')
                .ok_or_else(|| "missing k".to_owned())?
                .parse::<f64>()
                .map(|n| n * 1000.0)
                .map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(
            x,
            Range {
                start: 1000.0,
                end: 2000.0,
                inside: false
            }
        );
        assert!(Range::parse_with("5", |_| Err("nope".to_owned())).is_err());
    }

    #[test]
    fn thresholds_evaluate() {
        let t = Thresholds::parse(Some("80"), Some("90")).unwrap();
        assert_eq!(t.evaluate(50.0), State::Ok);
        assert_eq!(t.evaluate(80.0), State::Ok);
        assert_eq!(t.evaluate(80.1), State::Warning);
        assert_eq!(t.evaluate(90.0), State::Warning);
        assert_eq!(t.evaluate(90.1), State::Critical);
        assert_eq!(t.evaluate(-1.0), State::Critical);
    }

    #[test]
    fn thresholds_minimum_mode() {
        // "at least 2 processes": warn below 2, crit below 1
        let t = Thresholds::parse(Some("2:"), Some("1:")).unwrap();
        assert_eq!(t.evaluate(3.0), State::Ok);
        assert_eq!(t.evaluate(2.0), State::Ok);
        assert_eq!(t.evaluate(1.0), State::Warning);
        assert_eq!(t.evaluate(0.0), State::Critical);
    }

    #[test]
    fn thresholds_partial() {
        assert_eq!(Thresholds::default().evaluate(1e9), State::Ok);
        let only_crit = Thresholds::parse(None, Some("5")).unwrap();
        assert_eq!(only_crit.evaluate(6.0), State::Critical);
        assert_eq!(only_crit.evaluate(5.0), State::Ok);
        assert!(Thresholds::parse(Some("x"), None).is_err());
    }
}
