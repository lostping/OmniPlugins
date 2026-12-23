//! Service records and their evaluation (independent of the Windows and systemd APIs for
//! testability).

// Only the tests use these types on other systems; the program runs on Windows and Linux.
#![cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]

use std::fmt;

use omni_core::{Matcher, State};

/// Current state of a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Windows and Linux each construct only part of the variants.
#[allow(dead_code)]
pub enum SvcState {
    Stopped,
    StartPending,
    StopPending,
    Running,
    ContinuePending,
    PausePending,
    Paused,
    /// systemd: the unit failed (crash, bad exit code, start timeout …)
    Failed,
    /// systemd: reloading or refreshing
    Reloading,
    /// systemd: in maintenance (e.g. cleaning up)
    Maintenance,
    /// systemd: inactive oneshot service whose last run succeeded
    Finished,
    /// systemd: inactive because a start condition (`Condition…=`) was not met
    Skipped,
    /// systemd: inactive, started on demand by an active socket/timer/path unit or D-Bus
    Idle,
    /// systemd: a state this program does not know
    Unknown,
}

impl SvcState {
    /// Value of `dwCurrentState` (`SERVICE_STOPPED` = 1 … `SERVICE_PAUSED` = 7).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn from_raw(v: u32) -> Option<Self> {
        Some(match v {
            1 => Self::Stopped,
            2 => Self::StartPending,
            3 => Self::StopPending,
            4 => Self::Running,
            5 => Self::ContinuePending,
            6 => Self::PausePending,
            7 => Self::Paused,
            _ => return None,
        })
    }
}

impl fmt::Display for SvcState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stopped => "stopped",
            Self::StartPending => "start pending",
            Self::StopPending => "stop pending",
            Self::Running => "running",
            Self::ContinuePending => "continue pending",
            Self::PausePending => "pause pending",
            Self::Paused => "paused",
            Self::Failed => "failed",
            Self::Reloading => "reloading",
            Self::Maintenance => "maintenance",
            Self::Finished => "finished",
            Self::Skipped => "skipped (condition not met)",
            Self::Idle => "waiting for activation",
            Self::Unknown => "unknown",
        })
    }
}

/// Start type of a service.
#[derive(Debug, Clone, PartialEq, Eq)]
// Windows and Linux each construct only part of the variants.
#[allow(dead_code)]
pub enum StartType {
    Boot,
    System,
    Auto {
        delayed: bool,
        trigger: bool,
    },
    Manual {
        trigger: bool,
    },
    Disabled,
    Unknown,
    /// systemd unit file state (`enabled`, `static`, `masked` …)
    Unit(String),
}

impl fmt::Display for StartType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Boot => "boot",
            Self::System => "system",
            Self::Auto {
                delayed: true,
                trigger: true,
            } => "auto (delayed, trigger)",
            Self::Auto {
                delayed: true,
                trigger: false,
            } => "auto (delayed)",
            Self::Auto {
                delayed: false,
                trigger: true,
            } => "auto (trigger)",
            Self::Auto { .. } => "auto",
            Self::Manual { trigger: true } => "manual (trigger)",
            Self::Manual { trigger: false } => "manual",
            Self::Disabled => "disabled",
            Self::Unknown => "unknown",
            Self::Unit(state) if state.is_empty() => "unknown",
            Self::Unit(state) => state,
        };
        f.write_str(s)
    }
}

/// One Windows service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub display: String,
    pub state: SvcState,
    pub start: StartType,
}

/// Expected state of the checked services.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Expect {
    Running,
    Stopped,
}

/// State for one service: as expected → OK, failed → CRITICAL, pending or paused → WARNING,
/// otherwise CRITICAL. Inactive systemd services that finished, were skipped by a condition or
/// wait for activation are OK.
pub fn judge(s: &Service, expect: Expect) -> State {
    match (s.state, expect) {
        (SvcState::Running, Expect::Running)
        | (SvcState::Stopped, Expect::Stopped)
        | (SvcState::Finished | SvcState::Skipped | SvcState::Idle, _) => State::Ok,
        (SvcState::Failed, _)
        | (SvcState::Running, Expect::Stopped)
        | (SvcState::Stopped, Expect::Running) => State::Critical,
        _ => State::Warning,
    }
}

