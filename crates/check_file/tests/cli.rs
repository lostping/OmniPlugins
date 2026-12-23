//! End-to-end tests: run the `check_file` binary against temporary directories.

#![allow(clippy::unwrap_used)] // test helpers may panic

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

struct Run {
    code: i32,
    stdout: String,
}

fn run(args: &[&str]) -> Run {
    let out = Command::new(env!("CARGO_BIN_EXE_check_file"))
        .args(args)
        .output()
        .unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
    }
}

fn set_age(path: &Path, age: Duration) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
}

fn file(dir: &Path, name: &str, bytes: usize, age: Duration) {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&p, vec![b'x'; bytes]).unwrap();
    set_age(&p, age);
}

const MIN: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);

/// a.log (2h, 100 B), b.log (10m, 2000 B), c.txt (1m, 10 B), sub/d.log (3h, 5 B)
fn fixture() -> TempDir {
    let t = TempDir::new().unwrap();
    file(t.path(), "a.log", 100, 2 * HOUR);
    file(t.path(), "b.log", 2000, 10 * MIN);
    file(t.path(), "c.txt", 10, MIN);
    file(t.path(), "sub/d.log", 5, 3 * HOUR);
    t
}

fn p(t: &TempDir) -> &str {
    t.path().to_str().unwrap()
}

#[test]
fn count_default_and_pattern() {
    let t = fixture();
    let r = run(&["-p", p(&t)]);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout.starts_with("OK - 3 files match '*'"),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("'count'=3;;;0"), "{}", r.stdout);

    let r = run(&["-p", p(&t), "-n", "*.LOG"]);
    assert!(
        r.stdout.starts_with("OK - 2 files match"),
        "case-insensitive: {}",
        r.stdout
    );
    let r = run(&["-p", p(&t), "-n", "*.LOG", "--case-sensitive"]);
    assert!(r.stdout.starts_with("OK - 0 files match"), "{}", r.stdout);
}

#[test]
fn count_thresholds() {
    let t = fixture();
    assert_eq!(run(&["-p", p(&t), "-w", "2", "-c", "5"]).code, 1);
    assert_eq!(run(&["-p", p(&t), "-w", "5", "-c", "2"]).code, 2);
    // at least 4 files expected
    assert_eq!(run(&["-p", p(&t), "-c", "4:"]).code, 2);
    assert_eq!(run(&["-p", p(&t), "-c", "3:"]).code, 0);
}

#[test]
fn recursive_and_depth() {
    let t = fixture();
    file(t.path(), "sub/deeper/e.log", 1, MIN);
    let count = |extra: &[&str]| {
        let mut a = vec!["-p", p(&t), "-n", "*.log"];
        a.extend_from_slice(extra);
        run(&a).stdout
    };
    assert!(count(&[]).contains("'count'=2;"));
    assert!(count(&["-r"]).contains("'count'=4;"));
    assert!(count(&["-r", "--max-depth", "2"]).contains("'count'=3;"));
}

#[test]
fn old_files_replace_fileage() {
    let t = fixture();
    let r = run(&["-p", p(&t), "--older-than", "1h", "-c", "0", "-l"]);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout.starts_with("CRITICAL - 1 file matches"),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("a.log (2h"), "{}", r.stdout);
    assert_eq!(run(&["-p", p(&t), "--older-than", "4h", "-c", "0"]).code, 0);
    let r = run(&["-p", p(&t), "--newer-than", "30m"]);
    assert!(r.stdout.contains("'count'=2;"), "{}", r.stdout);
}

#[test]
fn age_oldest_and_newest() {
    let t = fixture();
    let r = run(&["-p", p(&t), "-m", "age", "-w", "30m", "-c", "1h"]);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(r.stdout.contains("oldest of 3 files is 2h"), "{}", r.stdout);
    assert!(
        r.stdout.contains(";1800;3600;0 'count'=3;;;0"),
        "{}",
        r.stdout
    );

    let r = run(&[
        "-p",
        p(&t),
        "-m",
        "age",
        "--newest",
        "-w",
        "30s",
        "-c",
        "1h",
    ]);
    assert_eq!(r.code, 1, "{}", r.stdout);
    assert!(r.stdout.contains("newest of 3 files is 1m"), "{}", r.stdout);
}

