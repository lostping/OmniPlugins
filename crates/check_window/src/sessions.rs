//! User sessions and the helper that collects windows inside another session.
//!
//! `EnumWindows` only sees the desktop of the calling process. A monitoring agent running as
//! a service lives in session 0 and sees no user windows at all. For every other session the
//! check therefore starts itself as a helper (`--helper-collect`) with the token of the user
//! logged on there (`WTSQueryUserToken` + `CreateProcessAsUser`, needs `LocalSystem`). The
//! helper prints the windows as JSON lines on stdout, which is read through a pipe.

use std::fs::File;
use std::io::Read;
use std::os::windows::io::FromRawHandle;
use std::ptr;
use std::time::Duration;

use anyhow::{Context, bail};
use windows_sys::Win32::Foundation::{
    CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTS_SESSION_INFOW, WTSActive, WTSDisconnected, WTSEnumerateSessionsW,
    WTSFreeMemory, WTSGetActiveConsoleSessionId, WTSQuerySessionInformationW, WTSQueryUserToken,
    WTSUserName,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, CreateProcessW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, InitializeProcThreadAttributeList,
    LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject,
};

use crate::model::WindowInfo;

/// Most bytes read from a helper; the texts of real desktops stay far below.
const MAX_HELPER_OUTPUT: u64 = 16 * 1024 * 1024;

/// A logged-on user session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: u32,
    pub user: String,
}

