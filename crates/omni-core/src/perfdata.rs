//! Performance data as defined by the Nagios plugin development guidelines.
//!
//! ```text
//! 'label'=value[UOM];[warn];[crit];[min];[max]
//! ```
//!
//! - The label is always quoted; a `'` inside is doubled, `=` is replaced by `_`
//!   (it cannot be escaped).
//! - Numbers use `.` as decimal separator, never an exponent, at most 6 decimals,
//!   trailing zeros removed. A value that is not finite is written as `U` (unknown).
//! - Trailing empty fields are dropped, so `min`/`max` can be given without `warn`/`crit`.

use std::fmt::{self, Display};

/// Unit of measurement (UOM) allowed by the specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unit {
    /// Plain number (no unit).
    #[default]
    None,
    Seconds,
    Milliseconds,
    Microseconds,
    Percent,
    Bytes,
    Kilobytes,
    Megabytes,
    Gigabytes,
    Terabytes,
    /// Continuous counter (e.g. bytes sent since boot).
    Counter,
}

impl Unit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Unit::None => "",
            Unit::Seconds => "s",
            Unit::Milliseconds => "ms",
            Unit::Microseconds => "us",
            Unit::Percent => "%",
            Unit::Bytes => "B",
            Unit::Kilobytes => "KB",
            Unit::Megabytes => "MB",
            Unit::Gigabytes => "GB",
            Unit::Terabytes => "TB",
            Unit::Counter => "c",
        }
    }
}

impl Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One performance data item.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfData {
    label: String,
    value: f64,
    unit: Unit,
    warn: Option<String>,
    crit: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
}

impl PerfData {
    pub fn new(label: impl Into<String>, value: f64, unit: Unit) -> Self {
        Self {
            label: label.into(),
            value,
            unit,
            warn: None,
            crit: None,
            min: None,
            max: None,
        }
    }

    /// Warning threshold, usually a range such as `10`, `10:` or `@5:10`.
    #[must_use]
    pub fn warn(mut self, range: impl Display) -> Self {
        self.warn = Some(range.to_string());
        self
    }

    /// Critical threshold, usually a range such as `10`, `10:` or `@5:10`.
    #[must_use]
    pub fn crit(mut self, range: impl Display) -> Self {
        self.crit = Some(range.to_string());
        self
    }

    #[must_use]
    pub fn min(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }

    #[must_use]
    pub fn max(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }

    /// Sets warn/crit from the given thresholds (unset ones stay empty).
    #[must_use]
    pub fn thresholds(mut self, t: &crate::threshold::Thresholds) -> Self {
        self.warn = t.warning.map(|r| r.to_string());
        self.crit = t.critical.map(|r| r.to_string());
        self
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn value(&self) -> f64 {
        self.value
    }
}

/// Formats a number for perfdata: invariant, no exponent, max. 6 decimals.
pub fn format_number(n: f64) -> String {
    if !n.is_finite() {
        return "U".to_owned();
    }
    let s = format!("{n:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

fn quote_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len() + 2);
    out.push('\'');
    for c in label.chars() {
        match c {
            '\'' => out.push_str("''"),
            '=' => out.push('_'),
            '|' => out.push(' '),
            _ if c.is_control() => out.push(' '),
            _ => out.push(c),
        }
    }
    out.push('\'');
    out
}

impl Display for PerfData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields = [
            self.warn.clone().unwrap_or_default(),
            self.crit.clone().unwrap_or_default(),
            self.min.map(format_number).unwrap_or_default(),
            self.max.map(format_number).unwrap_or_default(),
        ];
        let used = fields
            .iter()
            .rposition(|s| !s.is_empty())
            .map_or(0, |i| i + 1);

        write!(
            f,
            "{}={}",
            quote_label(&self.label),
            format_number(self.value)
        )?;
        // `U` (unknown value) must not carry a unit.
        if self.value.is_finite() {
            write!(f, "{}", self.unit)?;
        }
        for field in &fields[..used] {
            write!(f, ";{field}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(5.0), "5");
        assert_eq!(format_number(1.5), "1.5");
        assert_eq!(format_number(1.0 / 3.0), "0.333333");
        assert_eq!(format_number(-2.25), "-2.25");
        assert_eq!(format_number(1e21), "1000000000000000000000");
        assert_eq!(format_number(1e-9), "0");
        assert_eq!(format_number(f64::NAN), "U");
        assert_eq!(format_number(f64::INFINITY), "U");
    }

    #[test]
    fn minimal() {
        assert_eq!(
            PerfData::new("count", 3.0, Unit::None).to_string(),
            "'count'=3"
        );
    }

    #[test]
    fn full() {
        let p = PerfData::new("used", 42.5, Unit::Percent)
            .warn("80")
            .crit("90")
            .min(0.0)
            .max(100.0);
        assert_eq!(p.to_string(), "'used'=42.5%;80;90;0;100");
    }

    #[test]
    fn min_max_without_thresholds() {
        let p = PerfData::new("free", 10.0, Unit::Gigabytes)
            .min(0.0)
            .max(500.0);
        assert_eq!(p.to_string(), "'free'=10GB;;;0;500");
    }

    #[test]
    fn only_crit() {
        let p = PerfData::new("age", 61.0, Unit::Seconds).crit("60");
        assert_eq!(p.to_string(), "'age'=61s;;60");
    }

    #[test]
    fn label_escaping() {
        let p = PerfData::new("it's a=b|c", 1.0, Unit::Bytes);
        assert_eq!(p.to_string(), "'it''s a_b c'=1B");
    }

    #[test]
    fn unknown_value_has_no_unit() {
        let p = PerfData::new("rtt", f64::NAN, Unit::Milliseconds).warn("100");
        assert_eq!(p.to_string(), "'rtt'=U;100");
    }

    #[test]
    fn units_are_spec_case() {
        let all = [
            (Unit::Seconds, "s"),
            (Unit::Milliseconds, "ms"),
            (Unit::Microseconds, "us"),
            (Unit::Percent, "%"),
            (Unit::Bytes, "B"),
            (Unit::Kilobytes, "KB"),
            (Unit::Megabytes, "MB"),
            (Unit::Gigabytes, "GB"),
            (Unit::Terabytes, "TB"),
            (Unit::Counter, "c"),
        ];
        for (u, s) in all {
            assert_eq!(u.as_str(), s);
        }
    }
}
