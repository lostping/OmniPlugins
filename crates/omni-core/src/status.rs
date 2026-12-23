//! Plugin states and their exit codes.

use std::fmt;

/// Result state of a check, as defined by the Nagios plugin API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum State {
    #[default]
    Ok,
    Warning,
    Critical,
    Unknown,
}

impl State {
    /// All states, in exit-code order.
    pub const ALL: [State; 4] = [State::Ok, State::Warning, State::Critical, State::Unknown];

    /// Process exit code (0 = OK, 1 = WARNING, 2 = CRITICAL, 3 = UNKNOWN).
    pub const fn exit_code(self) -> i32 {
        match self {
            State::Ok => 0,
            State::Warning => 1,
            State::Critical => 2,
            State::Unknown => 3,
        }
    }

    /// Upper-case label used in the status line.
    pub const fn label(self) -> &'static str {
        match self {
            State::Ok => "OK",
            State::Warning => "WARNING",
            State::Critical => "CRITICAL",
            State::Unknown => "UNKNOWN",
        }
    }

    /// State for an exit code; anything outside 0..=3 is `Unknown`.
    pub const fn from_exit_code(code: i32) -> State {
        match code {
            0 => State::Ok,
            1 => State::Warning,
            2 => State::Critical,
            _ => State::Unknown,
        }
    }

    /// Severity rank used by [`State::worst`]: OK < UNKNOWN < WARNING < CRITICAL
    /// (same order as `max_state_alt` in the monitoring-plugins project).
    pub const fn severity(self) -> u8 {
        match self {
            State::Ok => 0,
            State::Unknown => 1,
            State::Warning => 2,
            State::Critical => 3,
        }
    }

    /// The more severe of two states.
    #[must_use]
    pub const fn worst(self, other: State) -> State {
        if other.severity() > self.severity() {
            other
        } else {
            self
        }
    }

    /// The most severe state of an iterator; `Ok` if it is empty.
    pub fn worst_of<I: IntoIterator<Item = State>>(states: I) -> State {
        states.into_iter().fold(State::Ok, State::worst)
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Parses `ok`, `warning`, `critical`, `unknown` (case-insensitive, also `warn`/`crit`).
impl std::str::FromStr for State {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ok" => Ok(State::Ok),
            "warning" | "warn" => Ok(State::Warning),
            "critical" | "crit" => Ok(State::Critical),
            "unknown" => Ok(State::Unknown),
            other => Err(format!(
                "invalid state '{other}' (use ok, warning, critical, unknown)"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_state() {
        for s in State::ALL {
            assert_eq!(s.label().parse::<State>().unwrap(), s);
            assert_eq!(s.label().to_lowercase().parse::<State>().unwrap(), s);
        }
        assert_eq!("crit".parse::<State>().unwrap(), State::Critical);
        assert!("fine".parse::<State>().is_err());
    }

    #[test]
    fn exit_codes_round_trip() {
        for s in State::ALL {
            assert_eq!(State::from_exit_code(s.exit_code()), s);
        }
        assert_eq!(State::from_exit_code(-1), State::Unknown);
        assert_eq!(State::from_exit_code(4), State::Unknown);
    }

    #[test]
    fn labels() {
        assert_eq!(State::Ok.to_string(), "OK");
        assert_eq!(State::Critical.to_string(), "CRITICAL");
    }

    #[test]
    fn worst_order() {
        use State::*;
        assert_eq!(Ok.worst(Unknown), Unknown);
        assert_eq!(Unknown.worst(Warning), Warning);
        assert_eq!(Warning.worst(Critical), Critical);
        assert_eq!(Critical.worst(Ok), Critical);
        assert_eq!(State::worst_of([]), Ok);
        assert_eq!(State::worst_of([Ok, Warning, Unknown]), Warning);
    }
}
