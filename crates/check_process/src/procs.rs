//! Process records and filtering (independent of `sysinfo` for testability).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use omni_core::Matcher;

/// One running process.
#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub parent: Option<u32>,
    /// Process name as reported by the OS (`sqlservr.exe`, on Linux max. 15 characters).
    pub name: String,
    /// Full path of the executable, if readable.
    pub exe: Option<String>,
    /// Command line, arguments joined by spaces.
    pub cmdline: String,
    pub user: Option<String>,
    /// Resident memory (RSS / working set) in bytes.
    pub memory: u64,
    /// CPU usage in percent of the whole machine (0-100).
    pub cpu: f64,
}

impl Proc {
    /// Names a `--name` pattern is compared with: the process name and the file name of the
    /// executable, each with and without a trailing `.exe`.
    fn names(&self) -> Vec<&str> {
        let mut v = vec![self.name.as_str()];
        if let Some(exe) = &self.exe {
            let base = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
            if !base.is_empty() && base != self.name {
                v.push(base);
            }
        }
        let stripped: Vec<&str> = v
            .iter()
            .filter_map(|n| {
                let cut = n.len().checked_sub(4)?;
                n.get(cut..)
                    .filter(|e| e.eq_ignore_ascii_case(".exe"))
                    .map(|_| &n[..cut])
            })
            .collect();
        v.extend(stripped);
        v
    }
}

/// Filters from the command line; all given ones must match.
#[derive(Debug, Default)]
pub struct ProcFilter {
    pub name: Option<Matcher>,
    pub path: Option<Matcher>,
    pub cmdline: Option<Matcher>,
    pub user: Option<Matcher>,
    /// A process is skipped if any exclude matches its name, path or command line.
    pub exclude: Vec<Matcher>,
}

impl ProcFilter {
    pub fn is_match(&self, p: &Proc) -> bool {
        let exe = p.exe.as_deref().unwrap_or_default();
        self.name
            .as_ref()
            .is_none_or(|m| p.names().iter().any(|n| m.is_match(n)))
            && self
                .path
                .as_ref()
                .is_none_or(|m| p.exe.is_some() && m.is_match(exe))
            && self.cmdline.as_ref().is_none_or(|m| m.is_match(&p.cmdline))
            && self
                .user
                .as_ref()
                .is_none_or(|m| p.user.as_deref().is_some_and(|u| m.is_match(u)))
            && !self.exclude.iter().any(|m| {
                p.names().iter().any(|n| m.is_match(n))
                    || (p.exe.is_some() && m.is_match(exe))
                    || m.is_match(&p.cmdline)
            })
    }
}

/// The check itself plus the wrappers that started it: ancestors whose command line contains
/// `marker` (the check's program name), e.g. `sh -c "check_process --cmdline foo"`.
/// Other ancestors (the monitoring agent, a desktop shell) are real processes and stay countable.
pub fn self_and_wrappers(all: &[Proc], pid: u32, marker: &str) -> HashSet<u32> {
    let marker = marker.to_lowercase();
    let mut set = HashSet::from([pid]);
    let mut current = all.iter().find(|x| x.pid == pid).and_then(|x| x.parent);
    while let Some(p) = current {
        let Some(proc) = all.iter().find(|x| x.pid == p) else {
            break;
        };
        if marker.is_empty() || !proc.cmdline.to_lowercase().contains(&marker) || !set.insert(p) {
            break; // not a wrapper, or a cycle
        }
        current = proc.parent;
    }
    set
}

