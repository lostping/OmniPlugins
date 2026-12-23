//! Reading events with the Windows Event Log API (`EvtQuery`).

use std::collections::HashMap;
use std::ptr;

use anyhow::bail;
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_EVT_CHANNEL_NOT_FOUND, ERROR_EVT_INVALID_QUERY,
    ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, GetLastError,
};
use windows_sys::Win32::System::EventLog::{
    EVT_HANDLE, EVT_VARIANT, EvtClose, EvtCreateRenderContext, EvtFormatMessage,
    EvtFormatMessageEvent, EvtNext, EvtOpenPublisherMetadata, EvtQuery, EvtQueryChannelPath,
    EvtQueryReverseDirection, EvtRender, EvtRenderContextSystem, EvtRenderEventValues,
    EvtRenderEventXml, EvtSystemEventID, EvtSystemEventRecordId, EvtSystemKeywords, EvtSystemLevel,
    EvtSystemProviderName, EvtSystemTimeCreated, EvtVarTypeByte, EvtVarTypeFileTime,
    EvtVarTypeHexInt64, EvtVarTypeString, EvtVarTypeUInt16, EvtVarTypeUInt64,
};

use crate::model::{Event, data_from_xml};

/// Closes an event log handle when dropped.
struct Handle(EVT_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: the handle came from an Evt* function and is closed once.
            unsafe { EvtClose(self.0) };
        }
    }
}

fn last_error() -> u32 {
    // SAFETY: trivially safe
    unsafe { GetLastError() }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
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

/// What to read.
pub struct Request<'a> {
    pub log: &'a str,
    pub xpath: &'a str,
    /// Keep this event (provider, level)? Checked before the message is formatted.
    pub keep: &'a dyn Fn(&Event) -> bool,
    /// Text filter on the message; `None` = no text filter (messages are then only
    /// formatted for the first `format_first` matches).
    pub text: Option<&'a dyn Fn(&str) -> bool>,
    pub format_first: usize,
}

/// Opens a query on `log`, newest events first.
fn open_query(log: &str, xpath: &str) -> anyhow::Result<Handle> {
    let wlog = to_wide(log);
    let query = to_wide(xpath);
    // SAFETY: valid NUL-terminated strings, local session (0).
    let results = Handle(unsafe {
        EvtQuery(
            0,
            wlog.as_ptr(),
            query.as_ptr(),
            EvtQueryChannelPath | EvtQueryReverseDirection,
        )
    });
    if results.0 == 0 {
        let err = last_error();
        match err {
            ERROR_EVT_CHANNEL_NOT_FOUND => bail!("event log '{log}' not found"),
            ERROR_ACCESS_DENIED => bail!("access to event log '{log}' denied"),
            ERROR_EVT_INVALID_QUERY => bail!("invalid event query: {xpath}"),
            _ => bail!("cannot query event log '{log}': {}", os_error(err)),
        }
    }
    Ok(results)
}

fn system_context() -> anyhow::Result<Handle> {
    // SAFETY: no value paths; system context.
    let context = Handle(unsafe { EvtCreateRenderContext(0, ptr::null(), EvtRenderContextSystem) });
    if context.0 == 0 {
        bail!("cannot create render context: {}", os_error(last_error()));
    }
    Ok(context)
}

/// `EventRecordID` of the newest event in `log` (unfiltered); `None` if the log is empty.
pub fn newest_record(log: &str) -> anyhow::Result<Option<u64>> {
    let results = open_query(log, "*")?;
    let context = system_context()?;
    let mut handle = 0isize;
    let mut returned = 0u32;
    // SAFETY: room for one handle.
    let ok = unsafe {
        EvtNext(
            results.0,
            1,
            &raw mut handle,
            u32::MAX,
            0,
            &raw mut returned,
        )
    };
    if ok == 0 || returned == 0 {
        let err = last_error();
        if ok == 0 && err != ERROR_NO_MORE_ITEMS {
            bail!("cannot read events: {}", os_error(err));
        }
        return Ok(None);
    }
    let event = Handle(handle);
    Ok(system_values(context.0, event.0).map(|e| e.record))
}

/// Matching events, newest first.
pub fn read_events(req: &Request<'_>) -> anyhow::Result<Vec<Event>> {
    let results = open_query(req.log, req.xpath)?;
    let context = system_context()?;

    let mut publishers: HashMap<String, Handle> = HashMap::new();
    let mut events = Vec::new();
    let mut batch = [0isize; 64];
    loop {
        let mut returned = 0u32;
        // SAFETY: batch has room for 64 handles.
        let ok = unsafe {
            EvtNext(
                results.0,
                64,
                batch.as_mut_ptr(),
                u32::MAX,
                0,
                &raw mut returned,
            )
        };
        if ok == 0 {
            let err = last_error();
            if err == ERROR_NO_MORE_ITEMS {
                break;
            }
            bail!("cannot read events: {}", os_error(err));
        }
        // take ownership so every handle is closed
        let handles: Vec<Handle> = batch[..returned as usize]
            .iter()
            .map(|&h| Handle(h))
            .collect();
        for h in &handles {
            let Some(mut event) = system_values(context.0, h.0) else {
                continue;
            };
            if !(req.keep)(&event) {
                continue;
            }
            let need_message = req.text.is_some() || events.len() < req.format_first;
            if need_message {
                let message = message(&mut publishers, &event.provider, h.0);
                if let Some(filter) = req.text
                    && !filter(&message)
                {
                    continue;
                }
                event.message = Some(message);
            }
            events.push(event);
        }
    }
    Ok(events)
}

