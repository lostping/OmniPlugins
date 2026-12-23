//! End-to-end tests on Windows: the test opens a real (off-screen) window with a child
//! control holding a "fatal error" text and lets `check_window` look for it.

#![cfg(windows)]
#![allow(clippy::unwrap_used)] // test helpers may panic

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
    TranslateMessage, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Window owned by a thread that pumps messages until the guard is dropped.
struct TestWindow {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Opens an untitled top-level window (like a crash dialog) with a child label `text`.
fn open_window(title: &str, text: &str) -> TestWindow {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel();
    let (title, text, flag) = (title.to_owned(), text.to_owned(), Arc::clone(&stop));
    let thread = thread::spawn(move || {
        let class = wide("STATIC");
        // SAFETY: system window class, valid strings; windows are destroyed by this thread.
        unsafe {
            let top = CreateWindowExW(
                0,
                class.as_ptr(),
                wide(&title).as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                -3000,
                -3000,
                300,
                120,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            CreateWindowExW(
                0,
                class.as_ptr(),
                wide(&text).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                10,
                10,
                260,
                40,
                top,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            ready_tx.send(()).unwrap();
            let mut msg: MSG = std::mem::zeroed();
            while !flag.load(Ordering::SeqCst) {
                while PeekMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&raw const msg);
                    DispatchMessageW(&raw const msg);
                }
                thread::sleep(Duration::from_millis(10));
            }
            DestroyWindow(top);
        }
    });
    ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    TestWindow {
        stop,
        thread: Some(thread),
    }
}

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_check_window"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn finds_untitled_dialog_by_text() {
    let token = format!("Fatal error {}", std::process::id());
    let _w = open_window("", &token);

    let (code, out) = run(&["--text", &token, "-c", "0", "-l"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.starts_with("CRITICAL - 1 window matches text"), "{out}");
    assert!(out.contains(&format!("[Static] '': {token}")), "{out}");

    // the same through the helper process (protocol used for other sessions)
    let (code, out) = run(&["--text", &token, "-c", "0", "--via-helper"]);
    assert_eq!(code, 2, "{out}");
}

#[test]
fn finds_window_by_title_and_reports_absence() {
    let title = format!("omni-test-window-{}", std::process::id());
    let w = open_window(&title, "hello");
    let (code, out) = run(&["--title", &title, "--class", "static", "-c", "1:"]);
    assert_eq!(code, 0, "{out}");
    drop(w);
    thread::sleep(Duration::from_millis(200));
    let (code, out) = run(&["--title", &title, "-c", "1:"]);
    assert_eq!(code, 2, "window is gone: {out}");
}

#[test]
fn usage_errors_are_unknown() {
    for args in [
        vec!["--title", "x"],
        vec!["--title", "(", "--match", "regex", "-c", "0"],
        vec!["--session", "abc", "-c", "0"],
    ] {
        let (code, out) = run(&args);
        assert_eq!(code, 3, "{args:?}: {out}");
    }
}
