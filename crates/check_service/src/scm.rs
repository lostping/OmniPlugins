//! Reading services from the Windows Service Control Manager.

use std::ptr;

use anyhow::bail;
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_MORE_DATA, GetLastError};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, OpenSCManagerW,
    OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfig2W, QueryServiceConfigW,
    SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE,
    SERVICE_AUTO_START, SERVICE_BOOT_START, SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
    SERVICE_CONFIG_TRIGGER_INFO, SERVICE_DELAYED_AUTO_START_INFO, SERVICE_DEMAND_START,
    SERVICE_DISABLED, SERVICE_QUERY_CONFIG, SERVICE_STATE_ALL, SERVICE_SYSTEM_START,
    SERVICE_TRIGGER_INFO, SERVICE_WIN32,
};

use crate::model::{Service, StartType, SvcState};

/// `SERVICE_USER_SERVICE`: per-user service (template or instance).
const USER_SERVICE: u32 = 0x40;
/// `SERVICE_USERSERVICE_INSTANCE`: the per-user instance (`OneSyncSvc_1a2b3`).
const USER_SERVICE_INSTANCE: u32 = 0x80;

/// Closes a service handle when dropped.
struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle was returned by OpenSCManagerW/OpenServiceW and is closed once.
            unsafe { CloseServiceHandle(self.0) };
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

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// All Win32 services (no drivers, no per-user templates). The start type is read only for
/// services accepted by `need_config`, because that needs one extra call per service.
pub fn read_services(need_config: impl Fn(&str, &str) -> bool) -> anyhow::Result<Vec<Service>> {
    // SAFETY: plain Win32 call with null machine/database names (= local, active database).
    let scm = Handle(unsafe {
        OpenSCManagerW(
            ptr::null(),
            ptr::null(),
            SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
        )
    });
    if scm.0.is_null() {
        bail!(
            "cannot open the service control manager: {}",
            std::io::Error::last_os_error()
        );
    }

    // u64 storage keeps the returned structures 8-byte aligned
    let mut buf: Vec<u64> = vec![0; 8 * 1024];
    let mut resume = 0u32;
    let mut services = Vec::new();
    loop {
        let (mut needed, mut count) = (0u32, 0u32);
        // SAFETY: buf is valid for buf.len() bytes; out pointers are valid.
        let ok = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr().cast::<u8>(),
                u32::try_from(buf.len() * 8).unwrap_or(u32::MAX),
                &raw mut needed,
                &raw mut count,
                &raw mut resume,
                ptr::null(),
            )
        };
        // SAFETY: trivially safe
        let err = if ok == 0 {
            unsafe { GetLastError() }
        } else {
            0
        };
        if ok == 0 && err != ERROR_MORE_DATA {
            bail!(
                "cannot list services: {}",
                std::io::Error::from_raw_os_error(err.cast_signed())
            );
        }
        let entries = buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
        for i in 0..count as usize {
            // SAFETY: the API wrote `count` entries at the start of buf; strings point into buf.
            let e = unsafe { &*entries.add(i) };
            let kind = e.ServiceStatusProcess.dwServiceType;
            if kind & USER_SERVICE != 0 && kind & USER_SERVICE_INSTANCE == 0 {
                continue; // per-user service template, never runs itself
            }
            // SAFETY: names are NUL-terminated strings inside buf.
            let (name, display) = unsafe { (wide(e.lpServiceName), wide(e.lpDisplayName)) };
            let Some(state) = SvcState::from_raw(e.ServiceStatusProcess.dwCurrentState) else {
                continue;
            };
            let start = if need_config(&name, &display) {
                start_type(&scm, &name)
            } else {
                StartType::Unknown
            };
            services.push(Service {
                name,
                display,
                state,
                start,
            });
        }
        if ok != 0 {
            break;
        }
        if needed as usize > buf.len() * 8 {
            buf.resize((needed as usize).div_ceil(8), 0);
        }
    }
    Ok(services)
}

/// Start type incl. delayed/trigger flags; `Unknown` if the service cannot be queried.
fn start_type(scm: &Handle, name: &str) -> StartType {
    let wname = to_wide(name);
    // SAFETY: valid SCM handle and NUL-terminated name.
    let svc = Handle(unsafe { OpenServiceW(scm.0, wname.as_ptr(), SERVICE_QUERY_CONFIG) });
    if svc.0.is_null() {
        return StartType::Unknown;
    }
    let Some(config) = query(|buf, len, needed| {
        // SAFETY: buf is valid for len bytes and 8-byte aligned (u64 storage, see `query`).
        #[allow(clippy::cast_ptr_alignment)]
        unsafe {
            QueryServiceConfigW(svc.0, buf.cast::<QUERY_SERVICE_CONFIGW>(), len, needed)
        }
    }) else {
        return StartType::Unknown;
    };
    // SAFETY: QueryServiceConfigW filled a QUERY_SERVICE_CONFIGW at the start of the buffer.
    let start = unsafe { (*config.as_ptr().cast::<QUERY_SERVICE_CONFIGW>()).dwStartType };

    let trigger = query(|buf, len, needed| {
        // SAFETY: as above
        unsafe { QueryServiceConfig2W(svc.0, SERVICE_CONFIG_TRIGGER_INFO, buf, len, needed) }
    })
    // SAFETY: the buffer holds a SERVICE_TRIGGER_INFO
    .is_some_and(|b| unsafe { (*b.as_ptr().cast::<SERVICE_TRIGGER_INFO>()).cTriggers } > 0);

    match start {
        SERVICE_BOOT_START => StartType::Boot,
        SERVICE_SYSTEM_START => StartType::System,
        SERVICE_AUTO_START => {
            let delayed = query(|buf, len, needed| {
                // SAFETY: as above
                unsafe {
                    QueryServiceConfig2W(
                        svc.0,
                        SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                        buf,
                        len,
                        needed,
                    )
                }
            })
            // SAFETY: the buffer holds a SERVICE_DELAYED_AUTO_START_INFO
            .is_some_and(|b| unsafe {
                (*b.as_ptr().cast::<SERVICE_DELAYED_AUTO_START_INFO>()).fDelayedAutostart != 0
            });
            StartType::Auto { delayed, trigger }
        }
        SERVICE_DEMAND_START => StartType::Manual { trigger },
        SERVICE_DISABLED => StartType::Disabled,
        _ => StartType::Unknown,
    }
}

/// Calls a "query into buffer" API twice if needed (first to learn the size).
/// The buffer is `u64` based so that the returned structures are properly aligned.
fn query(mut call: impl FnMut(*mut u8, u32, *mut u32) -> i32) -> Option<Vec<u64>> {
    let mut buf: Vec<u64> = vec![0; 128];
    for _ in 0..2 {
        let len = u32::try_from(buf.len() * 8).unwrap_or(u32::MAX);
        let mut needed = 0u32;
        if call(buf.as_mut_ptr().cast::<u8>(), len, &raw mut needed) != 0 {
            return Some(buf);
        }
        // SAFETY: trivially safe
        let err = unsafe { GetLastError() };
        if err != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        buf.resize((needed as usize).div_ceil(8), 0);
    }
    None
}