fn os_error(code: u32) -> std::io::Error {
    std::io::Error::from_raw_os_error(code.cast_signed())
}

/// Provider, ID, level, keywords and time of an event.
fn system_values(context: EVT_HANDLE, event: EVT_HANDLE) -> Option<Event> {
    let buf = render(context, event, EvtRenderEventValues)?;
    let values = buf.as_ptr().cast::<EVT_VARIANT>();
    // SAFETY: EvtRender wrote EvtSystemPropertyIdEND variants at the start of the buffer;
    // u64 storage keeps them aligned.
    #[allow(clippy::cast_ptr_alignment, clippy::cast_sign_loss)]
    let get = |id: i32| unsafe { &*values.add(id as usize) };

    let provider = get(EvtSystemProviderName);
    let id = get(EvtSystemEventID);
    let level = get(EvtSystemLevel);
    let keywords = get(EvtSystemKeywords);
    let record = get(EvtSystemEventRecordId);
    let time = get(EvtSystemTimeCreated);
    // SAFETY: each union field is read only when the type tag says it is valid.
    unsafe {
        Some(Event {
            provider: if provider.Type == EvtVarTypeString as u32 {
                wide(provider.Anonymous.StringVal)
            } else {
                String::new()
            },
            id: if id.Type == EvtVarTypeUInt16 as u32 {
                u32::from(id.Anonymous.UInt16Val)
            } else {
                0
            },
            level: if level.Type == EvtVarTypeByte as u32 {
                level.Anonymous.ByteVal
            } else {
                0
            },
            keywords: if keywords.Type == EvtVarTypeHexInt64 as u32 {
                keywords.Anonymous.UInt64Val
            } else {
                0
            },
            record: if record.Type == EvtVarTypeUInt64 as u32 {
                record.Anonymous.UInt64Val
            } else {
                0
            },
            time: if time.Type == EvtVarTypeFileTime as u32 {
                time.Anonymous.FileTimeVal
            } else {
                0
            },
            message: None,
        })
    }
}

/// Renders values or XML into an 8-byte aligned buffer.
fn render(context: EVT_HANDLE, event: EVT_HANDLE, flags: u32) -> Option<Vec<u64>> {
    let mut buf: Vec<u64> = vec![0; 256];
    for _ in 0..2 {
        let size = u32::try_from(buf.len() * 8).unwrap_or(u32::MAX);
        let (mut used, mut count) = (0u32, 0u32);
        // SAFETY: buf is valid for `size` bytes.
        let ok = unsafe {
            EvtRender(
                context,
                event,
                flags,
                size,
                buf.as_mut_ptr().cast(),
                &raw mut used,
                &raw mut count,
            )
        };
        if ok != 0 {
            return Some(buf);
        }
        if last_error() != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        buf.resize((used as usize).div_ceil(8), 0);
    }
    None
}

/// Message text of an event; falls back to its `<Data>` values if the provider's
/// message file is missing.
fn message(publishers: &mut HashMap<String, Handle>, provider: &str, event: EVT_HANDLE) -> String {
    let meta = publishers
        .entry(provider.to_owned())
        .or_insert_with(|| {
            let name = to_wide(provider);
            // SAFETY: valid NUL-terminated name; 0 = local session, default locale.
            Handle(unsafe { EvtOpenPublisherMetadata(0, name.as_ptr(), ptr::null(), 0, 0) })
        })
        .0;
    if meta != 0
        && let Some(text) = format_message(meta, event)
        && !text.trim().is_empty()
    {
        return text;
    }
    render(0, event, EvtRenderEventXml)
        .map(|buf| {
            // SAFETY: the XML is a NUL-terminated UTF-16 string at the start of the buffer.
            data_from_xml(&unsafe { wide(buf.as_ptr().cast()) })
        })
        .unwrap_or_default()
}

fn format_message(meta: EVT_HANDLE, event: EVT_HANDLE) -> Option<String> {
    let mut buf: Vec<u16> = vec![0; 1024];
    for _ in 0..2 {
        let mut used = 0u32;
        let size = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        // SAFETY: buf holds `size` UTF-16 units.
        let ok = unsafe {
            EvtFormatMessage(
                meta,
                event,
                0,
                0,
                ptr::null(),
                EvtFormatMessageEvent,
                size,
                buf.as_mut_ptr(),
                &raw mut used,
            )
        };
        if ok != 0 {
            // SAFETY: the API wrote a NUL-terminated string.
            return Some(unsafe { wide(buf.as_ptr()) });
        }
        if last_error() != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        buf.resize(used as usize, 0);
    }
    None
}