#[test]
fn age_if_empty_defaults() {
    let t = fixture();
    let base = ["-p", p(&t), "-n", "missing*", "-m", "age"];
    let r = run(&[&base[..], &["--newest", "-c", "1h"]].concat());
    assert_eq!(r.code, 2, "newest + nothing found = critical: {}", r.stdout);
    assert!(
        r.stdout.starts_with("CRITICAL - no files match"),
        "{}",
        r.stdout
    );
    assert_eq!(run(&[&base[..], &["-c", "1h"]].concat()).code, 0);
    assert_eq!(
        run(&[&base[..], &["--newest", "--if-empty", "warning"]].concat()).code,
        1
    );
}

#[test]
fn size_and_dirsize() {
    let t = fixture();
    let r = run(&["-p", p(&t), "-m", "size", "-w", "1KB", "-c", "1MiB"]);
    assert_eq!(r.code, 1, "{}", r.stdout);
    assert!(
        r.stdout.contains("largest of 3 files is 1.95 KiB"),
        "{}",
        r.stdout
    );
    assert!(
        r.stdout.contains("'size'=2000B;1000;1048576;0"),
        "{}",
        r.stdout
    );

    let r = run(&["-p", p(&t), "-m", "dirsize", "-w", "2KB"]);
    assert_eq!(r.code, 1, "{}", r.stdout);
    assert!(
        r.stdout.contains("'size'=2115B;2000;;0 'count'=4;;;0"),
        "dirsize is recursive: {}",
        r.stdout
    );

    let r = run(&["-p", p(&t), "--larger-than", "50B", "--smaller-than", "1KB"]);
    assert!(r.stdout.contains("'count'=1;"), "{}", r.stdout);
}

#[test]
fn directories() {
    let t = fixture();
    let r = run(&["-p", p(&t), "--dirs", "-m", "size"]);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout.contains("largest of 1 directory is 5 B"),
        "{}",
        r.stdout
    );
}

#[test]
fn missing_directory() {
    let t = fixture();
    let missing = t.path().join("nope");
    let missing = missing.to_str().unwrap();
    let r = run(&["-p", missing]);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout.starts_with("CRITICAL - directory not found"),
        "{}",
        r.stdout
    );
    assert_eq!(run(&["-p", missing, "--missing-ok"]).code, 0);
    let not_dir = t.path().join("a.log");
    assert_eq!(run(&["-p", not_dir.to_str().unwrap()]).code, 3);
}

#[test]
fn date_placeholders_with_offset() {
    let t = TempDir::new().unwrap();
    let yesterday = jiff::ZonedDateTime::now().date().yesterday().unwrap();
    let name = format!("app {}.log", yesterday.strftime("%Y-%m-%d"));
    file(t.path(), &name, 1, MIN);
    let pattern = "app[S]{yyyy-MM-dd}.log";
    assert!(
        run(&["-p", p(&t), "-n", pattern])
            .stdout
            .contains("'count'=0;")
    );
    let r = run(&["-p", p(&t), "-n", pattern, "--day-offset", "-1"]);
    assert!(r.stdout.contains("'count'=1;"), "{}", r.stdout);
}

#[test]
fn usage_errors_are_unknown() {
    let t = fixture();
    for args in [
        vec!["-p", p(&t), "--bogus"],
        vec!["-p", p(&t), "-w", "10:5"],
        vec!["-p", p(&t), "-m", "size", "-c", "10G"],
        vec!["-p", p(&t), "--newest"],
        vec!["-p", p(&t), "-n", "{nope}"],
        vec!["-p", p(&t), "--older-than", "soon"],
        vec!["-p", p(&t), "--if-empty", "maybe"],
        vec!["-n", "*"],
    ] {
        let r = run(&args);
        assert_eq!(r.code, 3, "{args:?}: {}", r.stdout);
        assert!(r.stdout.starts_with("UNKNOWN - "), "{args:?}: {}", r.stdout);
    }
}

