//! End-to-end tests: run the `check_filecontent` binary against temporary directories.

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
    let out = Command::new(env!("CARGO_BIN_EXE_check_filecontent"))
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

fn file(dir: &Path, name: &str, content: &[u8], age: Duration) {
    let p = dir.join(name);
    fs::write(&p, content).unwrap();
    set_age(&p, age);
}

const HOUR: Duration = Duration::from_hours(1);

/// today.log: 2 errors, old.log (3 days): 1 error, clean.log: none, notes.txt: 1 error
fn fixture() -> TempDir {
    let t = TempDir::new().unwrap();
    file(
        t.path(),
        "today.log",
        b"start\nFatal error 17\nok\nFATAL ERROR 18\n",
        HOUR,
    );
    file(t.path(), "old.log", b"Fatal error 1\n", 72 * HOUR);
    file(t.path(), "clean.log", b"all good\n", HOUR);
    file(t.path(), "notes.txt", b"fatal error in notes\n", HOUR);
    t
}

fn p(t: &TempDir) -> &str {
    t.path().to_str().unwrap()
}

#[test]
fn any_match_is_critical_by_default() {
    let t = fixture();
    let r = run(&["-p", p(&t), "-n", "*.log", "--text", "fatal error"]);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout
            .starts_with("CRITICAL - 3 matching lines in 2 of 3 files"),
        "{}",
        r.stdout
    );
    assert!(
        r.stdout
            .contains("'lines'=3;;0;0 'files_matched'=2;;;0 'files_searched'=3;;;0"),
        "{}",
        r.stdout
    );
    assert!(
        r.stdout.contains("today.log:2: Fatal error 17"),
        "{}",
        r.stdout
    );
    assert!(
        r.stdout.contains("today.log:4: FATAL ERROR 18"),
        "{}",
        r.stdout
    );
}

#[test]
fn no_match_is_ok() {
    let t = fixture();
    let r = run(&["-p", p(&t), "-n", "clean.log", "--text", "fatal"]);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout.starts_with("OK - 0 matching lines in 0 of 1 file"),
        "{}",
        r.stdout
    );
}

#[test]
fn thresholds_on_lines() {
    let t = fixture();
    let base = ["-p", p(&t), "-n", "*.log", "--text", "fatal"];
    assert_eq!(run(&[&base[..], &["-w", "2", "-c", "5"]].concat()).code, 1);
    assert_eq!(run(&[&base[..], &["-w", "5", "-c", "10"]].concat()).code, 0);
    // alive check: at least one "start" line expected
    let r = run(&["-p", p(&t), "-n", "*.log", "--text", "start", "-c", "1:"]);
    assert_eq!(r.code, 0, "{}", r.stdout);
    let r = run(&["-p", p(&t), "-n", "*.log", "--text", "finished", "-c", "1:"]);
    assert_eq!(r.code, 2, "{}", r.stdout);
}

#[test]
fn age_filter_and_on_day() {
    let t = fixture();
    let r = run(&[
        "-p",
        p(&t),
        "-n",
        "*.log",
        "--text",
        "fatal",
        "--newer-than",
        "1d",
    ]);
    assert!(r.stdout.contains("'lines'=2;"), "{}", r.stdout);
    let r = run(&[
        "-p",
        p(&t),
        "-n",
        "*.log",
        "--text",
        "fatal",
        "--on-day",
        "--day-offset",
        "-3",
    ]);
    assert!(r.stdout.contains("'lines'=1;"), "{}", r.stdout);
}

#[test]
fn several_texts_regex_and_case() {
    let t = fixture();
    let r = run(&[
        "-p",
        p(&t),
        "-n",
        "today.log",
        "--text",
        "start",
        "--text",
        "ok",
    ]);
    assert!(r.stdout.contains("'lines'=2;"), "{}", r.stdout);
    let r = run(&[
        "-p",
        p(&t),
        "-n",
        "today.log",
        "--regex",
        "--text",
        r"error \d+$",
    ]);
    assert!(r.stdout.contains("'lines'=2;"), "{}", r.stdout);
    let r = run(&[
        "-p",
        p(&t),
        "-n",
        "today.log",
        "--text",
        "Fatal",
        "--match-case",
    ]);
    assert!(r.stdout.contains("'lines'=1;"), "{}", r.stdout);
}

