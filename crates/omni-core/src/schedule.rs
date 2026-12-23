//! Suppressing a check on certain weekdays or outside time windows.
//!
//! - `--skip-weekday Sat,Sun` or `--skip-weekday Fri-Mon`: no check on these days.
//! - `--only-between 08:00-18:00,22:00-02:00`: check only inside one of the windows.
//!   A window runs from its start (inclusive) to its end (exclusive) and may cross
//!   midnight. `24:00` is allowed as end.
//!
//! When suppressed, the plugin reports OK with the reason and skips the actual check
//! (same behaviour as the legacy plugins). All times are local time.

use std::error::Error;
use std::fmt::{self, Display};

use jiff::civil::{DateTime, Weekday};

const MINUTES_PER_DAY: u16 = 24 * 60;

/// Error while parsing a weekday list or time window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleError(String);

impl Display for ScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for ScheduleError {}

fn err(msg: impl Into<String>) -> ScheduleError {
    ScheduleError(msg.into())
}

/// A daily time window `start-end` in minutes since midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeWindow {
    start: u16,
    end: u16,
}

impl TimeWindow {
    /// Parses `HH:MM-HH:MM`.
    pub fn parse(s: &str) -> Result<Self, ScheduleError> {
        let (a, b) = s
            .split_once('-')
            .ok_or_else(|| err(format!("invalid time window '{s}': expected HH:MM-HH:MM")))?;
        let start = parse_time(a, false).map_err(|e| err(format!("time window '{s}': {e}")))?;
        let end = parse_time(b, true).map_err(|e| err(format!("time window '{s}': {e}")))?;
        if start % MINUTES_PER_DAY == end % MINUTES_PER_DAY {
            return Err(err(format!("time window '{s}': start and end must differ")));
        }
        Ok(Self { start, end })
    }

    /// `true` if `minute` (since midnight) lies inside the window.
    pub fn contains(&self, minute: u16) -> bool {
        if self.start < self.end {
            minute >= self.start && minute < self.end
        } else {
            // crosses midnight, e.g. 22:00-02:00
            minute >= self.start || minute < self.end
        }
    }
}

impl Display for TimeWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}:{:02}-{:02}:{:02}",
            self.start / 60,
            self.start % 60,
            self.end / 60,
            self.end % 60
        )
    }
}

/// Parses `H:MM` / `HH:MM`; `24:00` only if `allow_24` is set.
fn parse_time(s: &str, allow_24: bool) -> Result<u16, String> {
    let s = s.trim();
    let (h, m) = s
        .split_once(':')
        .ok_or_else(|| format!("invalid time '{s}': expected HH:MM"))?;
    let digits = |t: &str| !t.is_empty() && t.len() <= 2 && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(h) || m.len() != 2 || !digits(m) {
        return Err(format!("invalid time '{s}': expected HH:MM"));
    }
    let h: u16 = h.parse().map_err(|_| format!("invalid hour in '{s}'"))?;
    let m: u16 = m.parse().map_err(|_| format!("invalid minute in '{s}'"))?;
    if m > 59 {
        return Err(format!("invalid minute in '{s}'"));
    }
    match h {
        0..=23 => Ok(h * 60 + m),
        24 if allow_24 && m == 0 => Ok(MINUTES_PER_DAY),
        _ => Err(format!("invalid hour in '{s}'")),
    }
}

fn parse_weekday(s: &str) -> Result<Weekday, ScheduleError> {
    let t = s.trim().to_ascii_lowercase();
    let day = match t.as_str() {
        "mon" | "monday" => Weekday::Monday,
        "tue" | "tuesday" => Weekday::Tuesday,
        "wed" | "wednesday" => Weekday::Wednesday,
        "thu" | "thursday" => Weekday::Thursday,
        "fri" | "friday" => Weekday::Friday,
        "sat" | "saturday" => Weekday::Saturday,
        "sun" | "sunday" => Weekday::Sunday,
        _ => return Err(err(format!("invalid weekday '{}': use Mon..Sun", s.trim()))),
    };
    Ok(day)
}

/// Day names in the output.
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// Position in the week, Monday = 0.
fn index(day: Weekday) -> usize {
    usize::from(day.to_monday_zero_offset().unsigned_abs())
}

/// Weekday exclusions plus time windows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Schedule {
    /// Monday first.
    skip: [bool; 7],
    windows: Vec<TimeWindow>,
}

impl Schedule {
    /// Parses the two options; `None` or empty means "no restriction".
    ///
    /// - `skip_weekdays`: comma separated days or ranges (`Sat,Sun`, `Mon-Fri`, `Fri-Mon`).
    /// - `only_between`: comma separated windows (`08:00-12:00,13:00-18:00`).
    pub fn parse(
        skip_weekdays: Option<&str>,
        only_between: Option<&str>,
    ) -> Result<Self, ScheduleError> {
        let mut schedule = Self::default();

        for item in list(skip_weekdays) {
            match item.split_once('-') {
                None => schedule.skip[index(parse_weekday(item)?)] = true,
                Some((a, b)) => {
                    let mut day = parse_weekday(a)?;
                    let last = parse_weekday(b)?;
                    loop {
                        schedule.skip[index(day)] = true;
                        if day == last {
                            break;
                        }
                        day = day.next();
                    }
                }
            }
        }
        if schedule.skip.iter().all(|&s| s) {
            return Err(err("all weekdays are skipped; the check would never run"));
        }

        for item in list(only_between) {
            schedule.windows.push(TimeWindow::parse(item)?);
        }
        Ok(schedule)
    }