/// Reads all processes via `sysinfo`. CPU usage needs two samples `cpu_sample` apart;
/// only the processes accepted by `keep` are sampled a second time.
///
/// The CPU usage is computed from the difference of the accumulated CPU time of both
/// samples. `Process::cpu_usage` cannot be used: on Windows sysinfo records no baseline in
/// the first refresh, so the second one compares against zero and reports almost 0 %.
pub fn read_processes(
    cpu_sample: Duration,
    keep: impl Fn(&Proc) -> bool,
) -> anyhow::Result<Vec<Proc>> {
    use std::collections::HashMap;
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};

    let kind = ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet)
        .with_user(UpdateKind::OnlyIfNotSet);
    let mut sys = System::new().map_err(|e| anyhow::anyhow!("cannot read processes: {e}"))?;
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let started = Instant::now();
    let users = Users::new_with_refreshed_list().ok();

    // CPU time (ms) of the first sample and the elapsed time, for the second sample
    let convert = |sys: &System, before: Option<(&HashMap<sysinfo::Pid, u64>, f64)>| {
        let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        sys.processes()
            .values()
            // on Linux sysinfo also lists the threads of a process; they are not processes
            .filter(|p| p.thread_kind() != Some(sysinfo::ThreadKind::Userland))
            .map(|p| Proc {
                pid: p.pid().as_u32(),
                parent: p.parent().map(sysinfo::Pid::as_u32),
                name: p.name().to_string_lossy().into_owned(),
                exe: p.exe().map(|e| e.to_string_lossy().into_owned()),
                cmdline: p
                    .cmd()
                    .iter()
                    .map(|a| a.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" "),
                user: p.user_id().and_then(|uid| {
                    users
                        .as_ref()?
                        .get_user_by_id(uid)
                        .map(|u| u.name().to_owned())
                }),
                memory: p.memory(),
                cpu: before.map_or(0.0, |(times, elapsed_ms)| {
                    let used = p
                        .accumulated_cpu_time()
                        .saturating_sub(times.get(&p.pid()).copied().unwrap_or(u64::MAX));
                    #[allow(clippy::cast_precision_loss)]
                    let pct = used as f64 * 100.0 / (elapsed_ms * cpus as f64);
                    pct.clamp(0.0, 100.0)
                }),
            })
            .collect::<Vec<Proc>>()
    };

    let first = convert(&sys, None);
    let wanted: Vec<sysinfo::Pid> = first
        .iter()
        .filter(|p| keep(p))
        .map(|p| sysinfo::Pid::from_u32(p.pid))
        .collect();
    if wanted.is_empty() {
        return Ok(first);
    }
    let times: HashMap<sysinfo::Pid, u64> = wanted
        .iter()
        .filter_map(|pid| Some((*pid, sys.process(*pid)?.accumulated_cpu_time())))
        .collect();
    std::thread::sleep(cpu_sample.max(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL));
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&wanted),
        false,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(convert(&sys, Some((&times, elapsed_ms))))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use omni_core::MatchMode;

    fn proc(pid: u32, parent: Option<u32>, name: &str, exe: Option<&str>, cmd: &str) -> Proc {
        Proc {
            pid,
            parent,
            name: name.into(),
            exe: exe.map(Into::into),
            cmdline: cmd.into(),
            user: Some("svc".into()),
            memory: 0,
            cpu: 0.0,
        }
    }

    #[test]
    fn cpu_usage_of_a_busy_process() {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        let busy = std::thread::spawn(move || {
            let mut x: u64 = 0;
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(1));
            }
        });
        let me = std::process::id();
        let procs = read_processes(Duration::from_millis(500), |p| p.pid == me).unwrap();
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        busy.join().unwrap();
        let cpu = procs.iter().find(|p| p.pid == me).unwrap().cpu;
        // one busy thread: about one core, i.e. 100 % / cores of the machine
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        #[allow(clippy::cast_precision_loss)]
        let half_core = 50.0 / cores as f64;
        assert!(cpu > half_core, "CPU usage of a busy process is {cpu} %");
    }

    #[allow(clippy::unnecessary_wraps)] // matches the Option fields of ProcFilter
    fn m(p: &str, mode: MatchMode) -> Option<Matcher> {
        Some(Matcher::new(p, mode, false).unwrap())
    }

    #[test]
    fn name_with_or_without_exe() {
        let p = proc(
            1,
            None,
            "sqlservr.exe",
            Some(r"C:\MSSQL\Binn\sqlservr.exe"),
            "sqlservr -s X",
        );
        for pat in ["sqlservr", "sqlservr.exe", "SQLSERVR"] {
            let f = ProcFilter {
                name: m(pat, MatchMode::Exact),
                ..Default::default()
            };
            assert!(f.is_match(&p), "{pat}");
        }
        let f = ProcFilter {
            name: m("sqlserv", MatchMode::Exact),
            ..Default::default()
        };
        assert!(!f.is_match(&p));
    }

    #[test]
    fn long_linux_names_via_exe() {
        // the kernel cuts "postgres_exporter" to 15 characters
        let p = proc(
            1,
            None,
            "postgres_export",
            Some("/usr/bin/postgres_exporter"),
            "",
        );
        let f = ProcFilter {
            name: m("postgres_exporter", MatchMode::Exact),
            ..Default::default()
        };
        assert!(f.is_match(&p));
    }

    #[test]
    fn filters_are_combined() {
        let a = proc(1, None, "java", Some("/usr/bin/java"), "java -jar app.jar");
        let b = proc(
            2,
            None,
            "java",
            Some("/usr/bin/java"),
            "java -jar other.jar",
        );
        let f = ProcFilter {
            name: m("java", MatchMode::Exact),
            cmdline: m("app.jar", MatchMode::Substring),
            ..Default::default()
        };
        assert!(f.is_match(&a));
        assert!(!f.is_match(&b));
        let f = ProcFilter {
            path: m("/usr/bin/*", MatchMode::Glob),
            ..Default::default()
        };
        assert!(f.is_match(&a));
        let f = ProcFilter {
            user: m("root", MatchMode::Exact),
            ..Default::default()
        };
        assert!(!f.is_match(&a));
    }

    #[test]
    fn exclude_checks_name_path_and_cmdline() {
        let a = proc(1, None, "java", Some("/opt/test/java"), "java -jar app.jar");
        for ex in ["java", "/opt/test", "app.jar"] {
            let f = ProcFilter {
                exclude: vec![Matcher::new(ex, MatchMode::Substring, false).unwrap()],
                ..Default::default()
            };
            assert!(!f.is_match(&a), "{ex}");
        }
    }

    #[test]
    fn missing_exe_or_user_does_not_match_those_filters() {
        let mut p = proc(1, None, "x", None, "");
        p.user = None;
        assert!(
            !ProcFilter {
                path: m("", MatchMode::Substring),
                ..Default::default()
            }
            .is_match(&p)
        );
        assert!(
            !ProcFilter {
                user: m("", MatchMode::Substring),
                ..Default::default()
            }
            .is_match(&p)
        );
        assert!(ProcFilter::default().is_match(&p));
    }

    #[test]
    fn wrappers_but_not_agent() {
        let all = vec![
            proc(1, None, "init", None, "/sbin/init"),
            proc(10, Some(1), "icinga2", None, "/usr/sbin/icinga2 daemon"),
            proc(
                20,
                Some(10),
                "sh",
                None,
                "sh -c /usr/lib/check_process --cmdline foo",
            ),
            proc(
                25,
                Some(20),
                "timeout",
                None,
                "timeout 30 /usr/lib/check_process --cmdline foo",
            ),
            proc(
                30,
                Some(25),
                "check_process",
                None,
                "/usr/lib/check_process --cmdline foo",
            ),
        ];
        let set = self_and_wrappers(&all, 30, "check_process");
        assert_eq!(set, HashSet::from([30, 25, 20]));
    }

    #[test]
    fn wrappers_cycle_and_unknown_pid() {
        let cyclic = vec![
            proc(1, Some(2), "a", None, "check_process"),
            proc(2, Some(1), "b", None, "check_process"),
        ];
        assert_eq!(self_and_wrappers(&cyclic, 1, "check_process").len(), 2);
        assert_eq!(
            self_and_wrappers(&[], 99, "check_process"),
            HashSet::from([99])
        );
    }
}