/// Closes a handle when dropped.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: handle owned by this wrapper, closed once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Reads a NUL-terminated UTF-16 string.
///
/// # Safety
/// `p` must be null or point to a NUL-terminated UTF-16 string.
unsafe fn wide(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0;
    // SAFETY: the caller guarantees a terminating NUL.
    while unsafe { *p.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` elements were just read.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) })
}

/// Session of this process.
pub fn own_session() -> u32 {
    let mut id = 0u32;
    // SAFETY: valid out pointer.
    unsafe { ProcessIdToSessionId(std::process::id(), &raw mut id) };
    id
}

/// Session at the physical console (`u32::MAX` if none).
pub fn console_session() -> u32 {
    // SAFETY: trivially safe
    unsafe { WTSGetActiveConsoleSessionId() }
}

fn user_of(id: u32) -> String {
    let mut buf: *mut u16 = ptr::null_mut();
    let mut bytes = 0u32;
    // SAFETY: local server (null), valid out pointers; the buffer is freed below.
    unsafe {
        if WTSQuerySessionInformationW(
            ptr::null_mut(),
            id,
            WTSUserName,
            &raw mut buf,
            &raw mut bytes,
        ) == 0
        {
            return String::new();
        }
        let name = wide(buf);
        WTSFreeMemory(buf.cast());
        name
    }
}

/// Active and disconnected sessions with a logged-on user (session 0 never has one).
pub fn logged_on() -> anyhow::Result<Vec<Session>> {
    let mut info: *mut WTS_SESSION_INFOW = ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: local server, valid out pointers; freed below.
    let ok = unsafe { WTSEnumerateSessionsW(ptr::null_mut(), 0, 1, &raw mut info, &raw mut count) };
    if ok == 0 {
        bail!("cannot list sessions: {}", std::io::Error::last_os_error());
    }
    let mut sessions = Vec::new();
    for i in 0..count as usize {
        // SAFETY: the API returned `count` entries.
        let s = unsafe { &*info.add(i) };
        if s.SessionId == 0 || (s.State != WTSActive && s.State != WTSDisconnected) {
            continue;
        }
        let user = user_of(s.SessionId);
        if !user.is_empty() {
            sessions.push(Session {
                id: s.SessionId,
                user,
            });
        }
    }
    // SAFETY: memory from WTSEnumerateSessionsW
    unsafe { WTSFreeMemory(info.cast()) };
    Ok(sessions)
}

/// Quotes one command line argument for `CommandLineToArgvW` rules.
fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_owned();
    }
    let mut out = String::from('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

/// Parses the helper output (one JSON object per line).
pub fn parse_helper_output(text: &str) -> anyhow::Result<Vec<WindowInfo>> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).with_context(|| format!("bad helper output: {l}")))
        .collect()
}

/// Runs the helper in `session` as the user logged on there and returns its windows.
pub fn collect_in_session(
    session: &Session,
    helper_args: &[String],
    timeout: Duration,
) -> anyhow::Result<Vec<WindowInfo>> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: valid out pointer.
    if unsafe { WTSQueryUserToken(session.id, &raw mut token) } == 0 {
        bail!(
            "cannot get the user token of session {} ({}): {} – the check must run as LocalSystem",
            session.id,
            session.user,
            std::io::Error::last_os_error()
        );
    }
    let token = Owned(token);
    let out = run_helper(Some(&token), helper_args, timeout)
        .with_context(|| format!("helper in session {}", session.id))?;
    parse_helper_output(&out)
}

/// Runs the helper as the current user in this session; used by the tests to check the helper
/// protocol without `LocalSystem` rights.
pub fn collect_same_session(
    helper_args: &[String],
    timeout: Duration,
) -> anyhow::Result<Vec<WindowInfo>> {
    parse_helper_output(&run_helper(None, helper_args, timeout)?)
}

/// Environment of the user a token belongs to.
struct UserEnvironment(*mut core::ffi::c_void);

impl UserEnvironment {
    fn new(token: &Owned) -> anyhow::Result<Self> {
        let mut env: *mut core::ffi::c_void = ptr::null_mut();
        // SAFETY: valid token and out pointer.
        if unsafe { CreateEnvironmentBlock(&raw mut env, token.0, 0) } == 0 {
            // without it the helper would get the environment of this (SYSTEM) process
            bail!(
                "cannot create the user's environment: {}",
                std::io::Error::last_os_error()
            );
        }
        Ok(Self(env))
    }
}

impl Drop for UserEnvironment {
    fn drop(&mut self) {
        // SAFETY: created by CreateEnvironmentBlock, destroyed once.
        unsafe { DestroyEnvironmentBlock(self.0) };
    }
}

/// Process attributes that limit handle inheritance to one handle.
struct OnlyHandle {
    list: Vec<u64>,
    /// The attribute list points to it, so it must live (and stay in place) as long.
    handle: Box<HANDLE>,
}

impl OnlyHandle {
    fn new(handle: HANDLE) -> std::io::Result<Self> {
        let handle = Box::new(handle);
        let mut size = 0usize;
        // SAFETY: size query with a null list.
        unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &raw mut size) };
        // u64 storage keeps the list aligned
        let mut list = vec![0u64; size.div_ceil(8)];
        // SAFETY: the list has the size asked for.
        if unsafe {
            InitializeProcThreadAttributeList(list.as_mut_ptr().cast(), 1, 0, &raw mut size)
        } == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let mut this = Self { list, handle };
        // SAFETY: initialized list; the boxed handle lives as long as the list.
        let ok = unsafe {
            UpdateProcThreadAttribute(
                this.as_ptr(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                (&raw const *this.handle).cast(),
                size_of::<HANDLE>(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(this)
    }

    fn as_ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.list.as_mut_ptr().cast()
    }
}

impl Drop for OnlyHandle {
    fn drop(&mut self) {
        // SAFETY: the list was initialized in `new`.
        unsafe { DeleteProcThreadAttributeList(self.as_ptr()) };
    }
}

/// Pipe for the helper's output: the read end stays here, the write end is inheritable.
fn output_pipe() -> anyhow::Result<(File, Owned)> {
    let sa = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: ptr::null_mut(),
        bInheritHandle: 0,
    };
    let (mut read, mut write): (HANDLE, HANDLE) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: valid pointers to locals.
    if unsafe { CreatePipe(&raw mut read, &raw mut write, &raw const sa, 0) } == 0 {
        bail!("cannot create pipe: {}", std::io::Error::last_os_error());
    }
    // SAFETY: the new read handle is owned by the File from here on.
    let reader = unsafe { File::from_raw_handle(read) };
    let write = Owned(write);
    // SAFETY: valid handle.
    if unsafe { SetHandleInformation(write.0, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
        bail!("cannot share pipe: {}", std::io::Error::last_os_error());
    }
    Ok((reader, write))
}

/// Starts this program as helper, with `token` as that user on its desktop, and returns what
/// it prints. The helper inherits nothing but its output pipe: with a token it runs with
/// fewer rights than this process and must not get at its other handles.
fn run_helper(
    token: Option<&Owned>,
    helper_args: &[String],
    timeout: Duration,
) -> anyhow::Result<String> {
    let exe = std::env::current_exe().context("cannot find own executable")?;
    let exe = exe.to_string_lossy().into_owned();
    let mut cmdline = quote(&exe);
    for a in helper_args {
        cmdline.push(' ');
        cmdline.push_str(&quote(a));
    }
    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let exe_w = to_wide(&exe);
    let mut cmdline_w = to_wide(&cmdline);
    let mut desktop = to_wide("winsta0\\default");

    let env = token.map(UserEnvironment::new).transpose()?;
    let env_ptr = env.as_ref().map_or(ptr::null_mut(), |e| e.0);
    let (reader, write) = output_pipe()?;
    let mut only_pipe = OnlyHandle::new(write.0).context("cannot limit handle inheritance")?;

    // SAFETY: plain data structures, all-zero is valid.
    let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    si.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(0);
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    si.StartupInfo.hStdOutput = write.0;
    si.StartupInfo.hStdError = write.0;
    si.lpAttributeList = only_pipe.as_ptr();
    // SAFETY: as above
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let flags = CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT;
    // SAFETY: valid NUL-terminated strings, structures and handles that outlive the calls; `cb`
    // and the flag announce the extended startup information.
    let ok = unsafe {
        if let Some(token) = token {
            si.StartupInfo.lpDesktop = desktop.as_mut_ptr();
            CreateProcessAsUserW(
                token.0,
                exe_w.as_ptr(),
                cmdline_w.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                1,
                flags,
                env_ptr,
                ptr::null(),
                (&raw const si).cast(),
                &raw mut pi,
            )
        } else {
            CreateProcessW(
                exe_w.as_ptr(),
                cmdline_w.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                1,
                flags,
                ptr::null(),
                ptr::null(),
                (&raw const si).cast(),
                &raw mut pi,
            )
        }
    };
    let start_error = std::io::Error::last_os_error();
    // the child has its own copy; closing ours lets the read end see EOF
    drop(write);
    if ok == 0 {
        bail!("cannot start helper: {start_error}");
    }
    let process = Owned(pi.hProcess);
    drop(Owned(pi.hThread));

    let reader_thread = std::thread::spawn(move || {
        let mut out = String::new();
        // the helper runs as another user: do not let it fill the memory
        reader
            .take(MAX_HELPER_OUTPUT)
            .read_to_string(&mut out)
            .map(|_| out)
    });
    let wait_ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: valid process handle.
    if unsafe { WaitForSingleObject(process.0, wait_ms) } != WAIT_OBJECT_0 {
        // SAFETY: as above
        unsafe { TerminateProcess(process.0, 1) };
        bail!("no answer within {timeout:?}");
    }
    reader_thread
        .join()
        .map_err(|_| anyhow::anyhow!("helper reader thread failed"))?
        .context("cannot read helper output")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn quoting() {
        assert_eq!(quote("abc"), "abc");
        assert_eq!(
            quote(r"C:\Program Files\x.exe"),
            r#""C:\Program Files\x.exe""#
        );
        assert_eq!(quote(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote(r"dir\ end\"), r#""dir\ end\\""#);
        assert_eq!(quote(""), r#""""#);
    }

    #[test]
    fn helper_output() {
        let line = r##"{"session":2,"user":"op","pid":1,"process":"a.exe","class":"#32770","title":"","visible":true,"text":"Fatal"}"##;
        let w = parse_helper_output(&format!("{line}\n\n{line}\n")).unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].session, 2);
        assert!(parse_helper_output("not json").is_err());
    }
}