    /// `true` if no restriction is configured.
    pub fn is_unrestricted(&self) -> bool {
        !self.skip.iter().any(|&s| s) && self.windows.is_empty()
    }

    /// Returns the reason if the check must be suppressed at `now`, else `None`.
    pub fn suppressed_at(&self, now: DateTime) -> Option<String> {
        let day = now.weekday();
        if self.skip[index(day)] {
            return Some(format!("check suppressed on {}", DAYS[index(day)]));
        }
        if self.windows.is_empty() {
            return None;
        }
        let part = |v: i8| u16::from(v.unsigned_abs()); // never negative
        let minute = part(now.hour()) * 60 + part(now.minute());
        if self.windows.iter().any(|w| w.contains(minute)) {
            None
        } else {
            let list: Vec<String> = self.windows.iter().map(ToString::to_string).collect();
            Some(format!("check suppressed outside of {}", list.join(", ")))
        }
    }

    /// Same as [`Schedule::suppressed_at`] for the current local time.
    pub fn suppressed_now(&self) -> Option<String> {
        self.suppressed_at(jiff::ZonedDateTime::now().datetime())
    }
}

fn list(s: Option<&str>) -> impl Iterator<Item = &str> {
    s.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-09 is a Monday.
    fn at(day_offset: i8, h: i8, m: i8) -> DateTime {
        jiff::civil::date(2026, 11, 9 + day_offset).at(h, m, 0, 0)
    }

    #[test]
    fn no_restriction() {
        let s = Schedule::parse(None, Some(" ")).unwrap();
        assert!(s.is_unrestricted());
        assert_eq!(s.suppressed_at(at(0, 3, 0)), None);
    }

    #[test]
    fn weekdays() {
        let s = Schedule::parse(Some("sat, Sunday"), None).unwrap();
        assert_eq!(s.suppressed_at(at(4, 12, 0)), None); // Fri
        assert_eq!(
            s.suppressed_at(at(5, 12, 0)).unwrap(),
            "check suppressed on Sat"
        );
        assert!(s.suppressed_at(at(6, 0, 0)).is_some()); // Sun
    }

    #[test]
    fn weekday_ranges_wrap() {
        let s = Schedule::parse(Some("Fri-Mon"), None).unwrap();
        let skipped: Vec<bool> = (0..7)
            .map(|d| s.suppressed_at(at(d, 12, 0)).is_some())
            .collect();
        // Mon Tue Wed Thu Fri Sat Sun
        assert_eq!(skipped, [true, false, false, false, true, true, true]);
    }

    #[test]
    fn all_days_rejected() {
        assert!(Schedule::parse(Some("Mon-Sun"), None).is_err());
        assert!(Schedule::parse(Some("Tue-Mon"), None).is_err());
        assert!(Schedule::parse(Some("Mo"), None).is_err());
        assert!(Schedule::parse(Some("Mon-"), None).is_err());
    }

    #[test]
    fn window_bounds() {
        let s = Schedule::parse(None, Some("08:00-18:00")).unwrap();
        assert!(s.suppressed_at(at(0, 7, 59)).is_some());
        assert_eq!(s.suppressed_at(at(0, 8, 0)), None);
        assert_eq!(s.suppressed_at(at(0, 17, 59)), None);
        assert_eq!(
            s.suppressed_at(at(0, 18, 0)).unwrap(),
            "check suppressed outside of 08:00-18:00"
        );
    }

    #[test]
    fn window_over_midnight_and_multiple() {
        let s = Schedule::parse(None, Some("22:00-02:00, 9:30-10:00")).unwrap();
        assert_eq!(s.suppressed_at(at(0, 23, 0)), None);
        assert_eq!(s.suppressed_at(at(0, 0, 0)), None);
        assert_eq!(s.suppressed_at(at(0, 1, 59)), None);
        assert!(s.suppressed_at(at(0, 2, 0)).is_some());
        assert_eq!(s.suppressed_at(at(0, 9, 30)), None);
        assert!(s.suppressed_at(at(0, 10, 0)).is_some());
    }

    #[test]
    fn end_24() {
        let s = Schedule::parse(None, Some("20:00-24:00")).unwrap();
        assert_eq!(s.suppressed_at(at(0, 23, 59)), None);
        assert!(s.suppressed_at(at(0, 0, 0)).is_some());
        let s = Schedule::parse(None, Some("00:00-24:00"));
        assert!(s.is_err(), "00:00-24:00 has equal start and end");
    }

    #[test]
    fn weekday_and_window_combined() {
        let s = Schedule::parse(Some("Sun"), Some("08:00-18:00")).unwrap();
        assert!(s.suppressed_at(at(6, 12, 0)).unwrap().contains("Sun"));
        assert_eq!(s.suppressed_at(at(1, 12, 0)), None);
        assert!(s.suppressed_at(at(1, 20, 0)).is_some());
    }

    #[test]
    fn invalid_windows() {
        for bad in [
            "8-18",
            "08:00",
            "08:00-08:00",
            "25:00-26:00",
            "08:60-09:00",
            "24:00-02:00",
            "08:0-09:00",
            "a:00-b:00",
            "08:00-24:01",
            "-1:00-02:00",
        ] {
            assert!(
                Schedule::parse(None, Some(bad)).is_err(),
                "should reject {bad:?}"
            );
        }
    }

    #[test]
    fn window_display() {
        assert_eq!(
            TimeWindow::parse("8:05-24:00").unwrap().to_string(),
            "08:05-24:00"
        );
    }
}