/// `true` for services checked by `--auto`: automatic start, not trigger-start (Windows), or
/// unit file state `enabled`/`enabled-runtime` (systemd).
pub fn is_auto(s: &Service) -> bool {
    match &s.start {
        StartType::Auto { trigger, .. } => !trigger,
        StartType::Unit(state) => is_enabled(state),
        _ => false,
    }
}

/// systemd unit file states that `--auto` checks.
pub fn is_enabled(file_state: &str) -> bool {
    matches!(file_state, "enabled" | "enabled-runtime")
}

/// Name or display name matches. systemd unit names also match without `.service`.
pub fn matches(m: &Matcher, s: &Service) -> bool {
    matches_names(m, &s.name, &s.display)
}

/// Like [`matches`], for name and display name not yet in a [`Service`].
pub fn matches_names(m: &Matcher, name: &str, display: &str) -> bool {
    m.is_match(name)
        || name.strip_suffix(".service").is_some_and(|n| m.is_match(n))
        || m.is_match(display)
}

/// What systemd reports about an inactive or active unit, as far as needed for its state.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // independent facts, not a state machine
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub struct UnitInfo {
    /// `ActiveState`
    pub active: String,
    /// `ConditionTimestamp` > 0: the start conditions were evaluated
    pub condition_checked: bool,
    /// `ConditionResult`
    pub condition_met: bool,
    /// Service `Type` (`simple`, `oneshot`, `dbus` …)
    pub kind: String,
    /// Service `Result` of the last run (`success`, `exit-code` …)
    pub result: String,
    /// `ExecMainStartTimestamp` > 0: the main process was started at least once
    pub started: bool,
    /// One of the `dbus-org.*` alias names exists (D-Bus activation)
    pub dbus_activated: bool,
    /// One of the units in `TriggeredBy` (socket, timer, path) is active
    pub trigger_active: bool,
}

