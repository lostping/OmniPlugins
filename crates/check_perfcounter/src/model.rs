//! Sample reduction, aggregation and evaluation (independent of PDH for testability).

// Only the tests use some of these items on other systems; the program itself is Windows-only.
#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::BTreeMap;

/// How several samples of one instance become one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Reduce {
    Avg,
    Median,
    Min,
    Max,
    Last,
}

/// How several instances (wildcard) become one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Aggregate {
    /// Evaluate every instance on its own
    None,
    Sum,
    Avg,
    Min,
    Max,
}

#[allow(clippy::cast_precision_loss)]
fn avg(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn min(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}

fn max(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

/// Reduces samples; `None` for an empty list.
pub fn reduce(samples: &[f64], how: Reduce) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    Some(match how {
        Reduce::Avg => avg(samples),
        Reduce::Min => min(samples),
        Reduce::Max => max(samples),
        Reduce::Last => *samples.last()?,
        Reduce::Median => {
            let mut s = samples.to_vec();
            s.sort_by(f64::total_cmp);
            let mid = s.len() / 2;
            if s.len().is_multiple_of(2) {
                f64::midpoint(s[mid - 1], s[mid])
            } else {
                s[mid]
            }
        }
    })
}

/// Combines instance values; `None` keeps them separate.
pub fn aggregate(values: &BTreeMap<String, f64>, how: Aggregate) -> Option<f64> {
    let v: Vec<f64> = values.values().copied().collect();
    if v.is_empty() {
        return None;
    }
    match how {
        Aggregate::None => None,
        Aggregate::Sum => Some(v.iter().sum()),
        Aggregate::Avg => Some(avg(&v)),
        Aggregate::Min => Some(min(&v)),
        Aggregate::Max => Some(max(&v)),
    }
}

/// Counter path with the instance filled in: `\Process(*)\X` + `w3wp` → `\Process(w3wp)\X`.
pub fn instance_label(path: &str, instance: &str) -> String {
    if instance.is_empty() {
        return path.to_owned();
    }
    match (path.find('('), path.find(')')) {
        (Some(open), Some(close)) if open < close => {
            format!("{}({instance}){}", &path[..open], &path[close + 1..])
        }
        _ => format!("{path} [{instance}]"),
    }
}

/// Rounds to 4 decimals for display.
pub fn round(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reducing() {
        let s = [4.0, 1.0, 3.0, 2.0];
        assert_eq!(reduce(&s, Reduce::Avg), Some(2.5));
        assert_eq!(reduce(&s, Reduce::Median), Some(2.5));
        assert_eq!(reduce(&[5.0, 1.0, 3.0], Reduce::Median), Some(3.0));
        assert_eq!(reduce(&s, Reduce::Min), Some(1.0));
        assert_eq!(reduce(&s, Reduce::Max), Some(4.0));
        assert_eq!(reduce(&s, Reduce::Last), Some(2.0));
        assert_eq!(reduce(&[], Reduce::Avg), None);
    }

    #[test]
    fn aggregating() {
        let m = BTreeMap::from([("a".to_owned(), 1.0), ("b".to_owned(), 3.0)]);
        assert_eq!(aggregate(&m, Aggregate::Sum), Some(4.0));
        assert_eq!(aggregate(&m, Aggregate::Avg), Some(2.0));
        assert_eq!(aggregate(&m, Aggregate::Min), Some(1.0));
        assert_eq!(aggregate(&m, Aggregate::Max), Some(3.0));
        assert_eq!(aggregate(&m, Aggregate::None), None);
        assert_eq!(aggregate(&BTreeMap::new(), Aggregate::Sum), None);
    }

    #[test]
    fn labels() {
        assert_eq!(
            instance_label(r"\Process(*)\Working Set", "w3wp#1"),
            r"\Process(w3wp#1)\Working Set"
        );
        assert_eq!(
            instance_label(r"\Memory\Available MBytes", ""),
            r"\Memory\Available MBytes"
        );
        assert_eq!(
            instance_label(r"\Memory\Available MBytes", "x"),
            r"\Memory\Available MBytes [x]"
        );
    }
}
