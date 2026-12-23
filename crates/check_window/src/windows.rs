//! Enumerating the top-level windows of the current session and desktop.

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, TRUE};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW,
    WM_GETTEXT, WM_GETTEXTLENGTH,
};

use crate::model::WindowInfo;

/// Time a window may take to answer `WM_GETTEXT` before it is treated as hung.
const MESSAGE_TIMEOUT_MS: u32 = 200;
/// Maximum characters of child text collected per window.
const TEXT_LIMIT: usize = 4000;

struct Collect {
    windows: Vec<HWND>,
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: lparam is the &mut Collect passed to EnumWindows/EnumChildWindows below.
    let c = unsafe { &mut *(lparam as *mut Collect) };
    c.windows.push(hwnd);
    TRUE
}

fn enum_top_level() -> Vec<HWND> {
    let mut c = Collect {
        windows: Vec::new(),
    };
    // SAFETY: the callback only touches `c`, which outlives the call.
    unsafe { EnumWindows(Some(collect), (&raw mut c) as LPARAM) };
    c.windows
}

fn enum_children(parent: HWND) -> Vec<HWND> {
    let mut c = Collect {
        windows: Vec::new(),
    };
    // SAFETY: as above
    unsafe { EnumChildWindows(parent, Some(collect), (&raw mut c) as LPARAM) };
    c.windows
}

/// Title via `GetWindowText`, which never blocks on other processes.
fn title(hwnd: HWND) -> String {
    // SAFETY: plain Win32 calls with a buffer of the reported size.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len.unsigned_abs() as usize + 1];
        let n = GetWindowTextW(
            hwnd,
            buf.as_mut_ptr(),
            i32::try_from(buf.len()).unwrap_or(i32::MAX),
        );
        String::from_utf16_lossy(&buf[..n.unsigned_abs() as usize])
    }
}

fn class(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: buffer of 256 characters.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), 256) };
    String::from_utf16_lossy(&buf[..n.unsigned_abs() as usize])
}

/// Text of a (child) control via `WM_GETTEXT` with a timeout, so a hung program cannot block.
fn control_text(hwnd: HWND) -> String {
    let mut len = 0usize;
    // SAFETY: WM_GETTEXTLENGTH has no pointer arguments.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXTLENGTH,
            0,
            0,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            MESSAGE_TIMEOUT_MS,
            &raw mut len,
        )
    };
    if ok == 0 || len == 0 {
        return String::new();
    }
    let len = len.min(TEXT_LIMIT);
    let mut buf = vec![0u16; len + 1];
    let mut copied = 0usize;
    // SAFETY: the buffer holds len + 1 characters, WM_GETTEXT writes at most wparam characters.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXT,
            buf.len(),
            buf.as_mut_ptr() as LPARAM,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            MESSAGE_TIMEOUT_MS,
            &raw mut copied,
        )
    };
    if ok == 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..copied.min(len)])
}

fn process_name(pid: u32) -> String {
    // SAFETY: plain Win32 calls; the handle is closed below.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut size = 1024u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &raw mut size);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit('\\').next().unwrap_or_default().to_owned()
    }
}

/// All top-level windows of this session's desktop.
///
/// `with_text`: also read the texts of the child controls (dialog content); only for
/// visible windows unless `include_hidden`.
pub fn enumerate(
    session: u32,
    user: &str,
    with_text: bool,
    include_hidden: bool,
) -> Vec<WindowInfo> {
    let own_pid = std::process::id();
    let mut out = Vec::new();
    for hwnd in enum_top_level() {
        let mut pid = 0u32;
        // SAFETY: valid out pointer
        unsafe { GetWindowThreadProcessId(hwnd, &raw mut pid) };
        if pid == own_pid {
            continue;
        }
        // SAFETY: trivially safe
        let visible = unsafe { IsWindowVisible(hwnd) } != 0;
        if !visible && !include_hidden {
            continue;
        }
        let mut text = String::new();
        if with_text {
            let parts: Vec<String> = enum_children(hwnd)
                .into_iter()
                .map(control_text)
                .filter(|t| !t.trim().is_empty())
                .collect();
            text = parts.join("\n");
            text.truncate(
                text.char_indices()
                    .nth(TEXT_LIMIT)
                    .map_or(text.len(), |(i, _)| i),
            );
        }
        out.push(WindowInfo {
            session,
            user: user.to_owned(),
            pid,
            process: process_name(pid),
            class: class(hwnd),
            title: title(hwnd),
            visible,
            text,
        });
    }
    out
}