/// State of a systemd service.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn unit_state(u: &UnitInfo) -> SvcState {
    match u.active.as_str() {
        "active" => SvcState::Running,
        "reloading" | "refreshing" => SvcState::Reloading,
        "activating" => SvcState::StartPending,
        "deactivating" => SvcState::StopPending,
        "failed" => SvcState::Failed,
        "maintenance" => SvcState::Maintenance,
        "inactive" if u.condition_checked && !u.condition_met => SvcState::Skipped,
        "inactive" if u.kind == "oneshot" && u.started && u.result == "success" => {
            SvcState::Finished
        }
        "inactive" if u.trigger_active || u.dbus_activated => SvcState::Idle,
        "inactive" => SvcState::Stopped,
        _ => SvcState::Unknown,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn svc(state: SvcState, start: StartType) -> Service {
        Service {
            name: "Spooler".into(),
            display: "Druckwarteschlange".into(),
            state,
            start,
        }
    }

    #[test]
    fn judging() {
        let auto = StartType::Auto {
            delayed: false,
            trigger: false,
        };
        assert_eq!(
            judge(&svc(SvcState::Running, auto.clone()), Expect::Running),
            State::Ok
        );
        assert_eq!(
            judge(&svc(SvcState::Stopped, auto.clone()), Expect::Running),
            State::Critical
        );
        assert_eq!(
            judge(&svc(SvcState::StartPending, auto.clone()), Expect::Running),
            State::Warning
        );
        assert_eq!(
            judge(&svc(SvcState::Paused, auto.clone()), Expect::Running),
            State::Warning
        );
        assert_eq!(
            judge(&svc(SvcState::Stopped, auto.clone()), Expect::Stopped),
            State::Ok
        );
        assert_eq!(
            judge(&svc(SvcState::Running, auto.clone()), Expect::Stopped),
            State::Critical
        );
        assert_eq!(
            judge(&svc(SvcState::StopPending, auto.clone()), Expect::Stopped),
            State::Warning
        );
    }

    #[test]
    fn auto_selection() {
        let s = |start| svc(SvcState::Stopped, start);
        assert!(is_auto(&s(StartType::Auto {
            delayed: false,
            trigger: false
        })));
        assert!(is_auto(&s(StartType::Auto {
            delayed: true,
            trigger: false
        })));
        assert!(!is_auto(&s(StartType::Auto {
            delayed: false,
            trigger: true
        })));
        assert!(!is_auto(&s(StartType::Manual { trigger: false })));
        assert!(!is_auto(&s(StartType::Disabled)));
    }

    #[test]
    fn raw_states() {
        assert_eq!(SvcState::from_raw(4), Some(SvcState::Running));
        assert_eq!(SvcState::from_raw(7), Some(SvcState::Paused));
        assert_eq!(SvcState::from_raw(0), None);
        assert_eq!(SvcState::from_raw(8), None);
    }

    #[test]
    fn display() {
        assert_eq!(
            StartType::Auto {
                delayed: true,
                trigger: false
            }
            .to_string(),
            "auto (delayed)"
        );
        assert_eq!(SvcState::StartPending.to_string(), "start pending");
        assert_eq!(StartType::Unit("enabled".into()).to_string(), "enabled");
        assert_eq!(StartType::Unit(String::new()).to_string(), "unknown");
    }

    #[test]
    fn judging_systemd() {
        let unit = StartType::Unit("enabled".into());
        for (state, running, stopped) in [
            (SvcState::Failed, State::Critical, State::Critical),
            (SvcState::Finished, State::Ok, State::Ok),
            (SvcState::Skipped, State::Ok, State::Ok),
            (SvcState::Idle, State::Ok, State::Ok),
            (SvcState::Reloading, State::Warning, State::Warning),
            (SvcState::Unknown, State::Warning, State::Warning),
        ] {
            let s = svc(state, unit.clone());
            assert_eq!(judge(&s, Expect::Running), running, "{state}");
            assert_eq!(judge(&s, Expect::Stopped), stopped, "{state}");
        }
        assert!(is_auto(&svc(SvcState::Stopped, unit)));
        assert!(is_auto(&svc(
            SvcState::Stopped,
            StartType::Unit("enabled-runtime".into())
        )));
        for other in ["static", "disabled", "masked", "alias", ""] {
            assert!(!is_auto(&svc(
                SvcState::Stopped,
                StartType::Unit(other.into())
            )));
        }
    }

    #[test]
    fn unit_states() {
        let base = UnitInfo {
            active: "inactive".into(),
            kind: "simple".into(),
            result: "success".into(),
            ..UnitInfo::default()
        };
        let st = |f: &dyn Fn(&mut UnitInfo)| {
            let mut u = base.clone();
            f(&mut u);
            unit_state(&u)
        };
        assert_eq!(st(&|_| {}), SvcState::Stopped, "never started");
        assert_eq!(st(&|u| u.active = "active".into()), SvcState::Running);
        assert_eq!(st(&|u| u.active = "failed".into()), SvcState::Failed);
        assert_eq!(
            st(&|u| u.active = "activating".into()),
            SvcState::StartPending
        );
        assert_eq!(
            st(&|u| u.active = "deactivating".into()),
            SvcState::StopPending
        );
        assert_eq!(st(&|u| u.active = "refreshing".into()), SvcState::Reloading);
        assert_eq!(st(&|u| u.active = "whatever".into()), SvcState::Unknown);
        assert_eq!(
            st(&|u| u.condition_checked = true),
            SvcState::Skipped,
            "condition evaluated and not met"
        );
        assert_eq!(
            st(&|u| {
                u.condition_checked = true;
                u.condition_met = true;
            }),
            SvcState::Stopped
        );
        let oneshot = |u: &mut UnitInfo| {
            u.kind = "oneshot".into();
            u.started = true;
        };
        assert_eq!(st(&oneshot), SvcState::Finished);
        assert_eq!(
            st(&|u| {
                oneshot(u);
                u.result = "exit-code".into();
            }),
            SvcState::Stopped
        );
        assert_eq!(
            st(&|u| u.kind = "oneshot".into()),
            SvcState::Stopped,
            "never ran"
        );
        assert_eq!(st(&|u| u.trigger_active = true), SvcState::Idle);
        assert_eq!(st(&|u| u.dbus_activated = true), SvcState::Idle);
    }

    #[test]
    fn unit_names_match_without_suffix() {
        let m = Matcher::new("sshd", omni_core::MatchMode::Exact, false).unwrap();
        assert!(matches_names(&m, "sshd.service", "OpenSSH server daemon"));
        assert!(!matches_names(&m, "sshd-keygen.service", ""));
        let g = Matcher::new("getty@*", omni_core::MatchMode::Glob, false).unwrap();
        assert!(matches_names(&g, "getty@tty1.service", ""));
    }
}
