//! End-to-end tests against real processes: the test binary starts itself as a sleeping
//! helper with a unique token in its command line and lets `check_process` look for it.

#![allow(clippy::unwrap_used)] // test helpers may panic

use std::process::{Child, Command};
use std::time::Duration;

struct Run {
    code: i32,
    stdout: String,
}

fn run(args: &[&str]) -> Run {
    let out = Command::new(env!("CARGO_BIN_EXE_check_process"))
        .args(args)
        .output()
        .unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
    }
}

/// Helper process: only runs when started explicitly with `--ignored --exact sleeper`.
#[test]
#[ignore = "helper process for the other tests"]
fn sleeper() {
    std::thread::sleep(Duration::from_secs(30));
}

/// Kills the helper when the test ends, even on failure.
struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_helper(token: &str) -> Helper {
    let exe = std::env::current_exe().unwrap();
    let child = Command::new(exe)
        .args(["sleeper", "--exact", "--ignored", "--quiet", token])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // give the OS a moment to publish the new process
    std::thread::sleep(Duration::from_millis(300));
    Helper(child)
}

#[test]
fn finds_helper_by_cmdline() {
    let token = format!("omni-token-{}", std::process::id());
    let helper = start_helper(&token);

    let r = run(&["--cmdline", &token, "-l"]);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout
            .starts_with(&format!("OK - 1 process matches cmdline '{token}'")),
        "{}",
        r.stdout
    );
    assert!(
        r.stdout.contains(&format!("pid {} ", helper.0.id())),
        "{}",
        r.stdout
    );

    // exactly one, so "-c 2:" must fail and "-w 0" must warn
    assert_eq!(run(&["--cmdline", &token, "-c", "2:"]).code, 2);
    assert_eq!(run(&["--cmdline", &token, "-w", "0"]).code, 1);
}

#[test]
fn memory_of_helper_is_measured() {
    let token = format!("omni-mem-{}", std::process::id());
    let _helper = start_helper(&token);
    let r = run(&["--cmdline", &token, "--metric", "memory", "-c", "1B:"]);
    assert_eq!(r.code, 0, "memory must be > 0: {}", r.stdout);
    assert!(r.stdout.contains("'memory'="), "{}", r.stdout);
}

#[test]
fn missing_process_is_critical() {
    let r = run(&["--cmdline", "omni-token-that-does-not-exist"]);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout.starts_with("CRITICAL - 0 processes match"),
        "{}",
        r.stdout
    );
}

#[test]
fn usage_errors_are_unknown() {
    for args in [
        vec!["--match", "fuzzy"],
        vec!["--name", "x", "--metric", "memory", "-w", "10G"],
        vec!["--name", "(", "--match", "regex"],
        vec!["--cpu-sample", "soon"],
    ] {
        let r = run(&args);
        assert_eq!(r.code, 3, "{args:?}: {}", r.stdout);
    }
}