#[test]
fn utf16_log() {
    let t = TempDir::new().unwrap();
    let mut bytes = vec![0xFF, 0xFE];
    for u in "Zeile\r\nSchwerer Fehler\r\n".encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    file(t.path(), "app.log", &bytes, HOUR);
    let r = run(&["-p", p(&t), "--text", "fehler"]);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout.contains("app.log:2: Schwerer Fehler"),
        "{}",
        r.stdout
    );
}

#[test]
fn long_lines_are_cut_and_output_is_limited() {
    let t = TempDir::new().unwrap();
    let long = format!("error {}\n", "x".repeat(500));
    file(t.path(), "big.log", long.repeat(150).as_bytes(), HOUR);
    let r = run(&["-p", p(&t), "--text", "error"]);
    assert!(r.stdout.contains("'lines'=150;"), "{}", r.stdout);
    assert!(
        r.stdout.contains("… \n") || r.stdout.contains("…\n"),
        "line cut"
    );
    assert!(
        r.stdout.contains("... and 50 more matching lines"),
        "{}",
        r.stdout
    );
    assert_eq!(r.stdout.lines().count(), 1 + 100 + 1);
}

#[test]
fn errors_are_unknown() {
    let t = fixture();
    for args in [
        vec!["-p", p(&t)],
        vec!["-p", p(&t), "--regex", "--text", "("],
        vec!["-p", p(&t), "--text", "x", "--encoding", "ebcdic"],
    ] {
        let r = run(&args);
        assert_eq!(r.code, 3, "{args:?}: {}", r.stdout);
    }
    let missing = t.path().join("nope");
    assert_eq!(
        run(&["-p", missing.to_str().unwrap(), "--text", "x"]).code,
        2
    );
}

#[test]
fn incremental_counts_only_new_lines() {
    let t = TempDir::new().unwrap();
    let log = t.path().join("app.log");
    let state = t.path().join("state").join("s.json");
    fs::write(&log, "start\nFatal error 1\n").unwrap();
    let args = [
        "-p",
        p(&t),
        "-n",
        "*.log",
        "--text",
        "fatal error",
        "--incremental",
        "--state-file",
        state.to_str().unwrap(),
    ];
    let r = run(&args);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout
            .starts_with("CRITICAL - 1 new matching line in 1 of 1 file ("),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains(", first run) |"), "{}", r.stdout);
    assert!(r.stdout.contains("'new'=1;;;0"), "{}", r.stdout);

    let r = run(&args);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert!(
        r.stdout.contains("0 new matching lines in 0 of 1 file"),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("since last run"), "{}", r.stdout);

    // appended lines; the last one is still incomplete
    let mut f = fs::OpenOptions::new().append(true).open(&log).unwrap();
    std::io::Write::write_all(&mut f, b"ok\nFatal error 2\nFatal err").unwrap();
    drop(f);
    let r = run(&args);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(r.stdout.contains("1 new matching line"), "{}", r.stdout);
    assert!(
        r.stdout.contains("app.log:4: Fatal error 2"),
        "{}",
        r.stdout
    );
    let mut f = fs::OpenOptions::new().append(true).open(&log).unwrap();
    std::io::Write::write_all(&mut f, b"or 3\n").unwrap();
    drop(f);
    let r = run(&args);
    assert!(
        r.stdout.contains("app.log:5: Fatal error 3"),
        "{}",
        r.stdout
    );

    // rotated: a new file with the same name, already longer than the bookmark
    fs::write(
        &log,
        "rotated log\nFatal error A\nFatal error B\nmore text to be longer\n",
    )
    .unwrap();
    let r = run(&args);
    assert!(r.stdout.contains("2 new matching lines"), "{}", r.stdout);
    assert!(
        r.stdout.contains("app.log:2: Fatal error A"),
        "{}",
        r.stdout
    );

    // hold, with its own state file: the alert stays up
    let held_state = t.path().join("held.json");
    let held = [
        "-p",
        p(&t),
        "-n",
        "*.log",
        "--text",
        "fatal error",
        "--incremental",
        "--hold",
        "1h",
        "--state-file",
        held_state.to_str().unwrap(),
    ];
    assert_eq!(run(&held).code, 2);
    let r = run(&held);
    assert_eq!(r.code, 2, "{}", r.stdout);
    assert!(
        r.stdout.contains("2 matching lines in the last 1h (0 new)"),
        "{}",
        r.stdout
    );
    assert!(r.stdout.contains("newest: "), "{}", r.stdout);
}