#[cfg(unix)]
#[test]
fn unreadable_subdirectory_warns() {
    use std::os::unix::fs::PermissionsExt;
    let t = fixture();
    let locked = t.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::write(locked.join("x.log"), b"x").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // root can read anything; the test is meaningless then
    let readable = fs::read_dir(&locked).is_ok();

    let r = run(&["-p", p(&t), "-r"]);
    let r2 = run(&["-p", p(&t), "-r", "--on-error", "ok"]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    if readable {
        return;
    }
    assert_eq!(r.code, 1, "{}", r.stdout);
    assert!(r.stdout.contains("1 unreadable entry"), "{}", r.stdout);
    assert!(r.stdout.contains("'errors'=1;;;0"), "{}", r.stdout);
    assert_eq!(r2.code, 0, "{}", r2.stdout);
}

fn state_arg(dir: &TempDir, name: &str) -> String {
    dir.path().join(name).to_str().unwrap().to_owned()
}

#[test]
fn incremental_counts_new_paths() {
    let t = fixture();
    let s = TempDir::new().unwrap();
    let state = state_arg(&s, "s.json");
    let args = [
        "-p",
        p(&t),
        "--incremental",
        "--state-file",
        &state,
        "-c",
        "0",
    ];

    let r = run(&args);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout
            .starts_with("CRITICAL - 3 new matching files ('*' in "),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains(", first run) |"), "{}", r.stdout);
    assert!(r.stdout.contains("'count'=3;;0;0"), "{}", r.stdout);
    assert!(r.stdout.contains("'new'=3;;;0"), "{}", r.stdout);

    let r = run(&args);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout.starts_with("OK - 0 new matching files ("),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains(", since last run) |"), "{}", r.stdout);

    // a file with an old timestamp (moved or unpacked) is new too
    file(t.path(), "e.txt", 1, 5 * HOUR);
    let r = run(&[&args[..], &["--list"]].concat());
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(r.stdout.contains("1 new matching file ("), "{}", r.stdout);
    assert!(r.stdout.contains("e.txt (5h old)"), "{}", r.stdout);
    assert!(
        !r.stdout.contains("a.log"),
        "only new files are listed: {}",
        r.stdout
    );

    // deleted and created again: new again
    fs::remove_file(t.path().join("c.txt")).unwrap();
    assert_eq!(run(&args).code, 0);
    file(t.path(), "c.txt", 1, MIN);
    let r = run(&args);
    assert!(r.stdout.contains("1 new matching file ("), "{}", r.stdout);
}

#[test]
fn incremental_hold_keeps_the_alert() {
    let t = fixture();
    let s = TempDir::new().unwrap();
    let state = state_arg(&s, "s.json");
    let args = [
        "-p",
        p(&t),
        "--incremental",
        "--hold",
        "1h",
        "--state-file",
        &state,
        "-c",
        "0",
    ];
    assert_eq!(run(&args).code, 2);
    let r = run(&args);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout
            .starts_with("CRITICAL - 3 matching files in the last 1h (0 new) ("),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("newest: "), "{}", r.stdout);
    assert!(r.stdout.contains("c.txt"), "{}", r.stdout);
    assert!(r.stdout.contains("'new'=0;;;0"), "{}", r.stdout);
}

#[test]
fn incremental_with_filters_counts_newly_matching() {
    let t = fixture();
    let s = TempDir::new().unwrap();
    let state = state_arg(&s, "s.json");
    let args = [
        "-p",
        p(&t),
        "--older-than",
        "30m",
        "--incremental",
        "--state-file",
        &state,
    ];
    // a.log (2h) is stuck, b.log (10m) not yet
    assert!(run(&args).stdout.contains("1 new matching file ("));
    assert!(run(&args).stdout.contains("0 new matching files ("));
    set_age(&t.path().join("b.log"), HOUR);
    let r = run(&[&args[..], &["--list"]].concat());
    assert!(r.stdout.contains("1 new matching file ("), "{}", r.stdout);
    assert!(r.stdout.contains("b.log"), "{}", r.stdout);
}

#[test]
fn incremental_in_other_modes() {
    let t = fixture();
    let s = TempDir::new().unwrap();
    let state = state_arg(&s, "s.json");
    let args = [
        "-p",
        p(&t),
        "--mode",
        "size",
        "--incremental",
        "--state-file",
        &state,
    ];
    let r = run(&args);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout.contains("largest of 3 new files is "),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("b.log (first run) |"), "{}", r.stdout);
    assert!(r.stdout.contains("'new'=3;;;0"), "{}", r.stdout);

    let r = run(&args);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout.contains("no new files match '*' in "),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("(since last run)"), "{}", r.stdout);

    // --hold is only defined for counting
    let r = run(&[&args[..], &["--hold", "1h"]].concat());
    assert_eq!(r.code, 3, "{}", r.stdout);
    assert!(
        r.stdout.contains("--hold is only valid with --mode count"),
        "{}",
        r.stdout
    );
}
